//! Subprocess bridge to the `whodis` v2 CLI JSON report schema (`schema_version: 6`).

use super::*;
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MAX_CLI_STDOUT: usize = 4 * 1024 * 1024;
const MAX_CLI_STDERR: usize = 8 * 1024;

pub(super) fn try_whodis_cli(target: &str, kind: TargetKind) -> Option<WhodisDossier> {
    let bin = discover_whodis_bin()?;
    let json_bytes = run_whodis_cmd(&bin, target, kind)?;
    let root: Value = serde_json::from_slice(&json_bytes).ok()?;
    parse_response(&root, target, kind)
}

fn parse_response(root: &Value, target: &str, kind: TargetKind) -> Option<WhodisDossier> {
    let report = if let Some(reports) = root.get("reports") {
        reports.as_array()?.first()?
    } else {
        root
    };
    let mut d = parse_whodis_report(report, target, kind)?;
    if report.get("schema_version").is_none() {
        d.schema_version = schema_version(root).unwrap_or(d.schema_version);
    }
    Some(d)
}

pub(super) fn discover_whodis_bin() -> Option<PathBuf> {
    if let Ok(env_bin) = std::env::var("CYBERCENTER_WHODIS_BIN") {
        let p = PathBuf::from(env_bin.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(found) = find_on_path("whodis") {
        return Some(found);
    }
    if let Ok(home) = std::env::var("HOME") {
        let local = PathBuf::from(home).join(".local/bin/whodis");
        if local.is_file() {
            return Some(local);
        }
    }
    None
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exe_name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(&exe_name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

struct CmdOut {
    success: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn run_whodis_cmd(bin: &Path, target: &str, kind: TargetKind) -> Option<Vec<u8>> {
    static LEGACY: AtomicBool = AtomicBool::new(false);
    run_with_fallback(&LEGACY, target, kind, |args| execute(bin, args))
}

fn run_with_fallback(
    legacy: &AtomicBool,
    target: &str,
    kind: TargetKind,
    mut run: impl FnMut(&[&str]) -> Option<CmdOut>,
) -> Option<Vec<u8>> {
    if kind != TargetKind::Domain {
        let out = run(&[target, "--json", "--timeout", "8s"])?;
        return valid_output(out.success, out.stdout);
    }
    if !legacy.load(Ordering::Relaxed) {
        let out = run(&[
            "investigate",
            target,
            "--json",
            "--cloud-ranges",
            "--enrich",
            "rpki,ct",
            "--timeout",
            "5s",
        ])?;
        if let Some(output) = valid_output(out.success, out.stdout) {
            return Some(output);
        }
        if !is_unknown_flag_err(&out.stderr) {
            return None;
        }
        legacy.store(true, Ordering::Relaxed);
    }
    let out = run(&["investigate", target, "--json", "--timeout", "5s"])?;
    valid_output(out.success, out.stdout)
}

fn is_unknown_flag_err(stderr: &[u8]) -> bool {
    let msg = String::from_utf8_lossy(stderr).to_ascii_lowercase();
    msg.contains("unknown flag")
        || msg.contains("flag provided but not defined")
        || msg.contains("unrecognized")
        || msg.contains("unknown option")
        || msg.contains("unexpected argument")
        || msg.contains("require investigate")
}

fn valid_output(success: bool, bytes: Vec<u8>) -> Option<Vec<u8>> {
    let trimmed = bytes.trim_ascii();
    if trimmed.is_empty() {
        return None;
    }
    (success || trimmed.starts_with(b"{")).then_some(bytes)
}

fn execute(bin: &Path, args: &[&str]) -> Option<CmdOut> {
    let mut cmd = Command::new(bin);
    cmd.args(args);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let stderr = child.stderr.take()?;
    let out_reader = std::thread::spawn(move || read_bounded(stdout, MAX_CLI_STDOUT));
    let err_reader = std::thread::spawn(move || read_bounded(stderr, MAX_CLI_STDERR));
    let status = wait_bounded(&mut child, Duration::from_secs(24))?;
    Some(CmdOut {
        success: status.success(),
        stdout: out_reader.join().ok()?,
        stderr: err_reader.join().ok()?,
    })
}

fn read_bounded(stream: impl Read, limit: usize) -> Vec<u8> {
    let mut buf = Vec::with_capacity(limit.min(32 * 1024));
    let _ = stream.take(limit as u64).read_to_end(&mut buf);
    buf
}

fn wait_bounded(
    child: &mut std::process::Child,
    budget: Duration,
) -> Option<std::process::ExitStatus> {
    let deadline = Instant::now() + budget;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(40));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn has_report_content(obj: &serde_json::Map<String, Value>) -> bool {
    [
        "registration",
        "diagnosis",
        "investigation",
        "findings",
        "subject",
    ]
    .iter()
    .any(|k| obj.get(*k).is_some_and(|v| !v.is_null()))
}

fn schema_version(v: &Value) -> Option<u32> {
    let raw = &v["schema_version"];
    raw.as_u64()
        .and_then(|n| n.try_into().ok())
        .or_else(|| raw.as_str()?.parse().ok())
}

pub(super) fn parse_whodis_report(
    report: &Value,
    target: &str,
    kind: TargetKind,
) -> Option<WhodisDossier> {
    let obj = report.as_object()?;
    if !has_report_content(obj) {
        return None;
    }
    let canonical = str_at(report, &["subject", "canonical"])
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| target.to_string());
    let mut d = WhodisDossier {
        target: canonical,
        schema_version: schema_version(report).unwrap_or(6),
        kind,
        origin: EngineOrigin::WhodisCli,
        observed_unix: now_unix(),
        ..Default::default()
    };
    if let Some(reg) = report.get("registration") {
        parse_registration(reg, &mut d.registration);
    }
    if let Some(diag) = report.get("diagnosis") {
        parse_diagnosis(diag, &mut d);
    }
    if let Some(inv) = report.get("investigation") {
        parse_investigation(inv, &mut d);
    }
    if let Some(arr) = report.get("findings").and_then(Value::as_array) {
        parse_findings(arr, &mut d.findings);
    }
    parse_report_errors(report, &mut d.errors);
    Some(d)
}

fn parse_report_errors(report: &Value, out: &mut Vec<String>) {
    let Some(arr) = report.get("errors").and_then(Value::as_array) else {
        return;
    };
    for e in arr.iter().take(6) {
        if let Some(msg) = e.get("message").and_then(Value::as_str) {
            out.push(msg.to_string());
        }
    }
}

fn parse_registration(reg: &Value, out: &mut RegistrationInfo) {
    out.protocol = str_at(reg, &["route", "protocol"])
        .unwrap_or_default()
        .to_ascii_uppercase();
    out.authority = str_at(reg, &["route", "endpoint"]).unwrap_or_default();
    let Some(obj) = reg.get("object") else {
        return;
    };
    out.registrar = str_field(obj, "registrar");
    out.iana_id = str_field(obj, "registrar_iana_id");
    out.handle = str_field(obj, "handle");
    out.country = str_field(obj, "country");
    out.asn = str_field(obj, "asn");
    out.asn_name = str_field(obj, "asn_name");
    if out.asn_name.is_empty() && !out.asn.is_empty() {
        out.asn_name = str_field(obj, "name");
    }
    out.dnssec_signed = str_field(obj, "dnssec").eq_ignore_ascii_case("signed")
        || obj
            .get("secure_dns")
            .and_then(|s| s.get("delegation_signed"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
    out.ds_key_tag = obj
        .get("secure_dns")
        .and_then(|s| s.get("ds_data"))
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|d| d.get("key_tag"))
        .and_then(Value::as_u64)
        .map(|v| v as u32);
    out.statuses = str_vec(obj, "status");
    out.nameservers = str_vec(obj, "nameservers");
    out.cidr = str_vec(obj, "cidr");
    parse_reg_events(obj, out);
    parse_reg_org(obj, out);
}

fn parse_reg_events(obj: &Value, out: &mut RegistrationInfo) {
    let Some(events) = obj.get("events").and_then(Value::as_array) else {
        return;
    };
    for ev in events {
        let action = str_field(ev, "action").to_ascii_lowercase();
        let date = str_field(ev, "date");
        let short = date.get(..10).unwrap_or(&date).to_string();
        if action.contains("registration") || action.contains("creat") {
            out.created = short;
            if let Some(days) = days_since_iso(&date) {
                out.age_days = days.max(0);
            }
        } else if action.contains("expir") {
            out.expires = short;
            if let Some(days) = days_since_iso(&date) {
                out.days_to_expiry = Some(-days);
            }
        } else if (action.contains("changed") || action.contains("update"))
            && out.updated.is_empty()
        {
            out.updated = short;
        }
    }
}

fn parse_reg_org(obj: &Value, out: &mut RegistrationInfo) {
    let Some(ents) = obj.get("entities").and_then(Value::as_array) else {
        return;
    };
    for ent in ents {
        let org = str_field(ent, "organization");
        let name = str_field(ent, "name");
        if !org.is_empty() {
            out.registrant_org = org;
            return;
        }
        if !name.is_empty() && out.registrant_org.is_empty() {
            out.registrant_org = name;
        }
    }
}

fn parse_diagnosis(diag: &Value, d: &mut WhodisDossier) {
    if let Some(recs) = diag
        .get("dns")
        .and_then(|x| x.get("inventory"))
        .and_then(|x| x.get("records"))
        .and_then(Value::as_array)
    {
        for r in recs.iter().take(48) {
            d.dns_records.push(DnsRec {
                owner: str_field(r, "name"),
                rtype: str_field(r, "type"),
                ttl: r.get("ttl").and_then(Value::as_u64).unwrap_or(0) as u32,
                value: str_field(r, "value"),
            });
        }
    }
    parse_dns_health(diag, d);
    parse_dane(&diag["tlsa"], &mut d.dane);
    parse_security_txt(&diag["security_txt"], &mut d.security_txt);
    parse_delegation(diag, d);
    parse_http_tls(diag, d);
    parse_mail(diag, d);
}

fn number<T: TryFrom<u64>>(v: &Value) -> Option<T> {
    v.as_u64()?.try_into().ok()
}

fn summary(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().take(8).map(summary).collect::<Vec<_>>().join(", "),
        Value::Object(obj) => obj
            .iter()
            .take(8)
            .map(|(k, v)| format!("{k}={}", summary(v)))
            .collect::<Vec<_>>()
            .join(" "),
        _ => v.to_string(),
    }
}

fn values(v: &Value) -> Vec<String> {
    match v {
        Value::Null | Value::Bool(false) => Vec::new(),
        _ if v.as_u64() == Some(0) => Vec::new(),
        Value::Array(items) => items
            .iter()
            .map(summary)
            .filter(|s| !s.is_empty())
            .collect(),
        _ => vec![summary(v)],
    }
}

fn parse_dns_health(diag: &Value, d: &mut WhodisDossier) {
    let h = [
        diag.get("dnssec_hygiene"),
        diag.get("dns").and_then(|x| x.get("dnssec_hygiene")),
        diag.get("delegation").and_then(|x| x.get("dnssec_hygiene")),
    ]
    .into_iter()
    .flatten()
    .find(|v| v.is_object())
    .unwrap_or(&Value::Null);
    let near = &h["near_expiry_signatures"];
    d.dnssec_hygiene = DnssecHygiene {
        weak_algorithms: values(&h["weak_algorithms"]),
        weak_ds_digests: values(&h["weak_ds_digests"]),
        excessive_nsec3_iterations: h["excessive_nsec3_iterations"].as_bool().unwrap_or(false),
        max_nsec3_iterations: number(&h["max_nsec3_iterations"]),
        near_expiry_signatures: number(near)
            .unwrap_or_else(|| near.as_array().map_or(0, |a| a.len() as u32)),
        cds_consistency: summary(&h["cds_consistency"]),
        rdap_dns_ds_match: h["rdap_dns_ds_match"]
            .as_bool()
            .or_else(|| diag["rdap_dns_ds_match"].as_bool()),
    };
    let health = [
        diag.get("delegation_health"),
        diag.get("delegation")
            .and_then(|x| x.get("delegation_health")),
        diag.get("delegation").and_then(|x| x.get("health")),
        diag.get("dns").and_then(|x| x.get("delegation_health")),
    ]
    .into_iter()
    .flatten()
    .find(|v| v.is_object())
    .unwrap_or(&Value::Null);
    d.delegation_health = parse_delegation_health(health);
}

fn parse_delegation_health(health: &Value) -> DelegationHealth {
    let has_v6_zone = !str_field(health, "zone").is_empty()
        || health["child_ns"].as_array().is_some_and(|a| !a.is_empty());
    let lame_count = number(&health["lame_count"]).or_else(|| {
        health["lame_servers"]
            .as_array()
            .map(|a| a.len() as u32)
            .or_else(|| has_v6_zone.then_some(0))
    });
    let tcp_ok = health["tcp_ok"].as_bool().or_else(|| {
        health["tcp_failures"]
            .as_array()
            .map(Vec::is_empty)
            .or_else(|| has_v6_zone.then_some(true))
    });
    DelegationHealth {
        lame_count,
        glue_ok: health["glue_ok"]
            .as_bool()
            .or_else(|| delegation_glue_ok(health, has_v6_zone)),
        soa_ok: health["soa_ok"]
            .as_bool()
            .or_else(|| delegation_soa_ok(health)),
        edns_ok: health["edns_ok"].as_bool(),
        tcp_ok,
    }
}

fn delegation_soa_ok(health: &Value) -> Option<bool> {
    let map = health["soa_serials"].as_object()?;
    let mut vals = map.values().filter_map(Value::as_u64);
    let first = vals.next()?;
    Some(vals.all(|v| v == first))
}

fn delegation_glue_ok(health: &Value, has_v6_zone: bool) -> Option<bool> {
    if !has_v6_zone {
        return None;
    }
    let bad = health["findings"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|f| str_field(f, "id").contains("glue")));
    Some(!bad)
}

fn parse_dane(tlsa: &Value, out: &mut DaneInfo) {
    let Some(entries) = tlsa.as_array() else {
        return;
    };
    // Never combine a match on one endpoint with authentication on another.
    let Some(best) = entries.iter().max_by_key(|v| {
        (
            v["present"].as_bool().unwrap_or(true),
            v["authenticated"] == true,
            v["matched"] == true,
        )
    }) else {
        return;
    };
    out.tlsa_present = best["present"]
        .as_bool()
        .unwrap_or_else(|| best.get("usage").is_some());
    out.matched = best["matched"].as_bool();
    out.authenticated = best["authenticated"].as_bool();
    out.usage = summary(&best["usage"]);
    out.rollover = best["rollover"].as_bool().unwrap_or(false);
    out.error = summary(&best["error"]);
}

fn parse_security_txt(v: &Value, out: &mut SecurityTxtInfo) {
    if !v.is_object() {
        return;
    }
    out.url = str_field(v, "url");
    out.contact = values(&v["contact"]);
    out.canonical = values(&v["canonical"]);
    out.expires = str_field(v, "expires");
    out.expired = v["expired"].as_bool().or_else(|| expired(&out.expires));
    out.present = v["present"].as_bool().unwrap_or(!out.contact.is_empty());
}

fn parse_policies(diag: &Value, mail: &mut MailInfo) {
    let spf = &diag["spf"];
    if spf.is_object() {
        mail.spf_present = spf["present"].as_bool().unwrap_or(true);
        mail.spf_lookups = number(&spf["lookups"]).unwrap_or_default();
        mail.spf_void_lookups = number(&spf["void_lookups"]);
        mail.spf_unsafe_all = spf["unsafe_all"].as_bool().unwrap_or(false)
            || spf["unsafe_all"].as_array().is_some_and(|a| !a.is_empty());
        mail.spf_perm_error = spf["perm_error"].as_bool().unwrap_or(false);
        mail.spf_unresolved = values(&spf["unresolved"]);
        mail.spf_policy = if mail.spf_perm_error {
            "permerror"
        } else {
            "configured"
        }
        .into();
    }
    let dm = &diag["dmarc"];
    if dm.is_object() {
        mail.dmarc_present = dm["present"].as_bool().unwrap_or(true);
        mail.dmarc_policy = str_field(dm, "p");
        mail.dmarc_sp = str_field(dm, "sp");
        mail.dmarc_pct = number(&dm["pct"]).filter(|&n| n <= 100);
        mail.dmarc_adkim = str_field(dm, "adkim");
        mail.dmarc_aspf = str_field(dm, "aspf");
        mail.dmarc_report_auth = summary(&dm["report_auth"]);
    }
}

fn parse_related(v: &Value) -> Option<PivotTarget> {
    let name = ["hostname", "domain", "name", "value", "target", "address"]
        .iter()
        .find_map(|k| v[*k].as_str().filter(|s| !s.trim().is_empty()))
        .or_else(|| v.as_str().filter(|s| !s.trim().is_empty()))?;
    let state = ["current", "live_state", "state", "status", "live"]
        .iter()
        .find_map(|k| v[*k].as_str())
        .unwrap_or_default();
    let live_state = match state.to_ascii_lowercase().as_str() {
        "current" => LiveState::Current,
        "stale" => LiveState::Stale,
        _ => LiveState::Unknown,
    };
    Some(PivotTarget {
        kind: PivotKind::Related,
        value: name.trim().trim_end_matches('.').to_lowercase(),
        source: v["source"].as_str().unwrap_or("ct").into(),
        detail: str_field(v, "detail"),
        live_state,
    })
}

fn parse_delegation(diag: &Value, d: &mut WhodisDossier) {
    let Some(hops) = diag
        .get("delegation")
        .and_then(|x| x.get("trace"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for h in hops.iter().take(12) {
        d.delegation.push(DelegationHop {
            zone: str_field(h, "zone"),
            server: str_field(h, "server"),
            rcode: str_field(h, "rcode"),
            rtt_ms: ns_to_ms(h.get("duration_ns")),
            dnssec: str_field(h, "dnssec"),
            lame: h.get("lame").and_then(Value::as_bool).unwrap_or(false),
        });
    }
}

fn parse_http_tls(diag: &Value, d: &mut WhodisDossier) {
    if let Some(arr) = diag.get("http").and_then(Value::as_array)
        && let Some(best) = arr
            .iter()
            .find(|p| p.get("healthy").and_then(Value::as_bool).unwrap_or(false))
            .or_else(|| arr.first())
    {
        d.web.final_url = str_field(best, "final_url");
        if d.web.final_url.is_empty() {
            d.web.final_url = str_field(best, "url");
        }
        d.web.status = best.get("status").and_then(Value::as_u64).unwrap_or(0) as u16;
        d.web.server = str_field(best, "server");
        d.web.http3 = best.get("http3").and_then(Value::as_bool).unwrap_or(false);
        d.web.hsts = best
            .get("hsts_max_age")
            .and_then(Value::as_u64)
            .is_some_and(|v| v > 0);
        d.web.hsts_preload = best
            .get("hsts_preload")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        d.web.rtt_ms = ns_to_ms(best.get("duration_ns"));
    }
    if let Some(arr) = diag.get("tls").and_then(Value::as_array)
        && let Some(best) = arr
            .iter()
            .find(|p| p.get("verified").and_then(Value::as_bool).unwrap_or(false))
            .or_else(|| arr.first())
    {
        d.tls.verified = best
            .get("verified")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        d.tls.version = str_field(best, "version");
        d.tls.cipher = str_field(best, "cipher_suite");
        d.tls.alpn = str_field(best, "alpn");
        d.tls.issuer = str_field(best, "issuer");
        d.tls.subject = str_field(best, "subject");
        d.tls.ocsp_stapled = best
            .get("ocsp_stapled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        d.tls.sct_count = best.get("sct_count").and_then(Value::as_u64).unwrap_or(0) as u16;
        d.tls.sans = str_vec(best, "dns_names");
        d.tls.chain_subjects = str_vec(best, "chain_subjects");
        d.tls.error = summary(&best["error"]);
        let after = str_field(best, "not_after");
        if !after.starts_with("0001-")
            && let Some(days) = days_since_iso(&after)
        {
            d.tls.days_left = Some(-days);
        }
    }
}

fn parse_mail(diag: &Value, d: &mut WhodisDossier) {
    d.mail.null_mx = diag
        .get("null_mx")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    parse_policies(diag, &mut d.mail);
    if let Some(arr) = diag.get("mail").and_then(Value::as_array) {
        for m in arr.iter().take(6) {
            let host = str_field(m, "host");
            if !host.is_empty() {
                d.mail.mx_hosts.push(host);
            }
            d.mail.starttls |= m.get("starttls").and_then(Value::as_bool).unwrap_or(false);
            d.mail.tls_verified |= m
                .get("tls_verified")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        }
    }
    if let Some(policies) = diag.get("policies") {
        d.mail.mta_sts |= policies["mta_sts"]
            .as_array()
            .is_some_and(|a| !a.is_empty());
        d.mail.tls_rpt |= policies["tls_rpt"]
            .as_array()
            .is_some_and(|a| !a.is_empty());
    }
    parse_mail_records(d);
}

fn parse_mail_records(d: &mut WhodisDossier) {
    for r in &d.dns_records {
        if r.rtype == "MX" {
            let host = r
                .value
                .split_whitespace()
                .last()
                .unwrap_or(&r.value)
                .trim_end_matches('.');
            if !host.is_empty() && !d.mail.mx_hosts.iter().any(|h| h.eq_ignore_ascii_case(host)) {
                d.mail.mx_hosts.push(host.to_string());
            }
        } else if r.owner.starts_with("_mta-sts.") {
            d.mail.mta_sts = true;
        } else if r.owner.starts_with("_smtp._tls.") {
            d.mail.tls_rpt = true;
        }
    }
}

fn parse_investigation(inv: &Value, d: &mut WhodisDossier) {
    d.summary = str_field(inv, "summary");
    if let Some(hp) = inv.get("homepage") {
        parse_homepage(hp, &mut d.web);
    }
    if let Some(comps) = inv.get("components").and_then(Value::as_array) {
        for c in comps.iter().take(16) {
            let ev = c
                .get("evidence")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .map(|e| format!("{}: {}", str_field(e, "field"), str_field(e, "value")))
                .unwrap_or_default();
            d.stack.push(StackEntry {
                category: str_field(c, "category"),
                name: str_field(c, "name"),
                version: str_field(c, "version"),
                role: str_field(c, "role"),
                confidence: str_field(c, "confidence").to_ascii_uppercase(),
                evidence: ev,
            });
        }
    }
    parse_networks(inv, d);
    parse_security_txt(&inv["security_txt"], &mut d.security_txt);
    if let Some(related) = inv["related"].as_array() {
        merge_related(d, related.iter().filter_map(parse_related));
    }
    if let Some(links) = inv.get("links").and_then(Value::as_array) {
        for l in links.iter().take(8) {
            let label = str_field(l, "label");
            let url = str_field(l, "url");
            if !label.is_empty() && !url.is_empty() {
                d.research_links.push((label, url));
            }
        }
    }
}

fn parse_homepage(hp: &Value, web: &mut WebProfile) {
    if web.status == 0 {
        web.status = hp.get("status").and_then(Value::as_u64).unwrap_or(0) as u16;
    }
    if web.final_url.is_empty() {
        web.final_url = str_field(hp, "url");
    }
    web.http_version = str_field(hp, "http_version");
    web.decoded_bytes = hp.get("decoded_bytes").and_then(Value::as_u64).unwrap_or(0) as usize;
    if let Some(sec) = hp.get("security") {
        web.hsts |= sec.get("hsts").and_then(Value::as_bool).unwrap_or(false);
        web.csp |= sec.get("csp").and_then(Value::as_bool).unwrap_or(false);
        web.frame_protection |= sec
            .get("frame_protection")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        web.no_sniff |= sec
            .get("no_sniff")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        web.referrer_policy |= sec
            .get("referrer_policy")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        web.permissions_policy |= sec
            .get("permissions_policy")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    }
    if let Some(assets) = hp.get("assets") {
        web.scripts = assets.get("scripts").and_then(Value::as_u64).unwrap_or(0) as u16;
        web.stylesheets = assets
            .get("stylesheets")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u16;
        web.images = assets.get("images").and_then(Value::as_u64).unwrap_or(0) as u16;
        web.third_party_origins = assets
            .get("third_party_origin_total")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u16;
    }
}

fn parse_networks(inv: &Value, d: &mut WhodisDossier) {
    let Some(nets) = inv.get("networks").and_then(Value::as_array) else {
        return;
    };
    for n in nets.iter().take(12) {
        let ptr = str_vec(n, "ptr").into_iter().next().unwrap_or_default();
        let cidr = str_vec(n, "cidr").into_iter().next().unwrap_or_default();
        d.networks.push(NetworkNode {
            address: str_field(n, "address"),
            ptr,
            fcrdns: str_field(n, "fcrdns"),
            asn: str_field(n, "origin_asn"),
            cidr,
            operator: str_field(n, "operator"),
            provider: str_field(n, "provider"),
            cloud_provider: str_field(n, "cloud_provider"),
            cloud_region: str_field(n, "cloud_region"),
            cloud_service: str_field(n, "cloud_service"),
            cloud_prefix: str_field(n, "cloud_prefix"),
            rpki_status: str_field(n, "rpki_status"),
            country: str_field(n, "country"),
            rtt_ms: 0.0,
        });
    }
}

fn parse_findings(arr: &[Value], out: &mut Vec<DiagFinding>) {
    for f in arr.iter().take(24) {
        let id = str_field(f, "id");
        let sev = FindingSev::parse(&str_field(f, "severity"));
        out.push(DiagFinding {
            axis: axis_for_finding(&id),
            id,
            severity: sev,
            title: str_field(f, "title"),
            summary: str_field(f, "summary"),
            subject: str_field(f, "subject"),
            evidence: summary(&f["evidence"]),
        });
    }
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn str_at(v: &Value, path: &[&str]) -> Option<String> {
    let mut cur = v;
    for k in path {
        cur = cur.get(*k)?;
    }
    cur.as_str().map(ToString::to_string)
}

fn str_vec(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn ns_to_ms(v: Option<&Value>) -> f32 {
    v.and_then(Value::as_u64).unwrap_or(0) as f32 / 1_000_000.0
}

/// Approximate days elapsed since an ISO-8601 date (`YYYY-MM-DD...`). Negative = future.
pub(super) fn days_since_iso(iso: &str) -> Option<i32> {
    let date = iso.get(..10)?;
    let mut parts = date.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    let target_days = civil_to_days(y, m, d);
    let now_days = (now_unix() / 86_400) as i64;
    Some((now_days - target_days).clamp(-40_000, 40_000) as i32)
}

fn civil_to_days(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn v6_fields_and_live_ct_survive_normalization() {
        let data = json!({
            "schema_version":6, "reports":[{
                "diagnosis":{
                    "dnssec_hygiene":{"weak_algorithms":[5],"weak_ds_digests":[1],
                        "excessive_nsec3_iterations":true, "max_nsec3_iterations":151,
                        "near_expiry_signatures":2,"cds_consistency":"mismatch","rdap_dns_ds_match":false},
                    "delegation_health":{"lame_count":1,"glue_ok":true,"soa_ok":false,"edns_ok":true,"tcp_ok":false},
                    "tlsa":[{"present":true,"usage":3,"authenticated":true,"matched":true,"rollover":true}],
                    "tls":[{"error":"expired","chain_subjects":["leaf","ca"],"dns_names":["a.example","b.example"]}],
                    "spf":{"unsafe_all":true,"void_lookups":3,"unresolved":["spf.example"],"perm_error":true},
                    "dmarc":{"p":"reject","sp":"none","pct":0,"adkim":"s","aspf":"r","report_auth":{"ok":false}},
                    "security_txt":{"url":"https://example.org/.well-known/security.txt","contact":["mailto:ops@example.org"],
                        "expires":"2000-01-01T00:00:00Z","canonical":"https://example.org/.well-known/security.txt"}
                },
                "investigation":{
                    "networks":[{"address":"192.0.2.1","cloud_service":"CDN","cloud_prefix":"192.0.2.0/24"}],
                    "related":[{"domain":"a.example","live_state":"current"},{"domain":"old.example","state":"stale"},
                    {"domain":"new.example","state":"future"}]
                },
                "findings":[{"id":"dns.ds","evidence":[{"key_tag":1234}]}]
            }]
        });
        let mut d = parse_response(&data, "example.org", TargetKind::Domain).unwrap();
        finalize_dossier(&mut d);
        assert_eq!(d.schema_version, 6);
        assert_eq!(d.dnssec_hygiene.weak_algorithms, ["5"]);
        assert_eq!(d.dnssec_hygiene.rdap_dns_ds_match, Some(false));
        assert_eq!(d.delegation_health.tcp_ok, Some(false));
        assert!(d.dane.rollover);
        assert_eq!(d.dane.usage, "3");
        assert_eq!(d.tls.chain_subjects, ["leaf", "ca"]);
        assert_eq!(d.tls.error, "expired");
        assert_eq!(d.mail.spf_void_lookups, Some(3));
        assert!(d.mail.spf_unsafe_all);
        assert_eq!(d.mail.dmarc_pct, Some(0));
        assert_eq!(d.mail.dmarc_report_auth, "ok=false");
        assert_eq!(d.security_txt.expired, Some(true));
        assert_eq!(d.networks[0].cloud_service, "CDN");
        assert_eq!(d.findings[0].evidence, "key_tag=1234");
        assert!(d.pivots.iter().any(|p| p.kind == PivotKind::Ip));
        assert!(d.pivots.iter().any(|p| p.kind == PivotKind::San));
        let states: Vec<_> = d
            .pivots
            .iter()
            .filter(|p| p.kind == PivotKind::Related)
            .map(|p| p.live_state)
            .collect();
        assert_eq!(
            states,
            [LiveState::Current, LiveState::Stale, LiveState::Unknown]
        );
    }

    #[test]
    fn missing_unknown_and_wrapped_versions() {
        let data = json!({"diagnosis":{"tls":[], "dmarc":null,"dnssec_hygiene":{"future":true}}});
        let d = parse_response(&data, "example.org", TargetKind::Domain).unwrap();
        assert_eq!(d.schema_version, 6);
        assert_eq!(d.tls.days_left, None);
        assert_eq!(d.dnssec_hygiene.max_nsec3_iterations, None);
        assert_eq!(d.delegation_health.glue_ok, None);
        assert!(!d.mail.dmarc_present);
        let old = json!({"schema_version":5,"reports":[{"subject":{"canonical":"AS1"}}]});
        assert_eq!(
            parse_response(&old, "AS1", TargetKind::Asn)
                .unwrap()
                .schema_version,
            5
        );
        // Empty objects and empty report arrays must return None so native fallback runs.
        assert!(parse_response(&json!({}), "example.org", TargetKind::Domain).is_none());
        assert!(
            parse_response(
                &json!({"schema_version":6,"reports":[]}),
                "example.org",
                TargetKind::Domain
            )
            .is_none()
        );
        // Explicit null or zero hsts_max_age must not mark HSTS enabled.
        for val in [json!(null), json!(0)] {
            let h = json!({"diagnosis":{"http":[{"url":"https://e.test","status":200,"healthy":true,"hsts_max_age":val}]}});
            let parsed = parse_response(&h, "e.test", TargetKind::Domain).unwrap();
            assert!(!parsed.web.hsts);
        }
        // Live whodis v2.6.0 shapes: hostname/current related items, string-array unsafe_all, delegation.delegation_health.
        let live_v6 = json!({
            "schema_version": 6,
            "diagnosis": {
                "spf": {"lookups": 3, "unsafe_all": ["+all"]},
                "delegation": {"delegation_health": {"glue_ok": true, "soa_ok": true, "edns_ok": true, "tcp_ok": true}}
            },
            "investigation": {
                "related": [{"hostname": "api.example.org", "current": "current"}]
            }
        });
        let mut live_d = parse_response(&live_v6, "example.org", TargetKind::Domain).unwrap();
        finalize_dossier(&mut live_d);
        assert!(live_d.mail.spf_unsafe_all);
        assert_eq!(live_d.delegation_health.glue_ok, Some(true));
        assert!(live_d.pivots.iter().any(|p| p.kind == PivotKind::Related
            && p.value == "api.example.org"
            && p.live_state == LiveState::Current));
    }

    #[test]
    fn fallback_is_cached_only_for_unknown_flag_errors() {
        let legacy = AtomicBool::new(false);
        let mut calls = vec![];
        // Transient network failure must NOT permanently latch legacy mode.
        let transient = run_with_fallback(&legacy, "example.org", TargetKind::Domain, |args| {
            calls.push(args.join(" "));
            Some(CmdOut {
                success: false,
                stdout: Vec::new(),
                stderr: b"context deadline exceeded".to_vec(),
            })
        });
        assert!(transient.is_none());
        assert!(!legacy.load(Ordering::Relaxed));
        assert_eq!(calls.len(), 1);

        // Unknown-flag stderr latches legacy mode and retries cleanly.
        calls.clear();
        for _ in 0..2 {
            let data = run_with_fallback(&legacy, "example.org", TargetKind::Domain, |args| {
                calls.push(args.join(" "));
                if args.contains(&"--cloud-ranges") {
                    Some(CmdOut {
                        success: false,
                        stdout: Vec::new(),
                        stderr: b"flag provided but not defined: -cloud-ranges".to_vec(),
                    })
                } else {
                    Some(CmdOut {
                        success: true,
                        stdout: b"{\"subject\":{\"canonical\":\"example.org\"}}".to_vec(),
                        stderr: Vec::new(),
                    })
                }
            });
            assert!(data.is_some());
        }
        assert!(legacy.load(Ordering::Relaxed));
        assert_eq!(
            calls,
            [
                "investigate example.org --json --cloud-ranges --enrich rpki,ct --timeout 5s",
                "investigate example.org --json --timeout 5s",
                "investigate example.org --json --timeout 5s"
            ]
        );
    }

    #[test]
    fn partial_error_nonzero_exit_keeps_valid_json_report() {
        let legacy = AtomicBool::new(false);
        let payload = br#"{"schema_version":6,"reports":[{"subject":{"canonical":"example.com"},"errors":[{"message":"enrichment returned HTTP 502"}]}]}"#;
        let out = run_with_fallback(&legacy, "example.com", TargetKind::Domain, |_| {
            Some(CmdOut {
                success: false,
                stdout: payload.to_vec(),
                stderr: b"whodis: 1 of 1 operations completed with errors".to_vec(),
            })
        })
        .expect("valid JSON stdout preserved despite rc=1");
        let root: Value = serde_json::from_slice(&out).unwrap();
        let d = parse_response(&root, "example.com", TargetKind::Domain).unwrap();
        assert_eq!(d.target, "example.com");
        assert_eq!(d.errors, ["enrichment returned HTTP 502"]);
        assert!(!legacy.load(Ordering::Relaxed));
    }

    #[test]
    fn parses_live_v26_delegation_health_and_policy_map() {
        let data = json!({
            "schema_version": 6,
            "reports": [{
                "diagnosis": {
                    "delegation": {
                        "dnssec_hygiene": {"cds_consistency": "consistent"},
                        "delegation_health": {
                            "zone": "example.test",
                            "child_ns": ["ns1.example.test", "ns2.example.test"],
                            "soa_serials": {"ns1.example.test": 42, "ns2.example.test": 42},
                            "lame_servers": ["ns3.example.test"],
                            "tcp_failures": ["ns4.example.test"]
                        }
                    },
                    "policies": {
                        "mta_sts": ["v=STSv1; id=1;"],
                        "tls_rpt": ["v=TLSRPTv1; rua=mailto:ops@example.test;"]
                    }
                }
            }]
        });
        let d = parse_response(&data, "example.test", TargetKind::Domain).unwrap();
        assert_eq!(d.dnssec_hygiene.cds_consistency, "consistent");
        assert_eq!(d.delegation_health.lame_count, Some(1));
        assert_eq!(d.delegation_health.tcp_ok, Some(false));
        assert_eq!(d.delegation_health.soa_ok, Some(true));
        assert_eq!(d.delegation_health.glue_ok, Some(true));
        assert!(d.mail.mta_sts);
        assert!(d.mail.tls_rpt);
    }

    #[test]
    fn networks_use_short_timeout_without_domain_enrichments() {
        let legacy = AtomicBool::new(false);
        for kind in [TargetKind::Ip, TargetKind::Cidr, TargetKind::Asn] {
            let data = run_with_fallback(&legacy, "target", kind, |args| {
                assert_eq!(args, ["target", "--json", "--timeout", "8s"]);
                Some(CmdOut {
                    success: true,
                    stdout: b"{\"subject\":{\"canonical\":\"target\"}}".to_vec(),
                    stderr: Vec::new(),
                })
            });
            assert!(data.is_some());
        }
    }
}
