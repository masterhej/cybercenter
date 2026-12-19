use crate::{
    holo::{self, kitty},
    ocean_cargo_ctrl::{self as ctrl, CargoCtrl, Pick, SECTORS},
    ocean_cargo_gpu::{self as gpu, MAP, RULER},
    providers::ocean_ais::{Class, OceanSnapshot, Vessel},
    scenes::SceneState,
    theme::{self, AMBER, BAR, MINT, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use sgp4::chrono::{DateTime, Utc};

const FILTERS: [&str; 3] = ["CARGO + TANKER", "CARGO ONLY", "TANKER ONLY"];
pub(crate) const NOAA: &str = "https://coast.noaa.gov/accessais/";
const HELP: &str = " A/D Sector  W/S Ship  V Class  F Clear Lock  +/- Replay Minute  T Play/Pause";

fn state(st: &SceneState) -> CargoCtrl {
    st.tracking.map(|s| s.ocean_cargo).unwrap_or_default()
}
fn area(r: Rect) -> Option<Rect> {
    (r.width >= 91 && r.height >= 27).then(|| Rect::new(r.x, r.y + 2, r.width, r.height - 3))
}
fn subtitle(c: CargoCtrl, s: Option<&OceanSnapshot>, st: &SceneState) -> String {
    let name = SECTORS[c.zone].name;
    let tag = if c.archive() {
        "NOAA / REPLAY 2025-01-15"
    } else if st.demo {
        "KYSTVERKET / ARCHIVE 2026-12-19"
    } else if s.is_none() {
        "KYSTVERKET / NO LIVE REPORT"
    } else if s.is_some_and(|s| st.clock.saturating_sub(s.as_of as u64) > 190) {
        "KYSTVERKET / DELAYED REGIONAL"
    } else {
        "KYSTVERKET / LIVE REGIONAL"
    };
    format!(" {name} | {tag}")
}
fn fix_time(clock: i64) -> String {
    DateTime::<Utc>::from_timestamp(clock, 0)
        .map_or_else(|| "--:--:--".into(), |t| t.format("%H:%M:%S").to_string())
}
fn label(v: &Vessel) -> &'static str {
    if v.class == Class::Cargo {
        "CARGO"
    } else {
        "TANKER"
    }
}
fn speed(v: &Vessel) -> String {
    v.speed_kt
        .map_or_else(|| "-- kt".into(), |x| format!("{x:.1} kt"))
}
fn course(v: &Vessel) -> String {
    v.course_deg
        .map_or_else(|| "-- deg".into(), |x| format!("{x:03.0} deg"))
}

fn txt(buf: &mut Buffer, a: Rect, x: f32, y: f32, s: &str, style: Style) {
    let x = (x * f32::from(a.width)) as u16;
    let y = (y * f32::from(a.height)) as u16;
    write(
        buf,
        Rect::new(a.x + x, a.y + y, a.width.saturating_sub(x + 2), 1),
        s,
        style,
    );
}

fn side(buf: &mut Buffer, a: Rect, c: CargoCtrl, rows: &[&Vessel], clock: i64) {
    txt(buf, a, 0.728, 0.055, FILTERS[c.filter], bold(TEAL));
    txt(
        buf,
        a,
        0.728,
        0.117,
        &format!("{} visible reports", rows.len()),
        fg(MUTED),
    );
    if let Some(v) = c.focus(rows) {
        selected(buf, a, v, c, clock);
    } else {
        txt(buf, a, 0.728, 0.270, "NO FIX IN THIS VIEW", bold(AMBER));
    }
    txt(buf, a, 0.728, 0.536, "AIS ROSTER / SELECT", bold(TEAL));
    for (i, v) in roster(rows, c).iter().enumerate() {
        txt(
            buf,
            a,
            0.728,
            roster_y(i),
            &v.name,
            if v.class == Class::Cargo {
                fg(MINT)
            } else {
                fg(AMBER)
            },
        );
    }
}
fn selected(buf: &mut Buffer, a: Rect, v: &Vessel, c: CargoCtrl, clock: i64) {
    let data = format!("{}  {}", speed(v), course(v));
    let name = format!(
        "{} {}",
        if c.selected.is_some() { "+" } else { ">" },
        v.name
    );
    txt(buf, a, 0.728, 0.247, &name, bold(MINT));
    txt(
        buf,
        a,
        0.728,
        0.300,
        &format!("{} / {}", label(v), v.mmsi),
        fg(MUTED),
    );
    txt(buf, a, 0.728, 0.359, &data, bold(AMBER));
    txt(
        buf,
        a,
        0.728,
        0.432,
        &format!(
            "{} UTC / {}s",
            fix_time(v.reported_at),
            (clock - v.reported_at).max(0)
        ),
        fg(TEAL),
    );
}
fn roster<'a>(rows: &[&'a Vessel], c: CargoCtrl) -> Vec<&'a Vessel> {
    let i = c
        .selected
        .and_then(|id| rows.iter().position(|v| v.mmsi == id))
        .unwrap_or(0);
    rows[(i / 4 * 4).min(rows.len())..]
        .iter()
        .take(4)
        .copied()
        .collect()
}
fn roster_y(i: usize) -> f32 {
    0.592 + i as f32 * 0.056
}

fn compact(
    buf: &mut Buffer,
    r: Rect,
    c: CargoCtrl,
    rows: &[&Vessel],
    s: Option<&OceanSnapshot>,
    clock: u64,
) {
    write(
        buf,
        row(r, 2),
        &format!(" {} | {} visible", FILTERS[c.filter], rows.len()),
        bold(TEAL),
    );
    if let Some(v) = c.focus(rows) {
        write(
            buf,
            row(r, 3),
            &format!(" {} / {}", label(v), v.name),
            bold(MINT),
        );
        write(
            buf,
            row(r, 4),
            &format!(
                " {} | {} | report {} UTC",
                speed(v),
                course(v),
                fix_time(v.reported_at)
            ),
            fg(AMBER),
        );
    } else {
        write(buf, row(r, 3), " No recent report in this view", fg(AMBER));
    }
    let time = s.map_or(clock as i64, |s| s.as_of);
    write(
        buf,
        row(r, 5),
        &format!(" {} UTC | NOT FOR NAVIGATION", fix_time(time)),
        fg(MUTED),
    );
    write(
        buf,
        row(r, 6),
        " A/D Sector  W/S Ship  V Class  +/- Replay Minute",
        fg(MUTED),
    );
}

fn canvas_text(
    buf: &mut Buffer,
    a: Rect,
    c: CargoCtrl,
    s: Option<&OceanSnapshot>,
    rows: &[&Vessel],
    clock: u64,
) {
    txt(buf, a, 0.036, 0.042, "OBSERVED AIS / REGIONAL", bold(TEAL));
    let palette = theme::pal();
    txt(
        buf,
        a,
        0.40,
        0.042,
        "• CARGO",
        Style::default().fg(palette.primary),
    );
    txt(
        buf,
        a,
        0.51,
        0.042,
        "• TANKER",
        Style::default().fg(palette.warn),
    );
    let report_clock = s.filter(|s| s.archive).map_or(clock as i64, |s| s.as_of);
    side(buf, a, c, rows, report_clock);
    if c.focus(rows).is_some() {
        txt(buf, a, 0.733, 0.812, "TRAIL / MAGNIFIED", bold(TEAL));
    }
    let time = s.map_or(clock as i64, |s| s.as_of);
    let status = if c.archive() {
        format!(
            " NOAA SAMPLE  {} UTC | {}",
            fix_time(time),
            if c.touring() { "PLAY" } else { "HOLD" }
        )
    } else if let Some(s) = s {
        format!(
            " {} UTC AS OF | COVERAGE IS NOT CONTINUOUS",
            fix_time(s.as_of)
        )
    } else {
        " LIVE SOURCE UNAVAILABLE / NO SYNTHETIC CONTACTS".into()
    };
    txt(buf, a, 0.073, 0.820, &status, bold(TEAL));
    if c.archive() {
        txt(buf, a, 0.073, 0.951, "00:00", fg(MUTED));
        txt(buf, a, 0.655, 0.951, "00:20", fg(MUTED));
    } else {
        txt(
            buf,
            a,
            0.073,
            0.913,
            "Commercial reports only. Not for navigation.",
            fg(MUTED),
        );
    }
}

pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = state(st);
    let s = ctrl::source(st.snapshots, st.demo, c, st.tick);
    let rows = ctrl::visible(s, c, st.clock);
    let head = row(r, 0);
    theme::fill(buf, head, BAR);
    write(buf, head, " OCEAN CARGO RADAR", bold(TEAL));
    if r.width >= 46 {
        theme::right(
            buf,
            head,
            if c.selected.is_some() {
                "[LOCK]"
            } else {
                "[SCAN]"
            },
            bold(MINT),
        );
    }
    write(buf, row(r, 1), &subtitle(c, s, st), fg(MUTED));
    let Some(a) = area(r) else {
        compact(buf, r, c, &rows, s, st.clock);
        return;
    };
    let p = theme::pal();
    let signature = holo::sig_hash(&[
        0x4f43_4541_4e41_4953,
        c.zone as u64,
        c.filter as u64,
        u64::from(c.selected.unwrap_or(0)),
        s.map_or(0, |s| s.as_of as u64),
        rows.len() as u64,
        u64::from(holo::palette_hash(p)),
    ]);
    if !st.ascii
        && !st.reduced_color
        && kitty::render_panel_raw(a, signature, |f| gpu::draw(f, &p, c, &rows, st.tick))
    {
        holo::register_rect(a);
        canvas_text(buf, a, c, s, &rows, st.clock);
    } else {
        compact(buf, r, c, &rows, s, st.clock);
    }
    write(buf, row(r, r.height - 1), HELP, fg(MUTED));
}

pub(crate) fn pick(r: Rect, x: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = area(r)?;
    if st.ascii
        || st.reduced_color
        || !kitty::runtime_caps().enabled()
        || !a.contains((x, y).into())
    {
        return None;
    }
    let c = state(st);
    let s = ctrl::source(st.snapshots, st.demo, c, st.tick);
    let rows = ctrl::visible(s, c, st.clock);
    let norm = (f32::from(x - a.x) + 0.5) / f32::from(a.width);
    let band = (f32::from(y - a.y) + 0.5) / f32::from(a.height);
    pick_canvas(a, c, &rows, norm, band)
}
fn pick_canvas(a: Rect, c: CargoCtrl, rows: &[&Vessel], x: f32, y: f32) -> Option<Pick> {
    let [l, t, r, b] = RULER;
    if c.archive() && (l..=r).contains(&x) && (t..=b).contains(&y) {
        return Some(Pick::Minute(((x - l) / (r - l) * 20.).round() as usize));
    }
    if (0.72..=0.97).contains(&x) {
        return roster(rows, c)
            .iter()
            .enumerate()
            .find(|(i, _)| {
                (roster_y(*i) * f32::from(a.height)).floor() == (y * f32::from(a.height)).floor()
            })
            .map(|(_, v)| Pick::Ship(v.mmsi));
    }
    let [l, t, r, b] = MAP;
    if !(l..=r).contains(&x) || !(t..=b).contains(&y) {
        return None;
    }
    nearest(a, c, rows, x, y)
}
fn nearest(a: Rect, c: CargoCtrl, rows: &[&Vessel], x: f32, y: f32) -> Option<Pick> {
    rows.iter()
        .filter_map(|v| {
            let (px, py) = gpu::project(v.latest, SECTORS[c.zone]);
            let dx = (px - x) * f32::from(a.width);
            let dy = (py - y) * f32::from(a.height) * 2.;
            let distance = dx * dx + dy * dy;
            (distance <= 9.).then_some((distance, v.mmsi))
        })
        .min_by(|u, v| u.0.total_cmp(&v.0))
        .map(|(_, mmsi)| Pick::Ship(mmsi))
}
