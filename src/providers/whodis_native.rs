//! Zero-dependency pure-Rust fallback domain/IP/ASN investigation engine.
//! Executes when `whodis` CLI is unavailable on the host: queries `rdap.org`,
//! RFC 1035 UDP/53 wire DNS across multiple RR types, and bounded HTTPS header/HTML probe.

use super::cli::days_since_iso;
use super::*;
use crate::providers::http;
use serde_json::Value;
use std::io::Read;
use std::net::{Ipv6Addr, UdpSocket};
use std::time::{Duration, Instant};

const DNS_RESOLVER: &str = "1.1.1.1:53";
const RDAP_LIMIT: u64 = 2 * 1024 * 1024;

pub(super) fn investigate_native(target: &str, kind: TargetKind) -> WhodisDossier {
    let mut d = WhodisDossier {
        target: target.to_string(),
        kind,
        origin: EngineOrigin::NativeRust,
        schema_version: 6,
        observed_unix: now_unix(),
        ..Default::default()
    };
    let agent = http::shared_agent();
    fetch_rdap(agent, target, kind, &mut d);
    if kind == TargetKind::Domain {
        probe_dns_inventory(target, &mut d);
        probe_https(agent, target, &mut d);
        probe_security_txt(agent, target, &mut d);
        enrich_primary_ip(agent, &mut d);
        synthesize_domain_findings(&mut d);
    } else {
        synthesize_net_findings(&mut d);
    }
    d
}

fn request(
    agent: &ureq::Agent,
    url: &str,
) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    agent
        .get(url)
        .header(
            "User-Agent",
            concat!("cybercenter-whodis/", env!("CARGO_PKG_VERSION")),
        )
        .config()
        .timeout_global(Some(Duration::from_secs(6)))
        .build()
        .call()
}

fn fetch_rdap(agent: &ureq::Agent, target: &str, kind: TargetKind, d: &mut WhodisDossier) {
    let url = match kind {
        TargetKind::Domain => format!("https://rdap.org/domain/{target}"),
        TargetKind::Ip | TargetKind::Cidr => {
            let ip = target.split('/').next().unwrap_or(target);
            format!("https://rdap.org/ip/{ip}")
        }
        TargetKind::Asn => {
            let num = target.trim_start_matches(['A', 'a', 'S', 's']);
            format!("https://rdap.org/autnum/{num}")
        }
    };
    d.registration.protocol = "RDAP".into();
    d.registration.authority = "rdap.org".into();
    let Ok(resp) = request(agent, &url) else {
        d.errors.push("RDAP lookup unreachable".into());
        return;
    };
    let Ok(v) = http::bounded_json::<Value>(resp, RDAP_LIMIT) else {
        return;
    };
    parse_rdap_json(&v, &mut d.registration);
}

fn parse_rdap_json(v: &Value, out: &mut RegistrationInfo) {
    out.handle = v.get("handle").and_then(Value::as_str).unwrap_or("").into();
    out.country = v
        .get("country")
        .and_then(Value::as_str)
        .unwrap_or("")
        .into();
    if let Some(name) = v.get("name").and_then(Value::as_str) {
        out.asn_name = name.into();
    }
    if let Some(start) = v.get("startAutnum").and_then(Value::as_u64) {
        out.asn = format!("AS{start}");
    }
    if let Some(arr) = v.get("status").and_then(Value::as_array) {
        out.statuses = arr
            .iter()
            .filter_map(Value::as_str)
            .map(ToString::to_string)
            .collect();
    }
    if let Some(arr) = v.get("nameservers").and_then(Value::as_array) {
        out.nameservers = arr
            .iter()
            .filter_map(|ns| ns.get("ldhName").and_then(Value::as_str))
            .map(ToString::to_string)
            .collect();
    }
    out.dnssec_signed = v
        .get("secureDNS")
        .and_then(|s| s.get("delegationSigned"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    parse_rdap_events(v, out);
    parse_rdap_entities(v, out);
}

fn parse_rdap_events(v: &Value, out: &mut RegistrationInfo) {
    let Some(evs) = v.get("events").and_then(Value::as_array) else {
        return;
    };
    for ev in evs {
        let act = ev
            .get("eventAction")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let date = ev.get("eventDate").and_then(Value::as_str).unwrap_or("");
        let short = date.get(..10).unwrap_or(date).to_string();
        if act.contains("registration") {
            out.created = short;
            if let Some(days) = days_since_iso(date) {
                out.age_days = days.max(0);
            }
        } else if act.contains("expiration") {
            out.expires = short;
            if let Some(days) = days_since_iso(date) {
                out.days_to_expiry = Some(-days);
            }
        } else if act.contains("changed") && out.updated.is_empty() {
            out.updated = short;
        }
    }
}

fn parse_rdap_entities(v: &Value, out: &mut RegistrationInfo) {
    let Some(ents) = v.get("entities").and_then(Value::as_array) else {
        return;
    };
    for ent in ents {
        let is_reg = ent
            .get("roles")
            .and_then(Value::as_array)
            .is_some_and(|r| r.iter().any(|x| x.as_str() == Some("registrar")));
        if let Some(fn_name) = vcard_fn(ent) {
            if is_reg {
                out.registrar = fn_name;
            } else if out.registrant_org.is_empty() {
                out.registrant_org = fn_name;
            }
        }
    }
}

fn vcard_fn(ent: &Value) -> Option<String> {
    let items = ent
        .get("vcardArray")
        .and_then(Value::as_array)
        .and_then(|a| a.get(1))
        .and_then(Value::as_array)?;
    items.iter().find_map(vcard_fn_item)
}

fn vcard_fn_item(item: &Value) -> Option<String> {
    let fields = item.as_array()?;
    let key = fields.first().and_then(Value::as_str)?;
    (key == "fn")
        .then(|| {
            fields
                .get(3)
                .and_then(Value::as_str)
                .map(ToString::to_string)
        })
        .flatten()
}

fn probe_dns_inventory(domain: &str, d: &mut WhodisDossier) {
    let types = [
        (1u16, "A"),
        (28, "AAAA"),
        (2, "NS"),
        (15, "MX"),
        (16, "TXT"),
        (6, "SOA"),
        (257, "CAA"),
        (43, "DS"),
    ];
    for (qtype, label) in types {
        for rec in query_rr(domain, qtype, label) {
            classify_dns_rec(&rec, d);
            d.dns_records.push(rec);
        }
    }
    for rec in query_rr(&format!("_dmarc.{domain}"), 16, "TXT") {
        parse_dmarc(&rec.value, &mut d.mail);
        d.dns_records.push(rec);
    }
}

fn classify_dns_rec(rec: &DnsRec, d: &mut WhodisDossier) {
    match rec.rtype.as_str() {
        "A" | "AAAA" => d.networks.push(NetworkNode {
            address: rec.value.clone(),
            fcrdns: "unverified".into(),
            ..Default::default()
        }),
        "NS" if !d
            .registration
            .nameservers
            .iter()
            .any(|n| n.eq_ignore_ascii_case(&rec.value)) =>
        {
            d.registration.nameservers.push(rec.value.clone());
        }
        "MX" => {
            let host = rec.value.split_whitespace().last().unwrap_or(&rec.value);
            if host == "." {
                d.mail.null_mx = true;
            } else if !host.is_empty() {
                d.mail.mx_hosts.push(host.trim_end_matches('.').to_string());
            }
        }
        "TXT" => parse_spf(&rec.owner, &rec.value, &mut d.mail, spf_void),
        "DS" => d.registration.dnssec_signed = true,
        _ => {}
    }
}

fn parse_dmarc(txt: &str, mail: &mut MailInfo) {
    let mut tags = txt.split(';').map(str::trim);
    if !tags
        .next()
        .is_some_and(|v| v.eq_ignore_ascii_case("v=DMARC1"))
    {
        return;
    }
    mail.dmarc_present = true;
    for (key, value) in tags.filter_map(|t| t.split_once('=')) {
        let value = value.trim().to_ascii_lowercase();
        match key.trim().to_ascii_lowercase().as_str() {
            "p" => mail.dmarc_policy = value,
            "sp" => mail.dmarc_sp = value,
            "pct" => mail.dmarc_pct = value.parse().ok().filter(|&n| n <= 100),
            "adkim" => mail.dmarc_adkim = value,
            "aspf" => mail.dmarc_aspf = value,
            _ => {}
        }
    }
}

// Native mode counts direct DNS terms only. A timeout is not a void answer.
fn parse_spf(
    owner: &str,
    txt: &str,
    mail: &mut MailInfo,
    lookup: impl Fn(&str, u16) -> Option<bool>,
) {
    let mut terms = txt.split_ascii_whitespace();
    if !terms
        .next()
        .is_some_and(|v| v.eq_ignore_ascii_case("v=spf1"))
    {
        return;
    }
    if mail.spf_present {
        mail.spf_perm_error = true;
        return;
    }
    mail.spf_present = true;
    mail.spf_void_lookups = Some(0);
    mail.spf_policy = "neutral".into();
    for term in terms {
        let term = term.to_ascii_lowercase();
        let mechanism = term.trim_start_matches(['+', '-', '~', '?']);
        if mechanism == "all" {
            mail.spf_unsafe_all = matches!(term.as_str(), "all" | "+all");
            mail.spf_policy = match term.as_str() {
                "-all" => "hardfail",
                "~all" => "softfail",
                "?all" => "neutral",
                _ => "pass",
            }
            .into();
            break;
        }
        if let Some((name, qtype)) = spf_query(owner, mechanism) {
            count_spf_query(mail, name, qtype, &lookup);
        }
    }
}

fn spf_query<'a>(owner: &'a str, term: &'a str) -> Option<(&'a str, u16)> {
    let base = term.split('/').next()?;
    let (kind, name) = base.split_once([':', '=']).unwrap_or((base, owner));
    match kind {
        "a" | "exists" => Some((name, 1)),
        "mx" => Some((name, 15)),
        "include" | "redirect" => Some((name, 16)),
        _ => None,
    }
}

fn count_spf_query(
    mail: &mut MailInfo,
    name: &str,
    qtype: u16,
    lookup: impl Fn(&str, u16) -> Option<bool>,
) {
    mail.spf_lookups = mail.spf_lookups.saturating_add(1);
    if mail.spf_lookups > 10 {
        mail.spf_perm_error = true;
        return;
    }
    let answer = (!name.contains('%') && !name.is_empty() && name.len() <= 253)
        .then(|| lookup(name, qtype))
        .flatten();
    match answer {
        Some(true) => {
            let count = mail.spf_void_lookups.get_or_insert(0);
            *count += 1;
            mail.spf_perm_error |= *count > 2;
        }
        None => mail.spf_unresolved.push(name.into()),
        Some(false) => {}
    }
}

fn spf_void(name: &str, qtype: u16) -> Option<bool> {
    let packet = dns_response(name, qtype)?;
    match packet[3] & 15 {
        3 => Some(true),
        0 => Some(packet[6..8] == [0, 0]),
        _ => None,
    }
}

fn query_rr(domain: &str, qtype: u16, label: &str) -> Vec<DnsRec> {
    dns_response(domain, qtype)
        .map(|pkt| decode_answers(&pkt, domain, qtype, label))
        .unwrap_or_default()
}

fn dns_response(domain: &str, qtype: u16) -> Option<Vec<u8>> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.set_read_timeout(Some(Duration::from_millis(900)))
        .ok()?;
    sock.connect(DNS_RESOLVER).ok()?;
    let pkt = encode_query(domain, qtype);
    sock.send(&pkt).ok()?;
    let mut buf = vec![0u8; 1400];
    let n = sock.recv(&mut buf).ok()?;
    buf.truncate(n);
    if n < 12 || buf[..2] != pkt[..2] || buf[2] & 0x82 != 0x80 {
        return None;
    }
    Some(buf)
}

fn encode_query(domain: &str, qtype: u16) -> Vec<u8> {
    let mut pkt = vec![0x57, 0x48, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
    for part in domain.trim_end_matches('.').split('.') {
        let b = part.as_bytes();
        let len = b.len().min(63);
        pkt.push(len as u8);
        pkt.extend_from_slice(&b[..len]);
    }
    pkt.push(0);
    pkt.extend_from_slice(&qtype.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes());
    pkt
}

fn decode_answers(pkt: &[u8], owner: &str, want: u16, label: &str) -> Vec<DnsRec> {
    if pkt.len() < 12 || (pkt[3] & 0x0F) != 0 {
        return Vec::new();
    }
    let Some(mut pos) = skip_questions(pkt, u16::from_be_bytes([pkt[4], pkt[5]])) else {
        return Vec::new();
    };
    let an = u16::from_be_bytes([pkt[6], pkt[7]]);
    let mut out = Vec::new();
    for _ in 0..an {
        let Some((next, rec)) = decode_one_answer(pkt, pos, owner, want, label) else {
            break;
        };
        pos = next;
        if let Some(r) = rec {
            out.push(r);
        }
    }
    out
}

fn skip_questions(pkt: &[u8], qd: u16) -> Option<usize> {
    let mut pos = 12usize;
    for _ in 0..qd {
        pos = skip_name(pkt, pos)?.checked_add(4)?;
        if pos > pkt.len() {
            return None;
        }
    }
    Some(pos)
}

fn decode_one_answer(
    pkt: &[u8],
    pos: usize,
    owner: &str,
    want: u16,
    label: &str,
) -> Option<(usize, Option<DnsRec>)> {
    let p = skip_name(pkt, pos)?;
    if p + 10 > pkt.len() {
        return None;
    }
    let rtype = u16::from_be_bytes([pkt[p], pkt[p + 1]]);
    let ttl = u32::from_be_bytes([pkt[p + 4], pkt[p + 5], pkt[p + 6], pkt[p + 7]]);
    let rdlen = usize::from(u16::from_be_bytes([pkt[p + 8], pkt[p + 9]]));
    let rdata_start = p + 10;
    let next = rdata_start + rdlen;
    if next > pkt.len() {
        return None;
    }
    let rec = (rtype == want)
        .then(|| decode_rdata(pkt, rdata_start, rdlen, rtype))
        .flatten()
        .map(|val| DnsRec {
            owner: owner.to_string(),
            rtype: label.to_string(),
            ttl,
            value: val,
        });
    Some((next, rec))
}

fn decode_rdata(pkt: &[u8], start: usize, len: usize, rtype: u16) -> Option<String> {
    let r = &pkt[start..start + len];
    match rtype {
        1 if len == 4 => Some(format!("{}.{}.{}.{}", r[0], r[1], r[2], r[3])),
        28 if len == 16 => {
            let arr: [u8; 16] = r.try_into().ok()?;
            Some(Ipv6Addr::from(arr).to_string())
        }
        2 => read_name(pkt, start).map(|(n, _)| n),
        15 if len > 2 => {
            let pref = u16::from_be_bytes([r[0], r[1]]);
            read_name(pkt, start + 2).map(|(n, _)| format!("{pref} {n}"))
        }
        16 => decode_txt(r),
        6 => read_name(pkt, start).map(|(n, _)| format!("SOA {n}")),
        43 if len >= 4 => Some(format!(
            "tag={} alg={}",
            u16::from_be_bytes([r[0], r[1]]),
            r[2]
        )),
        257 if len > 2 => {
            let tlen = usize::from(r[1]);
            (2 + tlen <= len).then(|| {
                let tag = String::from_utf8_lossy(&r[2..2 + tlen]);
                let val = String::from_utf8_lossy(&r[2 + tlen..]);
                format!("{tag} \"{val}\"")
            })
        }
        _ => None,
    }
}

fn decode_txt(r: &[u8]) -> Option<String> {
    let mut out = String::new();
    let mut i = 0;
    while i < r.len() {
        let n = usize::from(r[i]);
        i += 1;
        let end = (i + n).min(r.len());
        out.push_str(&String::from_utf8_lossy(&r[i..end]));
        i = end;
    }
    (!out.is_empty()).then_some(out)
}

fn skip_name(pkt: &[u8], mut pos: usize) -> Option<usize> {
    for _ in 0..64 {
        let b = *pkt.get(pos)?;
        if b == 0 {
            return Some(pos + 1);
        }
        if (b & 0xC0) == 0xC0 {
            return (pos + 2 <= pkt.len()).then_some(pos + 2);
        }
        pos += 1 + usize::from(b);
    }
    None
}

fn read_name(pkt: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut jumped = false;
    let mut after = pos;
    for _ in 0..64 {
        let b = *pkt.get(pos)?;
        if b == 0 {
            if !jumped {
                after = pos + 1;
            }
            break;
        }
        if (b & 0xC0) == 0xC0 {
            let lo = *pkt.get(pos + 1)?;
            if !jumped {
                after = pos + 2;
                jumped = true;
            }
            pos = usize::from(u16::from_be_bytes([b & 0x3F, lo]));
            continue;
        }
        let end = pos + 1 + usize::from(b);
        labels.push(String::from_utf8_lossy(pkt.get(pos + 1..end)?).to_string());
        pos = end;
    }
    Some((labels.join("."), after))
}

fn probe_security_txt(agent: &ureq::Agent, domain: &str, d: &mut WhodisDossier) {
    let url = format!("https://{domain}/.well-known/security.txt");
    let Ok(mut response) = request(agent, &url) else {
        return;
    };
    if !response.status().is_success() {
        return;
    }
    let mut text = String::new();
    let body = response.body_mut().as_reader();
    if body.take(64 * 1024 + 1).read_to_string(&mut text).is_ok() && text.len() <= 64 * 1024 {
        d.security_txt = parse_security_txt(url, &text);
    }
}

fn parse_security_txt(url: String, text: &str) -> SecurityTxtInfo {
    let mut info = SecurityTxtInfo {
        url,
        ..Default::default()
    };
    for (key, value) in text.lines().filter_map(|line| line.split_once(':')) {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match key.trim().to_ascii_lowercase().as_str() {
            "contact" => info.contact.push(value.into()),
            "canonical" => info.canonical.push(value.into()),
            "expires" => info.expires = value.into(),
            _ => {}
        }
    }
    info.expired = expired(&info.expires);
    info.present = !info.contact.is_empty() || !info.expires.is_empty();
    info
}

fn probe_https(agent: &ureq::Agent, domain: &str, d: &mut WhodisDossier) {
    let url = format!("https://{domain}/");
    let t0 = Instant::now();
    let Ok(mut resp) = request(agent, &url) else {
        return;
    };
    d.web.rtt_ms = t0.elapsed().as_secs_f32() * 1000.0;
    d.web.final_url = url;
    d.web.status = resp.status().as_u16();
    d.tls.verified = true;
    let hdrs = resp.headers();
    d.web.server = hdr_str(hdrs, "server");
    d.web.hsts = hdrs.get("strict-transport-security").is_some();
    d.web.hsts_preload = hdr_str(hdrs, "strict-transport-security").contains("preload");
    d.web.csp = hdrs.get("content-security-policy").is_some();
    d.web.frame_protection = hdrs.get("x-frame-options").is_some();
    d.web.no_sniff = hdrs.get("x-content-type-options").is_some();
    d.web.referrer_policy = hdrs.get("referrer-policy").is_some();
    d.web.permissions_policy = hdrs.get("permissions-policy").is_some();
    d.web.http3 = hdr_str(hdrs, "alt-svc").contains("h3");
    let mut body = Vec::new();
    let _ = resp
        .body_mut()
        .as_reader()
        .take(96 * 1024)
        .read_to_end(&mut body);
    d.web.decoded_bytes = body.len();
    let html = String::from_utf8_lossy(&body);
    d.web.title = extract_title(&html);
    let server = d.web.server.clone();
    fingerprint_stack(&server, &html, d);
}

fn hdr_str(hdrs: &ureq::http::HeaderMap, name: &str) -> String {
    hdrs.get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string()
}

fn extract_title(html: &str) -> String {
    let low = html.to_ascii_lowercase();
    let Some(s) = low.find("<title>") else {
        return String::new();
    };
    let Some(e) = low[s + 7..].find("</title>") else {
        return String::new();
    };
    html[s + 7..s + 7 + e].trim().chars().take(64).collect()
}

fn fingerprint_stack(server: &str, html: &str, d: &mut WhodisDossier) {
    let low_srv = server.to_ascii_lowercase();
    let low_html = html.to_ascii_lowercase();
    let sigs = [
        ("cloudflare", "edge", "Cloudflare", "CDN / Edge"),
        ("nginx", "web_server", "Nginx", "Web server"),
        ("apache", "web_server", "Apache", "Web server"),
        ("caddy", "web_server", "Caddy", "Web server"),
        ("fastly", "edge", "Fastly", "Edge CDN"),
        ("vercel", "edge", "Vercel", "Edge platform"),
        ("github.com", "hosting", "GitHub Pages", "Static edge"),
    ];
    for (needle, cat, name, role) in sigs {
        if low_srv.contains(needle) {
            d.stack.push(StackEntry {
                category: cat.into(),
                name: name.into(),
                role: role.into(),
                confidence: "HIGH".into(),
                evidence: format!("server: {server}"),
                ..Default::default()
            });
        }
    }
    let html_sigs = [
        ("wp-content", "web_application", "WordPress", "CMS"),
        ("astro-", "framework", "Astro", "Web framework"),
        ("__next", "framework", "Next.js", "React framework"),
        ("shopify", "web_application", "Shopify", "Commerce"),
    ];
    for (needle, cat, name, role) in html_sigs {
        if low_html.contains(needle) {
            d.stack.push(StackEntry {
                category: cat.into(),
                name: name.into(),
                role: role.into(),
                confidence: "MEDIUM".into(),
                evidence: format!("html: {needle}"),
                ..Default::default()
            });
        }
    }
    if d.web.http3 {
        d.stack.push(StackEntry {
            category: "edge".into(),
            name: "HTTP/3 QUIC".into(),
            role: "Transport".into(),
            confidence: "HIGH".into(),
            evidence: "alt-svc: h3".into(),
            ..Default::default()
        });
    }
}

fn enrich_primary_ip(agent: &ureq::Agent, d: &mut WhodisDossier) {
    let Some(first) = d.networks.first() else {
        return;
    };
    let url = format!("https://rdap.org/ip/{}", first.address);
    let Ok(resp) = request(agent, &url) else {
        return;
    };
    let Ok(v) = http::bounded_json::<Value>(resp, RDAP_LIMIT) else {
        return;
    };
    if let Some(node) = d.networks.first_mut() {
        node.operator = v.get("name").and_then(Value::as_str).unwrap_or("").into();
        node.country = v
            .get("country")
            .and_then(Value::as_str)
            .unwrap_or("")
            .into();
        if let Some(cidrs) = v.get("cidr0_cidrs").and_then(Value::as_array)
            && let Some(c) = cidrs.first()
        {
            let pfx = c
                .get("v4prefix")
                .or_else(|| c.get("v6prefix"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let len = c.get("length").and_then(Value::as_u64).unwrap_or(0);
            if !pfx.is_empty() {
                node.cidr = format!("{pfx}/{len}");
            }
        }
    }
}

fn synthesize_domain_findings(d: &mut WhodisDossier) {
    let add = |list: &mut Vec<DiagFinding>, id: &str, sev: FindingSev, title: &str, sum: String| {
        list.push(DiagFinding {
            axis: axis_for_finding(id),
            id: id.into(),
            severity: sev,
            title: title.into(),
            summary: sum,
            subject: d.target.clone(),
            evidence: String::new(),
        });
    };
    add(
        &mut d.findings,
        "dns.dnssec",
        if d.registration.dnssec_signed {
            FindingSev::Pass
        } else {
            FindingSev::Warn
        },
        "DNSSEC delegation",
        if d.registration.dnssec_signed {
            "Registry reports signed DS delegation.".into()
        } else {
            "No DS delegation signed at registry.".into()
        },
    );
    add(
        &mut d.findings,
        "web.tls",
        if d.tls.verified {
            FindingSev::Pass
        } else {
            FindingSev::Error
        },
        "HTTPS / TLS reachability",
        format!("HTTPS status {}", d.web.status),
    );
    add(
        &mut d.findings,
        "web.headers",
        if d.web.hsts && d.web.csp {
            FindingSev::Pass
        } else {
            FindingSev::Warn
        },
        "Security headers",
        format!(
            "HSTS={} CSP={} XFO={}",
            d.web.hsts, d.web.csp, d.web.frame_protection
        ),
    );
    add(
        &mut d.findings,
        "mail.auth",
        if d.mail.spf_present
            && d.mail.dmarc_present
            && !d.mail.spf_unsafe_all
            && !d.mail.spf_perm_error
        {
            FindingSev::Pass
        } else {
            FindingSev::Warn
        },
        "Mail policy (SPF/DMARC)",
        format!("SPF={} DMARC={}", d.mail.spf_present, d.mail.dmarc_policy),
    );
}

fn synthesize_net_findings(d: &mut WhodisDossier) {
    d.findings.push(DiagFinding {
        axis: 0,
        id: "reg.rdap".into(),
        severity: if !d.registration.handle.is_empty() {
            FindingSev::Pass
        } else {
            FindingSev::Info
        },
        title: "Authoritative RDAP record".into(),
        summary: format!(
            "{} {} {}",
            d.registration.handle, d.registration.asn_name, d.registration.country
        ),
        subject: d.target.clone(),
        evidence: String::new(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policies_distinguish_void_unresolved_and_unsafe_all() {
        let mut mail = MailInfo::default();
        parse_spf(
            "a.example",
            "v=spf1 a include:b.example exists:c.example +all",
            &mut mail,
            |name, _| match name {
                "a.example" => Some(false),
                "b.example" => Some(true),
                _ => None,
            },
        );
        assert!(mail.spf_unsafe_all);
        assert_eq!(mail.spf_lookups, 3);
        assert_eq!(mail.spf_void_lookups, Some(1));
        assert_eq!(mail.spf_unresolved, ["c.example"]);
        parse_dmarc(
            "v=DMARC1; sp=none; p=reject; pct=25; adkim=s; aspf=r",
            &mut mail,
        );
        assert_eq!(mail.dmarc_policy, "reject");
        assert_eq!(mail.dmarc_sp, "none");
        assert_eq!(mail.dmarc_pct, Some(25));
    }

    #[test]
    fn security_txt_preserves_contacts_and_checks_expiry() {
        let info = parse_security_txt(
            "https://example.org/.well-known/security.txt".into(),
            "Contact: mailto:a@example.org\r\nContact: https://example.org/contact\nCanonical: https://example.org/.well-known/security.txt\nExpires: 2000-01-01T00:00:00Z",
        );
        assert!(info.present);
        assert_eq!(info.contact.len(), 2);
        assert_eq!(info.expired, Some(true));
        assert_eq!(info.canonical, [info.url]);
        assert!(!parse_security_txt(String::new(), "<html>Oops</html>").present);
    }
}
