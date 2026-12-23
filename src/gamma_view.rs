//! BfS and HKO hourly ambient gamma readings. The simulated crystal and film illustrate
//! relative intensity. They are independent of the agency's sensor hardware.

use crate::{
    ext_ui::{self, ExtClick, ExtCtrl, fill_rect_f, heat_rgb, render_holo_pane, split_body},
    holo::{
        self, color_rgb,
        fb::PixelFb,
        stage25d::{self, Box3D, StageBox25},
    },
    model::{ExtPayload, SnapshotLookup},
    palette::Palette,
    providers::gamma::{self, GammaSnapshot, GammaStation, Group},
    scenes::SceneState,
    theme::{self, AMBER, MINT, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::{f32::consts::TAU, ops::Range};

const PILLS: [&str; 3] = [" CRYSTAL SIM ", " FILM SIM ", " DOSE RATES "];
const RAIL_TOP: u16 = 4;

fn ctrl(st: &SceneState) -> ExtCtrl {
    st.tracking.map(|t| t.ext).unwrap_or_default()
}

fn payload(snaps: &dyn SnapshotLookup) -> Option<&GammaSnapshot> {
    match snaps.get("gamma_lab")?.ext.as_deref()? {
        ExtPayload::Gamma(v) => Some(v),
        _ => None,
    }
}

fn snapshot_for<'a>(st: &SceneState<'a>) -> Option<Group<'a>> {
    let data = if st.demo {
        gamma::recorded_for(crate::places::index(st))
    } else {
        payload(st.snapshots)?
    };
    Some(data.group(crate::places::index(st)))
}

pub(crate) fn item_count(snaps: &dyn SnapshotLookup, place: usize) -> usize {
    payload(snaps)
        .filter(|s| s.live)
        .unwrap_or_else(|| gamma::recorded_for(place))
        .group(place)
        .stations
        .len()
}

fn window(len: usize, sel: usize, capacity: usize) -> Range<usize> {
    let count = len.min(capacity);
    let first = sel.saturating_sub(count / 2).min(len - count);
    first..first + count
}

fn rail_capacity(r: Rect) -> usize {
    usize::from(r.height.saturating_sub(RAIL_TOP) / 2)
}

fn ascii_capacity(r: Rect) -> usize {
    usize::from(r.height.saturating_sub(3))
}

pub(crate) fn pick_click(r: Rect, col: u16, row_y: u16, st: &SceneState) -> Option<ExtClick> {
    if !r.contains((col, row_y).into()) {
        return None;
    }
    if gamma::single_site(crate::places::index(st)) && row_y != r.y {
        return None;
    }
    if row_y < r.y + 2 {
        return ext_ui::pick_standard(r, col, row_y, PILLS, RAIL_TOP, 2, 0);
    }
    if !holo::grid::fits(r, st) {
        return None;
    }
    let (main, rail) = split_body(r);
    let (capacity, offset) = if let Some(side) = rail.filter(|s| col >= s.x) {
        (
            rail_capacity(side),
            usize::from(row_y.checked_sub(side.y + RAIL_TOP)? / 2),
        )
    } else if !holo::grid::graphical(st) {
        (
            ascii_capacity(main),
            usize::from(row_y.checked_sub(main.y + 3)?),
        )
    } else {
        return None;
    };
    let count = snapshot_for(st)?.stations.len();
    let sel = ctrl(st).resolved_item(count, st.tick, 90);
    window(count, sel, capacity).nth(offset).map(ExtClick::Item)
}

pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = ctrl(st);
    let place = crate::places::index(st);
    let location = gamma::PLACES.get(place);
    let region = location.map_or("Unknown region", |p| p.name);
    let site = location.filter(|_| gamma::single_site(place));
    let hk = place == gamma::HK;
    let failed = st
        .snapshots
        .get("gamma_lab")
        .is_some_and(|s| s.error.is_some());
    let snap = snapshot_for(st);
    let status = match &snap {
        Some(g) if g.stations.is_empty() => "NO DATA",
        Some(g) if !g.live => "ARCHIVE",
        Some(_) if failed => "CACHED",
        Some(_) => "LIVE",
        None if failed => "ERROR",
        None => "WAIT",
    };
    let title = if hk {
        format!(" HKO {status}  Provisional")
    } else {
        format!(" BfS {status}  {}", site.map_or(region, |p| p.id))
    };
    if r.width < 76 {
        let head = row(r, 0);
        theme::fill(buf, head, theme::BAR);
        let title_area = if r.width >= 48 {
            theme::trailing(buf, head, PILLS[usize::from(c.view % 3)], fg(TEAL))
        } else {
            head
        };
        theme::ellipsize(buf, title_area, &title, bold(TEAL));
    } else {
        ext_ui::draw_header(
            buf,
            r,
            &title,
            PILLS,
            c.view % 3,
            if hk {
                " HKO / 1h / UTC "
            } else {
                " ODL / 1h / UTC "
            },
            MINT,
        );
    }
    let Some(snap) = snap.filter(|g| !g.stations.is_empty()) else {
        if let Some(site) = site {
            theme::ellipsize(buf, row(r, 1), site.name, bold(TEAL));
            theme::ellipsize(buf, row(r, 2), "No tested hourly reading", bold(AMBER));
            theme::ellipsize(buf, row(r, 3), site.region, fg(MUTED));
            return;
        }
        theme::ellipsize(
            buf,
            row(r, 1),
            &format!(" {region} / no hourly readings"),
            bold(AMBER),
        );
        return;
    };
    let sel = c.resolved_item(snap.stations.len(), st.tick, 90);
    draw_subbar(buf, r, &snap.stations[sel], c, site.is_some());
    if !holo::grid::fits(r, st) {
        return;
    }
    let (main_r, rail_r) = split_body(r);
    if !holo::grid::graphical(st) {
        if let Some(site) = site {
            draw_site(
                buf,
                Rect {
                    width: r.width,
                    ..main_r
                },
                site,
                &snap.stations[sel],
            );
            return;
        }
        render_ascii(buf, main_r, &snap, sel);
    } else {
        render_holo(buf, main_r, st, &snap, sel, c);
    }
    if let Some(rail) = rail_r {
        if let Some(site) = site {
            theme::fill(buf, rail, theme::PANEL);
            draw_site(buf, rail, site, &snap.stations[sel]);
        } else {
            draw_rail(buf, rail, &snap, sel);
        }
    }
}

fn draw_subbar(buf: &mut Buffer, r: Rect, s: &GammaStation, c: ExtCtrl, site: bool) {
    let area = if r.width >= 96 {
        let mode = if site {
            "SITE"
        } else if c.pinned {
            "LOCK"
        } else {
            "SCAN"
        };
        theme::trailing(buf, row(r, 1), &format!(" 1h / {mode} "), fg(TEAL))
    } else {
        row(r, 1)
    };
    if area.width < 54 {
        theme::ellipsize(
            buf,
            area,
            &format!(" {:.3} µSv/h  {}", s.total_usvh, s.name),
            bold(MINT),
        );
        return;
    }
    if s.hong_kong() {
        theme::fields(
            buf,
            area,
            &format!(
                " {:.2} µSv/h | {} | {} | provisional",
                s.total_usvh,
                s.name,
                s.end.format("%Y-%m-%d %H:%MZ")
            ),
            bold(MINT),
        );
        return;
    }
    let line = format!(
        " {:.3} µSv/h | {} | end {} | {} | {}",
        s.total_usvh,
        s.name,
        s.end.format("%Y-%m-%d %H:%MZ"),
        s.id,
        elevation(s)
    );
    theme::fields(buf, area, &line, bold(MINT));
}

fn station_meta(s: &GammaStation) -> String {
    if s.hong_kong() {
        return "Hong Kong Observatory".into();
    }
    format!("{} | {}", s.id, elevation(s))
}

fn elevation(s: &GammaStation) -> String {
    s.altitude_m
        .map_or_else(|| "alt --".into(), |v| format!("alt {v} m"))
}

fn part(v: Option<f64>) -> String {
    v.map_or_else(|| "--".into(), |v| format!("{v:.3}"))
}

fn parts(s: &GammaStation) -> String {
    if s.hong_kong() {
        return "HKO / provisional hourly total".into();
    }
    format!(
        "Cosmic {} / terrestrial {} µSv/h",
        part(s.cosmic_usvh),
        part(s.terrestrial_usvh)
    )
}

fn draw_site(buf: &mut Buffer, r: Rect, site: &crate::places::Place, s: &GammaStation) {
    theme::ellipsize(buf, row(r, 0), &s.name, bold(TEAL));
    let date = if r.width < 22 {
        "%m-%d %H:%MZ"
    } else {
        "End %Y-%m-%d %H:%MZ"
    };
    write(buf, row(r, 1), &s.end.format(date).to_string(), fg(TEAL));
    theme::ellipsize(buf, row(r, 2), site.region, fg(MUTED));
    theme::fields(
        buf,
        row(r, 3),
        &format!("{} | {}", s.id, elevation(s)),
        fg(MUTED),
    );
    if let Some((lat, lon)) = site.coordinates {
        write(buf, row(r, 4), &format!("{lat:.2}°N {lon:.2}°E"), fg(MUTED));
    }
    for (i, (label, reading)) in [
        ("Total", Some(s.total_usvh)),
        ("Cosmic", s.cosmic_usvh),
        ("Terrestrial", s.terrestrial_usvh),
    ]
    .into_iter()
    .enumerate()
    {
        let line = row(r, 6 + i as u16);
        let label_area =
            theme::trailing(buf, line, &format!("{} µSv/h", part(reading)), bold(MINT));
        theme::ellipsize(buf, label_area, label, fg(TEAL));
    }
    theme::ellipsize(buf, row(r, 10), "BfS ODL / 1-hour reading", fg(MUTED));
}

fn render_holo(
    buf: &mut Buffer,
    r: Rect,
    st: &SceneState,
    snap: &Group<'_>,
    sel: usize,
    c: ExtCtrl,
) {
    let pal = theme::pal();
    let view = c.view % 3;
    let phase = stage25d::anim_phase(st.tick, 90);
    let companion = ext_ui::companion(r, st, view);
    let s = &snap.stations[sel];
    let components = view == 2 && snap.stations.len() == 1;
    let sig = holo::sig_hash(&[
        453,
        u64::from(companion),
        u64::from(view),
        sel as u64,
        crate::places::index(st) as u64,
        s.total_usvh.to_bits(),
        snap.latest.unwrap_or_default(),
        if components {
            holo::sig_hash(&[
                s.cosmic_usvh.map_or(u64::MAX, f64::to_bits),
                s.terrestrial_usvh.map_or(u64::MAX, f64::to_bits),
            ])
        } else if view == 2 {
            let mut sig = holo::Signature::new();
            for i in window(snap.stations.len(), sel, 10) {
                sig.push(snap.stations[i].total_usvh.to_bits());
            }
            sig.finish()
        } else {
            0
        },
        c.zoom as u64,
        u64::from(st.camera.yaw_off.to_bits()),
        u64::from(st.camera.pitch_off.to_bits()),
        if view == 2 {
            0
        } else {
            stage25d::anim_step(st.tick, 90)
        },
        u64::from(holo::palette_hash(pal)),
    ]);
    render_holo_pane(
        buf,
        ext_ui::chamber(r),
        453,
        sig,
        u64::from(view),
        |_, _| {},
        |fb, p| match view {
            0 if companion => ext_ui::pair(
                fb,
                p,
                |fb| draw_scintillator_3d(fb, p, st, snap, sel, phase, c),
                |fb| draw_autoradiograph(fb, p, snap, sel, phase),
            ),
            0 => draw_scintillator_3d(fb, p, st, snap, sel, phase, c),
            1 => draw_autoradiograph(fb, p, snap, sel, phase),
            _ => draw_dose_rates(fb, p, snap, sel),
        },
    );
    let txt = if components {
        format!(" Total {:.3} µSv/h | {}", s.total_usvh, parts(s))
    } else {
        format!(
            " {} | {} | {}",
            s.end.format("%Y-%m-%d %H:%MZ"),
            parts(s),
            station_meta(s)
        )
    };
    theme::fields(buf, ext_ui::caption(r), &txt, fg(TEAL));
}

fn draw_scintillator_3d(
    fb: &mut PixelFb,
    pal: Palette,
    st: &SceneState,
    snap: &Group<'_>,
    sel: usize,
    phase: f32,
    c: ExtCtrl,
) {
    let yaw = 0.55 + st.camera.yaw_off + phase * 0.3;
    let pitch = (0.34 + st.camera.pitch_off).clamp(0.10, 1.15);
    let zoom = c.zoom_factor();
    let stage = StageBox25::chamber(
        yaw,
        pitch,
        6.0,
        Box3D::new(-2.1 / zoom, 2.1 / zoom, -1.4, 1.4, -2.1 / zoom, 2.1 / zoom),
        fb,
    );
    let primary = color_rgb(pal.primary);
    let secondary = color_rgb(pal.secondary);
    let text = color_rgb(pal.text);
    let dose = snap.stations[sel].total_usvh as f32;
    let norm = ((dose.log10() + 1.5) / 1.5).clamp(0.1, 1.0);

    // Logarithmic decade containment rings around the NaI(Tl) crystal core.
    for (k, r_ring) in [0.95f32, 1.45, 1.95].into_iter().enumerate() {
        let mut prev = stage.pt((r_ring, 0.0, 0.0)).0;
        for s in 1..=36 {
            let a = TAU * s as f32 / 36.0;
            let next = stage.pt((r_ring * a.cos(), 0.0, r_ring * a.sin())).0;
            fb.line_aa(
                prev,
                next,
                if k == 2 { primary } else { secondary },
                0.85,
                1.8,
                0.52,
                true,
            );
            prev = next;
        }
    }
    // Translucent 3D NaI(Tl) crystal monolith + inner photomultiplier tube core.
    stage25d::draw_glass_prism(
        fb,
        &stage,
        Box3D::new(-0.55, 0.55, -0.95, 0.95, -0.55, 0.55),
        primary,
        text,
        92,
        false,
    );
    stage25d::draw_glass_prism(
        fb,
        &stage,
        Box3D::new(-0.28, 0.28, -0.65, 0.65, -0.28, 0.28),
        text,
        primary,
        64,
        false,
    );
    // Stochastic gamma scintillation flashes inside and radiating from crystal!
    let flashes = (6 + (norm * 14.0) as usize).min(20);
    let seed = (phase * 30.0) as u32;
    for k in 0..flashes {
        let h = (k as u32).wrapping_mul(2_654_435_761) ^ seed.wrapping_mul(224_682_251);
        let fx = (((h & 0xFF) as f32 / 255.0) - 0.5) * 1.1;
        let fy = ((((h >> 8) & 0xFF) as f32 / 255.0) - 0.5) * 1.7;
        let fz = ((((h >> 16) & 0xFF) as f32 / 255.0) - 0.5) * 1.1;
        let (pt, _) = stage.pt((fx, fy, fz));
        let (outer, _) = stage.pt((fx * 2.1, fy * 1.3, fz * 2.1));
        fb.line_aa(pt, outer, primary, 0.9, 2.5, 0.72, true);
        fb.dot_glow(pt.0, pt.1, text, 2.8, 9.5, 0.95, true);
    }
}

fn draw_autoradiograph(fb: &mut PixelFb, pal: Palette, snap: &Group<'_>, sel: usize, phase: f32) {
    let (cx, cy) = (fb.w as f32 * 0.50, fb.h as f32 * 0.51);
    let rad = (fb.w.min(fb.h) as f32) * 0.42;
    let dose = snap.stations[sel].total_usvh as f32;
    let grains = 80 + (dose * 650.).min(180.) as usize;
    for k in 0..grains {
        let h = (k as u32).wrapping_mul(1_597_334_677) ^ 0xA5A5_1234;
        let a = ((h & 0xFFFF) as f32 / 65535.0) * TAU + phase * 0.15;
        let r = (((h >> 16) as f32 / 65535.0).powf(0.65)) * rad;
        let px = cx + r * a.cos();
        let py = cy + r * a.sin();
        let col = heat_rgb(pal, (1.0 - r / rad).clamp(0.0, 1.0));
        fb.dot_glow(px, py, col, 1.4, 4.5, 0.78, true);
    }
    fb.ring_aa(cx, cy, rad, color_rgb(pal.edge), 1.1, 2.0, 0.65, false);
}

// A single station shows its three published fields on a shared scale.
// A region compares station totals, even when rounded components differ.
fn draw_dose_rates(fb: &mut PixelFb, pal: Palette, snap: &Group<'_>, sel: usize) {
    let mut rates = [None; 10];
    let (count, active) = if let [s] = snap.stations {
        rates[..3].copy_from_slice(&[Some(s.total_usvh), s.cosmic_usvh, s.terrestrial_usvh]);
        (3, 0)
    } else {
        let visible = window(snap.stations.len(), sel, rates.len());
        for (slot, s) in rates.iter_mut().zip(&snap.stations[visible.clone()]) {
            *slot = Some(s.total_usvh);
        }
        (visible.len(), sel - visible.start)
    };
    let rows = ext_ui::BarRows::new(fb, count);
    let max = rates.into_iter().flatten().fold(0.001, f64::max);
    for (j, rate) in rates.into_iter().enumerate() {
        let Some(rate) = rate else {
            continue;
        };
        let width = (rate / max) as f32 * rows.width;
        let color = if j == active {
            pal.primary
        } else {
            pal.secondary
        };
        fill_rect_f(
            fb,
            rows.left,
            rows.y(j),
            width,
            rows.height,
            color_rgb(color),
            if j == active { 0.95 } else { 0.6 },
        );
    }
}

fn draw_rail(buf: &mut Buffer, r: Rect, snap: &Group<'_>, sel: usize) {
    theme::fill(buf, r, theme::PANEL);
    let n = snap.stations.len();
    let head = theme::trailing(buf, row(r, 0), &format!("{}/{} ", sel + 1, n), fg(TEAL));
    theme::ellipsize(buf, head, snap.name, bold(TEAL));
    write(
        buf,
        row(r, 1),
        &format!(
            " Mean {:.3}  Max {:.3} µSv/h",
            snap.mean_usvh, snap.peak_usvh
        ),
        fg(MINT),
    );
    write(buf, row(r, 2), " Latest per site / 1h ends UTC", fg(MUTED));
    write(buf, row(r, 3), " [W/S] Station   [A/D] View", fg(MUTED));
    for (line, i) in window(n, sel, rail_capacity(r)).enumerate() {
        let s = &snap.stations[i];
        let y = RAIL_TOP + line as u16 * 2;
        let sty = if i == sel {
            theme::selected()
        } else {
            fg(TEAL)
        };
        let mark = if i == sel { "▸" } else { " " };
        let label = theme::trailing(buf, row(r, y), &format!("{:.3} µSv/h ", s.total_usvh), sty);
        theme::ellipsize(buf, label, &format!("{mark}{}", s.name), sty);
        write(
            buf,
            row(r, y + 1),
            &format!(
                " {}  {}",
                if s.hong_kong() { "HKO" } else { &s.id },
                s.end.format("%Y-%m-%d %H:%MZ")
            ),
            fg(MUTED),
        );
    }
}

fn render_ascii(buf: &mut Buffer, r: Rect, snap: &Group<'_>, sel: usize) {
    let selected = &snap.stations[sel];
    if r.width < 32 {
        theme::ellipsize(buf, row(r, 0), &selected.name, fg(TEAL));
        write(
            buf,
            row(r, 1),
            &selected.end.format("%m-%d %H:%MZ").to_string(),
            fg(MINT),
        );
    } else {
        theme::fields(
            buf,
            row(r, 0),
            &format!(
                " End {} | {}",
                selected.end.format("%Y-%m-%d %H:%MZ"),
                station_meta(selected)
            ),
            fg(TEAL),
        );
        theme::fields(buf, row(r, 1), &format!(" {}", parts(selected)), fg(MINT));
    }
    theme::fields(
        buf,
        row(r, 2),
        &format!(
            " {}/{} latest | Mean {:.3} µSv/h | Max {:.3} µSv/h | Hour ending UTC",
            sel + 1,
            snap.stations.len(),
            snap.mean_usvh,
            snap.peak_usvh
        ),
        fg(MUTED),
    );
    for (line, i) in window(snap.stations.len(), sel, ascii_capacity(r)).enumerate() {
        let s = &snap.stations[i];
        let style = if i == sel {
            theme::selected()
        } else {
            fg(TEAL)
        };
        let mut area = row(r, 3 + line as u16);
        if area.width >= 57 {
            area = theme::trailing(
                buf,
                area,
                &s.end.format("%Y-%m-%d %H:%MZ ").to_string(),
                fg(MUTED),
            );
        }
        let mark = if i == sel { ">" } else { " " };
        theme::ellipsize(
            buf,
            area,
            &format!("{mark} {:.3} µSv/h  {}", s.total_usvh, s.name),
            style,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::Kind, places::Choice};
    use std::collections::BTreeMap;

    fn text(buf: &Buffer) -> String {
        buf.content.iter().map(|cell| cell.symbol()).collect()
    }

    #[test]
    fn hong_kong_has_a_station_list_without_invented_components() {
        let track = Choice {
            kind: Kind::GammaLab,
            index: gamma::HK,
        }
        .tracking();
        let sources = BTreeMap::new();
        let mut st = SceneState::demo_for_test(&sources, &track);
        st.ascii = true;
        let r = Rect::new(0, 0, 120, 33);
        let mut buf = Buffer::empty(r);
        render(&mut buf, r, &st);
        let out = text(&buf);
        assert_eq!(item_count(&sources, gamma::HK), 12);
        for label in [
            "HKO ARCHIVE",
            "Provisional",
            "Ping Chau",
            "Chek Lap Kok",
            "07:00Z",
        ] {
            assert!(out.contains(label), "{label} {out}");
        }
        for label in ["Cosmic", "terrestrial", "BfS", "alt --"] {
            assert!(!out.contains(label), "{label}");
        }
    }

    #[test]
    fn an_explicit_station_uses_its_own_id_or_shows_unavailable() {
        let place = gamma::PLACES
            .iter()
            .position(|p| p.id == "DEZ2978")
            .unwrap();
        let mut track = Choice {
            kind: Kind::GammaLab,
            index: place,
        }
        .tracking();
        track.ext.pinned = true;
        track.ext.item = 82;
        let sources = BTreeMap::new();
        let mut st = SceneState::demo_for_test(&sources, &track);
        st.ascii = true;
        let r = Rect::new(0, 0, 54, 16);
        let mut buf = Buffer::empty(r);
        render(&mut buf, r, &st);
        let out = text(&buf);
        assert_eq!(item_count(&sources, place), 1);
        for expected in [
            "DEZ2978",
            "Zugspitze",
            "0.136 µSv/h",
            "0.093 µSv/h",
            "0.042 µSv/h",
            "2656 m",
            "Bayern",
            "47.42°N 10.98°E",
        ] {
            assert!(out.contains(expected), "{expected}: {out}");
        }
        // 160 pixels leave 136 for this chart. The station's published
        // 0.136, 0.093 and 0.042 must be separate from one another.
        let mut fb = PixelFb::default();
        fb.resize_clear(160, 96);
        let bars = ext_ui::BarRows::new(&fb, 3);
        draw_dose_rates(&mut fb, theme::pal(), &gamma::recorded().group(place), 0);
        for (i, expected) in [136., 93., 42.].into_iter().enumerate() {
            let start = bars.center(i) as usize * fb.w * 4;
            let pixels = fb.rgba[start..start + fb.w * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] != 0)
                .count();
            assert!((pixels as f32 - expected).abs() <= 1.);
        }
        let missing = gamma::parse_bfs_odl(&serde_json::json!({"features":[{"properties":{
            "id":"DEZ0824","kenn":"064390021","name":"Bad Schwalbach",
            "site_status":1,"validated":1,"value":0.122,"unit":"µSv/h","nuclide":"Gamma-ODL-Brutto",
            "duration":"1h","start_measure":"2026-12-21T08:00:00Z","end_measure":"2026-12-21T09:00:00Z"
        }}]})).unwrap();
        let live = crate::model::Snapshot {
            ext: Some(ExtPayload::Gamma(missing.into()).into()),
            ..Default::default()
        };
        let sources = BTreeMap::from([("gamma_lab".into(), live)]);
        let mut st = SceneState::demo_for_test(&sources, &track);
        st.demo = false;
        let mut buf = Buffer::empty(r);
        render(&mut buf, r, &st);
        let out = text(&buf);
        assert_eq!(item_count(&sources, place), 0);
        assert!(out.contains("NO DATA") && out.contains("Zugspitze"));
        assert!(!out.contains("µSv/h") && !out.contains("Bad Schwalbach"));
    }

    #[test]
    fn live_payload_errors_do_not_substitute_archived_stations() {
        let track = Choice {
            kind: Kind::GammaLab,
            index: 11,
        }
        .tracking();
        let mut network = gamma::demo_gamma();
        network.live = true;
        for (error, available, status) in [
            (false, true, "LIVE"),
            (true, true, "CACHED"),
            (true, false, "ERROR"),
        ] {
            let snapshot = crate::model::Snapshot {
                error: error.then(|| "unavailable".into()),
                ext: available.then(|| ExtPayload::Gamma(network.clone().into()).into()),
                ..Default::default()
            };
            let sources = BTreeMap::from([("gamma_lab".into(), snapshot)]);
            let mut st = SceneState::demo_for_test(&sources, &track);
            st.demo = false;
            st.ascii = true;
            let r = Rect::new(0, 0, 90, 20);
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &st);
            let out = text(&buf);
            assert!(out.contains(status) && out.contains("Berlin"));
            assert_eq!(out.contains("µSv/h"), available);
            assert_eq!(out.contains("06:00Z"), available);
        }
    }

    #[test]
    fn rows_follow_region_and_selection_beyond_first_page() {
        let sources = BTreeMap::new();
        let mut track = Choice {
            kind: Kind::GammaLab,
            index: 9,
        }
        .tracking();
        let len = item_count(&sources, track.place);
        assert_eq!(len, 303);
        track.ext.pinned = true;
        track.ext.item = len - 1;
        let mut st = SceneState::demo_for_test(&sources, &track);
        st.ascii = true;
        let r = Rect::new(2, 3, 112, 20);
        let mut buf = Buffer::empty(r);
        render(&mut buf, r, &st);
        let out = text(&buf);
        for needle in [
            "ARCHIVE",
            "Bayern",
            "303/303",
            "Üchtelhausen",
            "2026-12-21 09:00Z",
            "DEZ2844",
        ] {
            assert!(out.contains(needle), "{needle}: {out}");
        }
        assert_eq!(
            pick_click(r, r.right() - 2, r.bottom() - 1, &st),
            Some(ExtClick::Item(len - 1))
        );
        assert_eq!(
            pick_click(r, r.x + 1, r.bottom() - 2, &st),
            Some(ExtClick::Item(len - 2))
        );
        assert_eq!(pick_click(r, r.right() - 1, r.y + 3, &st), None);
    }

    #[test]
    fn unicode_clipping_preserves_station_and_source_status() {
        let sources = BTreeMap::new();
        let mut track = Choice {
            kind: Kind::GammaLab,
            index: 3,
        }
        .tracking();
        track.ext.pinned = true;
        track.ext.item = gamma::recorded()
            .group(3)
            .stations
            .iter()
            .position(|s| s.name == "Aerzen/Königsförde")
            .unwrap();
        let mut st = SceneState::demo_for_test(&sources, &track);
        st.ascii = true;
        for width in [16, 31, 47, 76, 78, 100] {
            let r = Rect::new(1, 1, width, 16);
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &st);
            let out = text(&buf);
            assert!(out.contains("ARCHIVE"));
            assert!(out.contains("µSv/h"));
            if width >= 78 {
                assert!(out.contains("Aerzen/Königsförde"));
            }
        }
        st.demo = false;
        let r = Rect::new(1, 1, 74, 10);
        let mut buf = Buffer::empty(r);
        render(&mut buf, r, &st);
        let out = text(&buf);
        assert!(out.contains("WAIT") && !out.contains("µSv/h"));
    }
}
