//! HOLOCORE v3 USGS Ground Magnetometer Array
//! synchronized 3-observatory volumetric fluxgate pickup coils & strip charts,
//! interactive 3D geomagnetic perturbation vector hodogram (`dX, dY, dZ`), and
//! one-minute magnetic field rate of change (`|dB/dt|` nT/min).
use crate::holo::grid::format_utc;
use crate::holo::grid::label as put_lbl;
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{self, Box3D, StageBox25},
    },
    model::Snapshot,
    palette::Palette,
    places::Place,
    providers::{
        MagnetometerArray, MagnetometerStation,
        magnetometer::{GROUPS, group_index},
    },
    scenes::SceneState,
    theme::{self, AMBER, BAR, CORAL, MINT, MUTED, TEAL, bold, fg, right, row, write},
    tracking::{MagnetometerCtrl, MagnetometerView},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Color};
use std::{
    f32::consts::{FRAC_PI_2, TAU},
    hash::{DefaultHasher, Hash, Hasher},
};

const RAIL_W: u16 = 34;
const URL: &str = "https://www.usgs.gov/programs/geomagnetism/science/observatories";
pub(crate) const PLACES: &[Place] = &[
    Place::new(
        "western",
        "College / Boulder / Tucson",
        "Alaska to Arizona, US",
        "CMO BOU TUC / USGS 1-min XYZ / May 10-11, 2024 demo",
        URL,
    )
    .coords(64.874, -147.86)
    .aliases("Colorado Fairbanks"),
    Place::new(
        "alaska",
        "Barrow / Deadhorse / Shumagin",
        "Alaska, US",
        "BRW DED SHU / USGS 1-min XYZ / May 10-11, 2024 demo",
        URL,
    )
    .coords(71.322, -156.622)
    .aliases("Utqiagvik Arctic Sand Point"),
    Place::new(
        "pacific-coast",
        "Sitka / Newport / Fresno",
        "Alaska to California, US",
        "SIT NEW FRN / USGS 1-min XYZ / May 10-11, 2024 demo",
        URL,
    )
    .coords(57.058, -135.325)
    .aliases("Washington"),
    Place::new(
        "eastern",
        "Fredericksburg / Stennis / San Juan",
        "Virginia to Puerto Rico, US",
        "FRD BSL SJG / USGS 1-min XYZ / May 10-11, 2024 demo",
        URL,
    )
    .coords(38.205, -77.37299999999999)
    .aliases("Mississippi Bay St Louis Caribbean"),
    Place::new(
        "pacific-islands",
        "Shumagin / Honolulu / Guam",
        "Pacific islands, US",
        "SHU HON GUA / USGS 1-min XYZ / May 10-11, 2024 demo lacks HON",
        URL,
    )
    .coords(55.348, -160.462)
    .aliases("Alaska Hawaii"),
];
const _: () = assert!(PLACES.len() == GROUPS.len());

fn codes(arr: &MagnetometerArray) -> [&str; 3] {
    group_index(arr).map_or(["---"; 3], |i| GROUPS[i])
}

fn short_name(code: &str, station: Option<&MagnetometerStation>) -> String {
    match code {
        "CMO" => "COLLEGE AK".into(),
        "BOU" => "BOULDER CO".into(),
        "TUC" => "TUCSON AZ".into(),
        "BSL" => "STENNIS MS".into(),
        "HON" => "HONOLULU HI".into(),
        _ => station.map_or_else(String::new, |s| s.name.to_ascii_uppercase()),
    }
}

// A retry can fill gaps without moving the time window. Key plots by both
// station identity and actual data, including missing components.
fn series_key(arr: &MagnetometerArray) -> u64 {
    let mut hash = DefaultHasher::new();
    for (i, slot) in arr.iter().enumerate() {
        let Some(s) = slot else { continue };
        (i, &s.code, s.samples.len()).hash(&mut hash);
        for sample in &s.samples {
            sample.utc.hash(&mut hash);
            sample.nt.map(|v| v.map(f64::to_bits)).hash(&mut hash);
        }
    }
    hash.finish()
}

const AXES: [&str; 4] = ["X NORTH", "Y EAST", "Z DOWN", "|dB| VEC"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MagClick {
    View(MagnetometerView),
    Station(usize),
    CycleAxis,
    ToggleTour,
}

pub(crate) fn common_times(arr: Option<&MagnetometerArray>) -> Vec<u64> {
    let Some(arr) = arr else {
        return Vec::new();
    };
    let mut times = Vec::new();
    for st in arr.iter().flatten() {
        for s in &st.samples {
            times.push(s.utc);
        }
    }
    times.sort_unstable();
    times.dedup();
    times
}

fn mag_ctrl(st: &SceneState) -> MagnetometerCtrl {
    st.tracking.map(|t| t.magnetometer).unwrap_or_default()
}

fn pill_style(active: bool) -> ratatui::style::Style {
    if active {
        theme::selected()
    } else {
        fg(MUTED).bg(BAR)
    }
}

fn station_rgb(pal: &Palette, idx: usize) -> [u8; 3] {
    match idx {
        0 => color_rgb(pal.primary),
        1 => color_rgb(pal.secondary),
        _ => color_rgb(pal.warn),
    }
}

fn station_ink(idx: usize) -> Color {
    match idx {
        0 => MINT,
        1 => TEAL,
        _ => AMBER,
    }
}

fn sample_at(st: &MagnetometerStation, utc: u64) -> Option<usize> {
    st.samples.binary_search_by_key(&utc, |s| s.utc).ok()
}

fn reading_at(st: &MagnetometerStation, i: usize, ctrl: MagnetometerCtrl) -> Option<f64> {
    let ax = usize::from(ctrl.axis);
    if ctrl.rate_mode {
        if ax < 3 {
            st.change(i, ax)
        } else {
            st.rate_mag(i)
        }
    } else if ax < 3 {
        st.delta(i, ax)
    } else {
        st.delta_mag(i)
    }
}

pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let snap = st.snapshots.get("magnetometer");
    let ctrl = mag_ctrl(st);
    let place = crate::places::index(st);
    let arr = snap
        .and_then(|s| s.magnetometer.as_deref())
        .filter(|a| group_index(a) == Some(place));
    draw_header(buf, r, st, snap, arr, ctrl);
    let Some(arr) = arr else {
        let msg = if snap.is_some_and(|s| s.error.is_some()) {
            " USGS GEOMAGNETIC ARRAY UNAVAILABLE"
        } else {
            " AWAITING USGS GEOMAGNETISM ARRAY"
        };
        if let Some(group) = GROUPS.get(place) {
            write(
                buf,
                row(r, 1),
                &format!(" {}", group.join(" / ")),
                fg(MUTED),
            );
        }
        write(buf, row(r, 2), msg, bold(AMBER));
        return;
    };
    let times = common_times(Some(arr));
    if times.is_empty() {
        write(
            buf,
            row(r, 2),
            " NO MAGNETOMETER SAMPLES IN WINDOW",
            fg(MUTED),
        );
        return;
    }
    let cursor_utc = ctrl.resolved_utc(&times, st.tick);
    draw_subbar(buf, r, arr, cursor_utc, ctrl);
    if !holo::grid::fits(r, st) {
        return;
    }
    draw_body(buf, r, st, arr, &times, cursor_utc, ctrl);
}

fn draw_header(
    buf: &mut Buffer,
    r: Rect,
    st: &SceneState,
    snap: Option<&Snapshot>,
    arr: Option<&MagnetometerArray>,
    ctrl: MagnetometerCtrl,
) {
    let head = row(r, 0);
    theme::fill(buf, head, BAR);
    let ids = GROUPS
        .get(crate::places::index(st))
        .copied()
        .unwrap_or(["---"; 3]);
    let title = if head.width < 44 {
        format!(" {}", ids.join(" "))
    } else {
        format!(" USGS XYZ / {}", ids.join(" "))
    };
    theme::fields(buf, head, &title, bold(TEAL));
    if r.width >= 72 {
        let x0 = head.x + 26;
        write(
            buf,
            Rect::new(x0, head.y, 12, 1),
            " ARRAY DECK ",
            pill_style(ctrl.view == MagnetometerView::ArrayDeck),
        );
        write(
            buf,
            Rect::new(x0 + 13, head.y, 13, 1),
            " 3D HODOGRAM ",
            pill_style(ctrl.view == MagnetometerView::Hodogram3D),
        );
        write(
            buf,
            Rect::new(x0 + 27, head.y, 11, 1),
            " dB/dt XYZ ",
            pill_style(ctrl.view == MagnetometerView::GicRate),
        );
    }
    draw_status_badge(buf, r, st.demo, snap, arr);
}

fn draw_status_badge(
    buf: &mut Buffer,
    r: Rect,
    demo: bool,
    snap: Option<&Snapshot>,
    arr: Option<&MagnetometerArray>,
) {
    let count = arr.map_or(0, |a| a.iter().flatten().count());
    let partial = (1..3).contains(&count);
    let (badge, col) = match (count, demo, partial) {
        (0, _, _) => (" [OFFLINE] ", AMBER),
        (_, true, true) => (" [DEMO] PARTIAL ", AMBER),
        (_, true, false) => (" [DEMO] MAY 2024 G5 ", AMBER),
        _ if snap.is_some_and(|s| s.error.is_some()) => (" [CACHED] USGS ", AMBER),
        (_, _, true) => (" [LIVE] PARTIAL ", AMBER),
        _ => (" [LIVE] USGS 1-MIN ", MINT),
    };
    if r.width >= 88 || (34..72).contains(&r.width) {
        right(buf, row(r, 0), badge, bold(col));
    } else if partial && r.width >= 16 {
        right(buf, row(r, 0), &format!("{count}/3"), bold(AMBER));
    }
}

fn draw_subbar(
    buf: &mut Buffer,
    r: Rect,
    arr: &MagnetometerArray,
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
) {
    if r.height < 3 {
        return;
    }
    let ax = AXES[usize::from(ctrl.axis).min(3)];
    let unit = if ctrl.rate_mode { "nT/min" } else { "nT" };
    let ids = codes(arr);
    let mut vals = String::new();
    for i in 0..3 {
        let v = arr[i]
            .as_ref()
            .and_then(|s| reading_at(s, sample_at(s, cursor_utc)?, ctrl))
            .map_or_else(|| "--".into(), |x| format!("{x:+.0}"));
        vals.push_str(&format!(" {} {v}", ids[i]));
    }
    let left = format!(
        " {} | {ax} ({unit}) |{vals}",
        format_utc(cursor_utc, "%Y-%m-%d %H:%MZ")
    );
    let reading = if r.width >= 86 {
        let mode = if ctrl.tour_disabled || ctrl.pinned_utc.is_some() {
            "LOCK"
        } else {
            "TOUR"
        };
        let info = format!(" FOCUS {} / {mode} ", ids[ctrl.station_focus % 3]);
        theme::trailing(buf, row(r, 1), &info, fg(TEAL))
    } else {
        row(r, 1)
    };
    theme::fields(buf, reading, &left, bold(MINT));
}

fn draw_body(
    buf: &mut Buffer,
    r: Rect,
    st: &SceneState,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
) {
    let wide = r.width >= 98 && r.height >= 16;
    let body_h = holo::grid::chart_height(r, st);
    let canvas = Rect::new(
        r.x,
        r.y + 2,
        if wide { r.width - RAIL_W } else { r.width },
        body_h,
    );
    render_canvas(buf, canvas, st, arr, times, cursor_utc, ctrl);
    if wide {
        let rail = Rect::new(canvas.right(), canvas.y, RAIL_W, canvas.height);
        draw_station_rail(buf, rail, st.ascii, arr, times, cursor_utc, ctrl);
    }
    let foot = row(r, body_h + 2);
    let hint = if r.width >= 88 {
        " A/D View / W/S Minute / F Axis-Mode / T Tour-Lock / Drag 3D Orbit / +/- Zoom | USGS XYZ"
    } else {
        " A/D View / W/S Min / F Axis / T Lock"
    };
    write(buf, foot, hint, fg(MUTED));
}

fn draw_station_rail(
    buf: &mut Buffer,
    r: Rect,
    ascii: bool,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
) {
    let ax = AXES[usize::from(ctrl.axis).min(3)];
    let mode_lbl = if ctrl.rate_mode {
        "dB/dt nT/min"
    } else {
        "DELTA nT"
    };
    write(
        buf,
        row(r, 0),
        &format!(" CHANNEL: {ax} ({mode_lbl})"),
        bold(TEAL),
    );
    for i in 0..arr.len() {
        let y = 2 + i as u16 * 5;
        if y + 4 >= r.height {
            break;
        }
        draw_station_block(buf, r, y, i, arr, cursor_utc, ctrl);
    }
    if r.height >= 28 {
        draw_storm_diagnostics(buf, r, 18, ascii, arr, times, cursor_utc);
    }
    let foot_y = r.height.saturating_sub(1);
    if foot_y > 16 {
        let lock = if ctrl.tour_disabled || ctrl.pinned_utc.is_some() {
            " MODE   LOCKED (T) | F AXIS"
        } else {
            " MODE   SWEEP (T LOCK) | F AXIS"
        };
        write(buf, row(r, foot_y), lock, fg(TEAL));
    }
}

fn array_storm_peaks(arr: &MagnetometerArray) -> (Option<f64>, Option<(f64, usize)>) {
    let mut peak_db: Option<f64> = None;
    let mut peak_rate = None;
    for (idx, st) in arr.iter().enumerate() {
        let Some(st) = st else {
            continue;
        };
        for i in 0..st.samples.len() {
            if let Some(d) = st.delta_mag(i) {
                peak_db = Some(peak_db.map_or(d, |peak| peak.max(d)));
            }
            if let Some(r) = st.rate_mag(i)
                && peak_rate.is_none_or(|(peak, _)| r > peak)
            {
                peak_rate = Some((r, idx));
            }
        }
    }
    (peak_db, peak_rate)
}

fn draw_storm_diagnostics(
    buf: &mut Buffer,
    r: Rect,
    y0: u16,
    ascii: bool,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
) {
    let (peak_db, peak_rate) = array_storm_peaks(arr);
    let count = arr.iter().flatten().count();
    write(buf, row(r, y0), " FIELD CHANGE / WINDOW PEAKS", bold(TEAL));
    write(
        buf,
        row(r, y0 + 1),
        &format!(" REPORTING STATIONS   {count}/3"),
        fg(TEAL),
    );
    let peak = peak_db.map_or_else(|| "--".into(), |v| format!("{v:.0} nT"));
    write(
        buf,
        row(r, y0 + 2),
        &format!(" PEAK |dB|   {peak}"),
        fg(MINT),
    );
    let rate = peak_rate.map_or_else(
        || "--".into(),
        |(value, idx)| format!("{value:.1} nT/min {}", codes(arr)[idx]),
    );
    write(
        buf,
        row(r, y0 + 3),
        &format!(" PEAK dB/dt  {rate}"),
        fg(AMBER),
    );
    draw_lat_gradient_bars(
        buf,
        r,
        y0 + 5,
        ascii,
        arr,
        cursor_utc,
        peak_db.unwrap_or_default().max(50.0),
    );
    if y0 + 10 < r.height.saturating_sub(1)
        && let (Some(&t0), Some(&t1)) = (times.first(), times.last())
    {
        let hrs = t1.saturating_sub(t0) as f64 / 3600.0;
        write(
            buf,
            row(r, y0 + 10),
            &format!(
                " SPAN  {}..{} ({hrs:.1}h)",
                format_utc(t0, "%H:%MZ"),
                format_utc(t1, "%H:%MZ")
            ),
            fg(MUTED),
        );
    }
}

fn draw_lat_gradient_bars(
    buf: &mut Buffer,
    r: Rect,
    y0: u16,
    ascii: bool,
    arr: &MagnetometerArray,
    cursor_utc: u64,
    scale: f64,
) {
    if y0 + 4 >= r.height {
        return;
    }
    write(
        buf,
        row(r, y0),
        " FIELD CHANGE (|dB| AT CURSOR)",
        bold(TEAL),
    );
    let (on, off) = if ascii { ('#', '-') } else { ('█', '░') };
    for (i, slot) in arr.iter().enumerate() {
        let code = codes(arr)[i];
        let Some(mag) = slot
            .as_ref()
            .and_then(|s| s.delta_mag(sample_at(s, cursor_utc)?))
        else {
            write(
                buf,
                row(r, y0 + 1 + i as u16),
                &format!(" {code} --"),
                fg(MUTED),
            );
            continue;
        };
        let fill = ((mag / scale).clamp(0.0, 1.0) * 14.0).round() as usize;
        let bar: String = std::iter::repeat_n(on, fill)
            .chain(std::iter::repeat_n(off, 14 - fill))
            .collect();
        let line = format!(" {code} {bar} {mag:5.0}nT");
        write(buf, row(r, y0 + 1 + i as u16), &line, fg(station_ink(i)));
    }
}

fn draw_station_block(
    buf: &mut Buffer,
    r: Rect,
    y: u16,
    idx: usize,
    arr: &MagnetometerArray,
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
) {
    let st = arr[idx].as_ref();
    let code = codes(arr)[idx];
    let focus = (ctrl.station_focus % 3) == idx;
    let mark = if focus { ">" } else { " " };
    let lat = st.map_or_else(String::new, |s| format!(" (LAT {:.1}N)", s.lat));
    let head = format!(" {mark}{code} {}{lat}", short_name(code, st));
    let hsty = if focus {
        theme::selected()
    } else {
        bold(station_ink(idx))
    };
    write(buf, row(r, y), &head, hsty);
    let Some(st) = st else {
        write(buf, row(r, y + 1), "   NO REPORT IN WINDOW", fg(AMBER));
        return;
    };
    let pos = sample_at(st, cursor_utc);
    let dx = pos.and_then(|p| st.delta(p, 0));
    let dy = pos.and_then(|p| st.delta(p, 1));
    let dz = pos.and_then(|p| st.delta(p, 2));
    let rate = pos.and_then(|p| st.rate_mag(p));
    let fmt_v = |o: Option<f64>| o.map_or_else(|| "   --".into(), |v| format!("{v:+6.0}"));
    write(
        buf,
        row(r, y + 1),
        &format!("   dX{} dY{} dZ{}", fmt_v(dx), fmt_v(dy), fmt_v(dz)),
        fg(MINT),
    );
    let rate_str = rate.map_or_else(|| "--".into(), |v| format!("{v:5.1} nT/min"));
    let rate_col = match rate {
        Some(v) if v >= 50.0 => CORAL,
        Some(v) if v >= 15.0 => AMBER,
        _ => TEAL,
    };
    write(
        buf,
        row(r, y + 2),
        &format!("   |dB/dt| {rate_str}"),
        bold(rate_col),
    );
    let raw_x = pos
        .and_then(|p| st.samples[p].nt[0])
        .map_or_else(|| "--".into(), |v| format!("{v:.0} nT"));
    write(
        buf,
        row(r, y + 3),
        &format!("   RAW X   {raw_x}"),
        fg(MUTED),
    );
}

fn pick_header_pill(col: u16, row_y: u16, r: Rect) -> Option<MagClick> {
    if row_y != r.y || r.width < 72 {
        return None;
    }
    let x0 = r.x + 26;
    if (x0..x0 + 12).contains(&col) {
        Some(MagClick::View(MagnetometerView::ArrayDeck))
    } else if (x0 + 13..x0 + 26).contains(&col) {
        Some(MagClick::View(MagnetometerView::Hodogram3D))
    } else if (x0 + 27..x0 + 38).contains(&col) {
        Some(MagClick::View(MagnetometerView::GicRate))
    } else {
        None
    }
}

pub(crate) fn pick_click(col: u16, row_y: u16, r: Rect) -> Option<MagClick> {
    if let Some(hit) = pick_header_pill(col, row_y, r) {
        return Some(hit);
    }
    if r.width < 98 || r.height < 16 {
        return None;
    }
    let rail_x = r.right().saturating_sub(RAIL_W);
    if col < rail_x || row_y < r.y + 2 || row_y + 1 >= r.bottom() {
        return None;
    }
    let rel = row_y - (r.y + 2);
    if rel == 0 {
        return Some(MagClick::CycleAxis);
    }
    if rel + 1 == r.height.saturating_sub(3) {
        return Some(MagClick::ToggleTour);
    }
    if (2..17).contains(&rel) {
        return Some(MagClick::Station(((rel - 2) / 5).min(2) as usize));
    }
    None
}

fn render_canvas(
    buf: &mut Buffer,
    area: Rect,
    st: &SceneState,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
) {
    let pal = theme::pal();
    let pulse_tick = stage25d::anim_step(st.tick, 60);
    let sig = holo::sig_hash(&[
        0x4D41_474E_5633,
        series_key(arr),
        times.len() as u64,
        cursor_utc,
        ctrl.view as u64,
        u64::from(ctrl.axis),
        u64::from(ctrl.rate_mode),
        ctrl.station_focus as u64,
        ctrl.zoom_step as u64,
        pulse_tick,
        u64::from(st.camera.yaw_off.to_bits()),
        u64::from(st.camera.pitch_off.to_bits()),
        u64::from(st.camera.zoom.to_bits()),
        u64::from(holo::palette_hash(pal)),
    ]);
    if holo::grid::graphical(st) {
        holo::grid::present(buf, area, sig, |fb| {
            draw_gpu_canvas(fb, &pal, st, arr, times, cursor_utc, ctrl, pulse_tick);
        });
        overlay_labels(buf, area, st, arr, times, cursor_utc, ctrl);
        return;
    }
    render_text_fallback(buf, area, st, arr, cursor_utc, ctrl);
}

#[allow(clippy::too_many_arguments)]
fn draw_gpu_canvas(
    fb: &mut PixelFb,
    pal: &Palette,
    st: &SceneState,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
    pulse_tick: u64,
) {
    let pulse = 0.5 + 0.5 * ((pulse_tick as f32 / 60.0) * TAU).sin();
    match ctrl.view {
        MagnetometerView::ArrayDeck => {
            draw_array_deck(fb, pal, arr, times, cursor_utc, ctrl, pulse)
        }
        MagnetometerView::Hodogram3D => {
            draw_hodogram_3d(fb, pal, st, arr, cursor_utc, ctrl, pulse);
        }
        MagnetometerView::GicRate => draw_gic_rate(fb, pal, arr, times, cursor_utc, pulse),
    }
    stage25d::draw_chamber_frame(fb, color_rgb(pal.edge), color_rgb(pal.primary));
}

fn max_abs_scale(arr: &MagnetometerArray, ctrl: MagnetometerCtrl) -> f64 {
    let mut peak = 25.0_f64;
    for st in arr.iter().flatten() {
        for i in 0..st.samples.len() {
            if let Some(v) = reading_at(st, i, ctrl) {
                peak = peak.max(v.abs());
            }
        }
    }
    peak * 1.12
}

fn draw_array_deck(
    fb: &mut PixelFb,
    pal: &Palette,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
    pulse: f32,
) {
    let scale = max_abs_scale(arr, ctrl);
    let w = fb.w as f32;
    let h = fb.h as f32;
    let coil_cx = w * 0.13;
    let lane_x0 = w * 0.25;
    let lane_x1 = w * 0.965;
    let t0 = *times.first().unwrap_or(&0);
    let t1 = *times.last().unwrap_or(&1).max(&(t0 + 60));
    let key = BackdropKey {
        tag: 426,
        w: fb.w.min(u16::MAX as usize) as u16,
        h: fb.h.min(u16::MAX as usize) as u16,
        pal_hash: holo::palette_hash(*pal),
        params: holo::sig_hash(&[
            1,
            series_key(arr),
            times.len() as u64,
            t0,
            t1,
            u64::from(ctrl.axis),
            u64::from(ctrl.rate_mode),
            ctrl.station_focus as u64,
        ]),
    };
    cache::get_or_render(fb, key, false, |fb| {
        fb.fill_bg(color_rgb(pal.panel));
        draw_array_static(
            fb,
            pal,
            arr,
            (coil_cx, lane_x0, lane_x1),
            (t0, t1),
            scale,
            ctrl,
        );
    });
    let cursor_u = ((cursor_utc.saturating_sub(t0)) as f32 / (t1 - t0) as f32).clamp(0.0, 1.0);
    let cursor_x = lane_x0 + cursor_u * (lane_x1 - lane_x0);
    let hi = color_rgb(pal.kernel);
    for (i, slot) in arr.iter().enumerate() {
        let cy = h * (0.18 + i as f32 * 0.305);
        let half_h = h * 0.12;
        let col = station_rgb(pal, i);
        let cur_val = slot
            .as_ref()
            .and_then(|s| reading_at(s, sample_at(s, cursor_utc)?, ctrl));
        draw_coil_needle(
            fb,
            pal,
            (coil_cx, cy),
            (w * 0.088).min(half_h * 0.92),
            cur_val,
            scale,
            col,
            pulse,
        );
        if let Some(v) = cur_val {
            let py = cy - ((v / scale).clamp(-1.0, 1.0) as f32) * half_h * 0.88;
            fb.ring_aa(cursor_x, py, 5.5 + 2.5 * pulse, hi, 0.85, 2.2, 0.90, true);
            fb.dot_glow(cursor_x, py, hi, 2.2, 5.5, 0.95, true);
        }
    }
    fb.line_aa(
        (cursor_x, h * 0.045),
        (cursor_x, h * 0.92),
        color_rgb(pal.reticle),
        0.75,
        2.4,
        0.82,
        true,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_array_static(
    fb: &mut PixelFb,
    pal: &Palette,
    arr: &MagnetometerArray,
    xs: (f32, f32, f32),
    tspan: (u64, u64),
    scale: f64,
    ctrl: MagnetometerCtrl,
) {
    let (coil_cx, lane_x0, lane_x1) = xs;
    let w = fb.w as f32;
    let h = fb.h as f32;
    for (i, slot) in arr.iter().enumerate() {
        let cy = h * (0.18 + i as f32 * 0.305);
        let half_h = h * 0.12;
        let col = station_rgb(pal, i);
        let focus = (ctrl.station_focus % 3) == i;
        draw_coil_housing(
            fb,
            pal,
            (coil_cx, cy),
            (w * 0.088).min(half_h * 0.92),
            col,
            focus,
        );
        draw_strip_lane(
            fb,
            pal,
            slot.as_ref(),
            (lane_x0, lane_x1, cy, half_h),
            tspan,
            scale,
            ctrl,
            col,
        );
    }
}

fn draw_coil_housing(
    fb: &mut PixelFb,
    pal: &Palette,
    center: (f32, f32),
    rad: f32,
    col: [u8; 3],
    focus: bool,
) {
    let (cx, cy) = center;
    let edge = color_rgb(pal.edge);
    stage25d::draw_arc_band(fb, center, rad * 0.72, rad * 0.96, 0.0, TAU, edge, 0.34);
    fb.ring_aa(
        cx,
        cy,
        rad,
        if focus { col } else { edge },
        0.85,
        2.4,
        if focus { 0.88 } else { 0.55 },
        true,
    );
    fb.ring_aa(
        cx,
        cy,
        rad * 0.52,
        color_rgb(pal.grid),
        0.55,
        0.0,
        0.45,
        false,
    );
    for k in 0..16 {
        let a = TAU * k as f32 / 16.0;
        let inner = if k % 4 == 0 { 0.82 } else { 0.90 };
        let p0 = (cx + rad * inner * a.cos(), cy + rad * inner * a.sin());
        let p1 = (cx + rad * 1.02 * a.cos(), cy + rad * 1.02 * a.sin());
        fb.line_aa(p0, p1, edge, 0.55, 0.0, 0.58, false);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_coil_needle(
    fb: &mut PixelFb,
    pal: &Palette,
    center: (f32, f32),
    rad: f32,
    val: Option<f64>,
    scale: f64,
    col: [u8; 3],
    pulse: f32,
) {
    let (cx, cy) = center;
    let hi = color_rgb(pal.kernel);
    let Some(v) = val else {
        return;
    };
    let frac = (v / scale).clamp(-1.0, 1.0) as f32;
    let span = frac.abs() * std::f32::consts::PI * 0.82;
    let a0 = if frac >= 0.0 {
        -FRAC_PI_2
    } else {
        -FRAC_PI_2 - span
    };
    let arc_col = if frac.abs() > 0.65 {
        color_rgb(pal.alert)
    } else {
        col
    };
    stage25d::draw_arc_band(
        fb,
        center,
        rad * 0.62,
        rad * 0.94,
        a0,
        a0 + span.max(0.05),
        arc_col,
        0.86,
    );
    let needle_a = -FRAC_PI_2 + frac * std::f32::consts::PI * 0.82;
    let tip = (
        cx + rad * 0.84 * needle_a.cos(),
        cy + rad * 0.84 * needle_a.sin(),
    );
    fb.line_aa(center, tip, hi, 1.0, 2.6, 0.94, true);
    fb.dot_glow(cx, cy, col, 2.4, 6.0 + 2.0 * pulse, 0.90, true);
}

#[allow(clippy::too_many_arguments)]
fn draw_strip_lane(
    fb: &mut PixelFb,
    pal: &Palette,
    st: Option<&MagnetometerStation>,
    geom: (f32, f32, f32, f32),
    tspan: (u64, u64),
    scale: f64,
    ctrl: MagnetometerCtrl,
    col: [u8; 3],
) {
    let (x0, x1, cy, half_h) = geom;
    let top = cy - half_h;
    let bot = cy + half_h;
    let edge = color_rgb(pal.edge);
    let grid = color_rgb(pal.grid);
    stage25d::fill_scan_quad(
        fb,
        [(x0, top), (x1, top), (x1, bot), (x0, bot)],
        color_rgb(pal.night_bg),
        150,
    );
    for (a, b) in [
        ((x0, top), (x1, top)),
        ((x1, top), (x1, bot)),
        ((x1, bot), (x0, bot)),
        ((x0, bot), (x0, top)),
    ] {
        fb.line_aa(a, b, edge, 0.65, 0.0, 0.65, false);
    }
    fb.line_aa((x0, cy), (x1, cy), grid, 0.6, 0.0, 0.55, false);
    for k in 1..4 {
        let gx = x0 + (k as f32 / 4.0) * (x1 - x0);
        fb.line_aa((gx, top), (gx, bot), grid, 0.45, 0.0, 0.30, false);
    }
    let Some(st) = st else {
        return;
    };
    let span = (tspan.1 - tspan.0).max(60) as f32;
    let mut prev: Option<(u64, f32, f32)> = None;
    for i in 0..st.samples.len() {
        let utc = st.samples[i].utc;
        let Some(v) = reading_at(st, i, ctrl) else {
            prev = None;
            continue;
        };
        let x = x0 + ((utc.saturating_sub(tspan.0)) as f32 / span).clamp(0.0, 1.0) * (x1 - x0);
        let y = cy - ((v / scale).clamp(-1.0, 1.0) as f32) * half_h * 0.88;
        if let Some((pu, px, py)) = prev
            && utc.saturating_sub(pu) == 60
        {
            stage25d::fill_scan_quad(fb, [(px, py), (x, y), (x, cy), (px, cy)], col, 38);
            fb.line_aa((px, py), (x, y), col, 0.85, 1.8, 0.90, true);
        }
        prev = Some((utc, x, y));
    }
}

fn hodogram_stage(st_state: &SceneState, ctrl: MagnetometerCtrl, w: f32, h: f32) -> StageBox25 {
    let yaw = -0.52 + st_state.camera.yaw_off;
    let pitch = (0.44 + st_state.camera.pitch_off * 0.6).clamp(-0.6, 1.25);
    let bounds = Box3D::new(-0.92, 0.92, -0.82, 0.82, -0.92, 0.92);
    let zoom = (ctrl.zoom_factor() * st_state.camera.zoom).clamp(0.75, 2.0);
    let margin = (14.0 / zoom).clamp(6.0, 26.0);
    StageBox25::fit(yaw, pitch, 5.0, bounds, [margin; 4], w, h)
}

fn draw_hodogram_3d(
    fb: &mut PixelFb,
    pal: &Palette,
    st_state: &SceneState,
    arr: &MagnetometerArray,
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
    pulse: f32,
) {
    let peak = hodogram_peak(arr);
    let stage = hodogram_stage(st_state, ctrl, fb.w as f32, fb.h as f32);
    let key = BackdropKey {
        tag: 426,
        w: fb.w.min(u16::MAX as usize) as u16,
        h: fb.h.min(u16::MAX as usize) as u16,
        pal_hash: holo::palette_hash(*pal),
        params: holo::sig_hash(&[
            2,
            series_key(arr),
            ctrl.station_focus as u64,
            ctrl.zoom_step as u64,
            u64::from(st_state.camera.yaw_off.to_bits()),
            u64::from(st_state.camera.pitch_off.to_bits()),
            u64::from(st_state.camera.zoom.to_bits()),
        ]),
    };
    cache::get_or_render(fb, key, true, |fb| {
        fb.fill_bg(color_rgb(pal.panel));
        draw_hodogram_static(fb, pal, &stage, arr, peak, ctrl.station_focus % 3);
    });
    let origin = stage.pt((0.0, 0.0, 0.0)).0;
    for (idx, st) in arr.iter().enumerate() {
        let Some(st) = st else {
            continue;
        };
        draw_hodogram_cursor(
            fb,
            pal,
            &stage,
            origin,
            st,
            idx,
            peak,
            cursor_utc,
            (ctrl.station_focus % 3) == idx,
            pulse,
        );
    }
}

fn draw_hodogram_static(
    fb: &mut PixelFb,
    pal: &Palette,
    stage: &StageBox25,
    arr: &MagnetometerArray,
    peak: f64,
    focus: usize,
) {
    let grid = color_rgb(pal.grid);
    let sec = color_rgb(pal.secondary);
    stage25d::draw_floor_grid(
        fb,
        stage,
        (-0.95, 0.95),
        (-0.95, 0.95),
        -0.80,
        6,
        6,
        grid,
        0.68,
    );
    stage25d::draw_plane_ring(fb, stage, (0.0, -0.80, 0.0), 0.85, 0.85, sec, 0.65, 0.56, 3);
    stage25d::draw_plane_ring(fb, stage, (0.0, 0.0, 0.0), 0.72, 0.72, sec, 0.60, 0.55, 2);
    // 3D XYZ reference axes radiating from origin
    let origin = stage.pt((0.0, 0.0, 0.0)).0;
    for (end, col) in [
        ((0.92, 0.0, 0.0), color_rgb(pal.primary)),
        ((0.0, 0.0, 0.92), sec),
        ((0.0, 0.78, 0.0), color_rgb(pal.warn)),
    ] {
        let p = stage.pt(end).0;
        fb.line_aa(origin, p, col, 0.65, 1.4, 0.55, true);
    }
    fb.dot_glow(
        origin.0,
        origin.1,
        color_rgb(pal.kernel),
        2.5,
        6.0,
        0.90,
        true,
    );
    for (idx, st) in arr.iter().enumerate() {
        let Some(st) = st else {
            continue;
        };
        draw_hodogram_ribbon(fb, pal, stage, st, idx, peak, idx == focus);
    }
}

fn hodogram_peak(arr: &MagnetometerArray) -> f64 {
    let mut peak = 50.0_f64;
    for st in arr.iter().flatten() {
        for i in 0..st.samples.len() {
            for ax in 0..3 {
                if let Some(v) = st.delta(i, ax) {
                    peak = peak.max(v.abs());
                }
            }
        }
    }
    peak
}

fn draw_hodogram_ribbon(
    fb: &mut PixelFb,
    pal: &Palette,
    stage: &StageBox25,
    st: &MagnetometerStation,
    idx: usize,
    peak: f64,
    focused: bool,
) {
    let col = station_rgb(pal, idx);
    let sec = color_rgb(pal.secondary);
    let inv = 1.0 / peak.max(1.0);
    let mut prev: Option<(f32, f32)> = None;
    let mut prev_s: Option<(f32, f32)> = None;
    let n = st.samples.len().max(1);
    for i in 0..st.samples.len() {
        let (Some(dx), Some(dy), Some(dz)) = (st.delta(i, 0), st.delta(i, 1), st.delta(i, 2))
        else {
            prev = None;
            prev_s = None;
            continue;
        };
        if i > 0 && st.samples[i].utc.saturating_sub(st.samples[i - 1].utc) != 60 {
            prev = None;
            prev_s = None;
        }
        let p3 = ((dx * inv) as f32, (-dz * inv) as f32, (dy * inv) as f32);
        let cur = stage.pt(p3).0;
        let cur_s = stage.pt((p3.0, -0.80, p3.2)).0;
        let age = (i as f32 / n as f32).powf(0.75);
        if focused && let Some(a) = prev_s {
            fb.line_aa(a, cur_s, sec, 0.50, 0.0, 0.24 + 0.16 * age, false);
        }
        if let Some(a) = prev {
            let alpha = (0.24 + 0.72 * age) * if focused { 1.0 } else { 0.62 };
            fb.line_aa(
                a,
                cur,
                col,
                if focused { 1.05 } else { 0.60 },
                2.0,
                alpha,
                true,
            );
        }
        prev = Some(cur);
        prev_s = Some(cur_s);
    }
}

fn station_tip_3d(st: &MagnetometerStation, peak: f64, cursor_utc: u64) -> Option<(f32, f32, f32)> {
    let inv = 1.0 / peak.max(1.0);
    let pos = sample_at(st, cursor_utc)?;
    let (dx, dy, dz) = (st.delta(pos, 0)?, st.delta(pos, 1)?, st.delta(pos, 2)?);
    Some(((dx * inv) as f32, (-dz * inv) as f32, (dy * inv) as f32))
}

#[allow(clippy::too_many_arguments)]
fn draw_hodogram_cursor(
    fb: &mut PixelFb,
    pal: &Palette,
    stage: &StageBox25,
    origin: (f32, f32),
    st: &MagnetometerStation,
    idx: usize,
    peak: f64,
    cursor_utc: u64,
    focused: bool,
    pulse: f32,
) {
    let Some(p3) = station_tip_3d(st, peak, cursor_utc) else {
        return;
    };
    let col = station_rgb(pal, idx);
    let hi = color_rgb(pal.kernel);
    stage25d::draw_drop_pillar(fb, stage, p3, -0.80, col, if focused { 0.85 } else { 0.45 });
    let (pt, _) = stage.pt(p3);
    if focused {
        fb.line_aa(origin, pt, hi, 1.05, 2.8, 0.94, true);
        fb.ring_aa(pt.0, pt.1, 7.0 + 3.0 * pulse, hi, 0.9, 2.6, 0.94, true);
    }
    fb.dot_glow(
        pt.0,
        pt.1,
        if focused { hi } else { col },
        2.8,
        7.5,
        0.95,
        true,
    );
}

fn gic_box_px(fw: f32, fh: f32) -> (f32, f32, f32, f32) {
    let x0 = (fw * 0.06).clamp(14.0, 38.0);
    let x1 = fw - (fw * 0.035).clamp(8.0, 22.0);
    let y0 = (fh * 0.06).clamp(10.0, 22.0);
    let y1 = fh - (fh * 0.09).clamp(18.0, 36.0);
    (x0, y0, (x1 - x0).max(20.0), (y1 - y0).max(20.0))
}

fn draw_gic_backdrop(
    fb: &mut PixelFb,
    pal: &Palette,
    arr: &MagnetometerArray,
    times: &[u64],
    gbox: (f32, f32, f32, f32),
    max_rate: f64,
) {
    let (x0, y0, pw, ph) = gbox;
    let x1 = x0 + pw;
    let y1 = y0 + ph;
    fb.fill_bg(color_rgb(pal.panel));
    let y_50 = y1 - ((50.0 / max_rate).clamp(0.0, 1.0) as f32) * ph;
    let y_15 = y1 - ((15.0 / max_rate).clamp(0.0, 1.0) as f32) * ph;
    stage25d::fill_bayer_band(
        fb,
        y0 as usize,
        y_50 as usize,
        color_rgb(pal.alert),
        0.24,
        38,
    );
    stage25d::fill_bayer_band(
        fb,
        y_50 as usize,
        y_15 as usize,
        color_rgb(pal.warn),
        0.16,
        26,
    );
    for (rate, col) in [
        (500.0, color_rgb(pal.grid)),
        (200.0, color_rgb(pal.alert)),
        (50.0, color_rgb(pal.alert)),
        (15.0, color_rgb(pal.warn)),
        (0.0, color_rgb(pal.edge)),
    ] {
        if rate <= max_rate {
            let y = y1 - ((rate / max_rate).clamp(0.0, 1.0) as f32) * ph;
            fb.line_aa((x0, y), (x1, y), col, 0.65, 0.0, 0.58, false);
        }
    }
    let grid = color_rgb(pal.grid);
    for k in 1..4 {
        let gx = x0 + (k as f32 / 4.0) * pw;
        fb.line_aa((gx, y0), (gx, y1), grid, 0.45, 0.0, 0.30, false);
    }
    let t0 = *times.first().unwrap_or(&0);
    let span = (*times.last().unwrap_or(&1).max(&(t0 + 60)) - t0) as f32;
    for (idx, st) in arr.iter().enumerate() {
        let Some(st) = st else {
            continue;
        };
        let col = station_rgb(pal, idx);
        for i in 1..st.samples.len() {
            let Some(rate) = st.rate_mag(i) else {
                continue;
            };
            let x =
                x0 + ((st.samples[i].utc.saturating_sub(t0)) as f32 / span).clamp(0.0, 1.0) * pw;
            let y = y1 - ((rate / max_rate).clamp(0.0, 1.0) as f32) * ph;
            fb.line_aa((x, y1), (x, y), col, 0.75, 1.4, 0.76, true);
        }
    }
}

fn draw_gic_rate(
    fb: &mut PixelFb,
    pal: &Palette,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
    pulse: f32,
) {
    let gbox = gic_box_px(fb.w as f32, fb.h as f32);
    let (x0, y0, pw, ph) = gbox;
    let y1 = y0 + ph;
    let max_rate = gic_peak(arr).max(60.0);
    let t0 = *times.first().unwrap_or(&0);
    let t1 = *times.last().unwrap_or(&1).max(&(t0 + 60));
    let key = BackdropKey {
        tag: 426,
        w: fb.w.min(u16::MAX as usize) as u16,
        h: fb.h.min(u16::MAX as usize) as u16,
        pal_hash: holo::palette_hash(*pal),
        params: holo::sig_hash(&[3, series_key(arr), times.len() as u64, t0, t1]),
    };
    cache::get_or_render(fb, key, false, |fb| {
        draw_gic_backdrop(fb, pal, arr, times, gbox, max_rate);
    });
    let span = (t1 - t0) as f32;
    let cx = x0 + ((cursor_utc.saturating_sub(t0)) as f32 / span).clamp(0.0, 1.0) * pw;
    let hi = color_rgb(pal.kernel);
    fb.line_aa((cx, y0), (cx, y1), hi, 0.85, 2.6, 0.85 + 0.1 * pulse, true);
    if let Some(r) = arr[0]
        .as_ref()
        .and_then(|s| s.rate_mag(sample_at(s, cursor_utc)?))
    {
        let py = y1 - ((r / max_rate).clamp(0.0, 1.0) as f32) * ph;
        fb.ring_aa(cx, py, 6.0 + 2.5 * pulse, hi, 0.9, 2.4, 0.94, true);
        fb.dot_glow(cx, py, hi, 2.4, 6.0, 0.96, true);
    }
}

fn gic_peak(arr: &MagnetometerArray) -> f64 {
    let mut peak = 30.0_f64;
    for st in arr.iter().flatten() {
        for i in 1..st.samples.len() {
            if let Some(r) = st.rate_mag(i) {
                peak = peak.max(r);
            }
        }
    }
    peak * 1.1
}

#[allow(clippy::too_many_arguments)]
fn overlay_labels(
    buf: &mut Buffer,
    area: Rect,
    st: &SceneState,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
) {
    if area.width < 36 || area.height < 12 {
        return;
    }
    match ctrl.view {
        MagnetometerView::ArrayDeck => {
            overlay_array_labels(buf, area, arr, times, cursor_utc, ctrl)
        }
        MagnetometerView::Hodogram3D => {
            overlay_hodogram_labels(buf, area, st, arr, cursor_utc, ctrl)
        }
        MagnetometerView::GicRate => overlay_gic_labels(buf, area, arr, times, cursor_utc),
    }
}

fn overlay_array_labels(
    buf: &mut Buffer,
    area: Rect,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
) {
    let scale = max_abs_scale(arr, ctrl);
    let unit = if ctrl.rate_mode { "nT/min" } else { "nT" };
    let lx = f32::from(area.width) * 0.255;
    let cx = f32::from(area.width) * 0.07;
    for (i, slot) in arr.iter().enumerate() {
        let code = codes(arr)[i];
        let name = short_name(code, slot.as_ref());
        let y_head = f32::from(area.height) * (0.055 + i as f32 * 0.305);
        holo::grid::band(
            buf,
            area,
            [lx, y_head, f32::from(area.width) * 0.98],
            &[
                &format!("{code} {name}  (+/-{scale:.0} {unit})"),
                &format!("{code} +/-{scale:.0} {unit}"),
                code,
            ],
            bold(station_ink(i)),
        );
        let cur_str = slot
            .as_ref()
            .and_then(|s| reading_at(s, sample_at(s, cursor_utc)?, ctrl))
            .map_or_else(|| "--".into(), |v| format!("{v:+.0} {unit}"));
        let y_coil = f32::from(area.height) * (0.295 + i as f32 * 0.305);
        put_lbl(buf, area, cx, y_coil, &cur_str, bold(station_ink(i)));
    }
    holo::grid::time_axis(
        buf,
        area,
        times,
        [0.25, 0.965, f32::from(area.height) * 0.94],
        5,
        "%H:%MZ",
    );
}

fn overlay_hodogram_labels(
    buf: &mut Buffer,
    area: Rect,
    st: &SceneState,
    arr: &MagnetometerArray,
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
) {
    let (cw, ch) = holo::grid::cell_size(area);
    let stage = hodogram_stage(
        st,
        ctrl,
        f32::from(area.width) * cw,
        f32::from(area.height) * ch,
    );
    holo::grid::band(
        buf,
        area,
        [2.0, 1.0, f32::from(area.width) - 1.],
        &[
            "3D PERTURBATION VECTOR (dX, dY, dZ nT) | DRAG TO ORBIT",
            "3D PERTURBATION (nT)",
        ],
        fg(TEAL),
    );
    for (p3, txt, col) in [
        ((0.96, 0.0, 0.0), "+dX N", MINT),
        ((0.0, 0.0, 0.96), "+dY E", TEAL),
        ((0.0, 0.84, 0.0), "-dZ UP", AMBER),
    ] {
        let pt = stage.pt(p3).0;
        put_lbl(buf, area, pt.0 / cw + 0.5, pt.1 / ch, txt, fg(col));
    }
    let peak = hodogram_peak(arr);
    for (idx, slot) in arr.iter().enumerate() {
        let Some(s) = slot.as_ref() else {
            continue;
        };
        if let Some(p3) = station_tip_3d(s, peak, cursor_utc) {
            let pt = stage.pt(p3).0;
            let dy = match idx {
                1 => 0.9,
                2 => -1.1,
                _ => -0.6,
            };
            put_lbl(
                buf,
                area,
                pt.0 / cw + 1.5,
                pt.1 / ch + dy,
                &s.code,
                bold(station_ink(idx)),
            );
        }
    }
}

fn overlay_gic_labels(
    buf: &mut Buffer,
    area: Rect,
    arr: &MagnetometerArray,
    times: &[u64],
    cursor_utc: u64,
) {
    let (cw, ch) = holo::grid::cell_size(area);
    let gbox = gic_box_px(f32::from(area.width) * cw, f32::from(area.height) * ch);
    let (x0, y0, pw, ph) = gbox;
    let y1 = y0 + ph;
    let max_rate = gic_peak(arr).max(60.0);
    holo::grid::band(
        buf,
        area,
        [2.0, 1.0, f32::from(area.width) - 1.],
        &[
            &format!(
                "FIELD RATE |dB/dt| (SCALE {max_rate:.0} nT/min | {})",
                codes(arr).join(" / ")
            ),
            &format!("|dB/dt| SCALE {max_rate:.0} nT/min"),
        ],
        bold(CORAL),
    );
    for (rate, txt, col) in [
        (500.0, "500 nT/min", MUTED),
        (200.0, "200 nT/min", CORAL),
        (50.0, "50 nT/min", CORAL),
        (15.0, "15 nT/min", AMBER),
    ] {
        if rate <= max_rate * 0.96 {
            let y = (y1 - ((rate / max_rate) as f32) * ph) / ch;
            put_lbl(buf, area, x0 / cw + 0.8, y - 0.8, txt, fg(col));
        }
    }
    if let (Some(&t0), Some(&t1)) = (times.first(), times.last()) {
        let span = t1.saturating_sub(t0).max(60) as f32;
        let cx = (x0 + ((cursor_utc.saturating_sub(t0)) as f32 / span).clamp(0.0, 1.0) * pw) / cw;
        if let Some(r) = arr[0]
            .as_ref()
            .and_then(|s| s.rate_mag(sample_at(s, cursor_utc)?))
        {
            let py = (y1 - ((r / max_rate).clamp(0.0, 1.0) as f32) * ph) / ch;
            let tag = format!("{} {r:.1} nT/min", codes(arr)[0]);
            let tx = if cx + 16.0 > f32::from(area.width) {
                (cx - 15.0).max(2.0)
            } else {
                cx + 1.5
            };
            put_lbl(buf, area, tx, py - 0.8, &tag, bold(MINT));
        }
    }
    holo::grid::time_axis(
        buf,
        area,
        times,
        [
            x0 / (f32::from(area.width) * cw),
            (x0 + pw) / (f32::from(area.width) * cw),
            y1 / ch + 0.5,
        ],
        5,
        "%H:%MZ",
    );
}

fn render_text_fallback(
    buf: &mut Buffer,
    area: Rect,
    st: &SceneState,
    arr: &MagnetometerArray,
    cursor_utc: u64,
    ctrl: MagnetometerCtrl,
) {
    if area.height < 3 || area.width < 16 {
        return;
    }
    let scale = max_abs_scale(arr, ctrl);
    let ch = if st.ascii { '#' } else { '█' };
    for i in 0..3 {
        let y = area.y
            + if area.height < 6 {
                i as u16
            } else {
                1 + i as u16 * 2
            };
        let code = codes(arr)[i];
        let Some(val) = arr[i]
            .as_ref()
            .and_then(|s| reading_at(s, sample_at(s, cursor_utc)?, ctrl))
        else {
            write(
                buf,
                row(area, y - area.y),
                &format!(" {code} --"),
                fg(MUTED),
            );
            continue;
        };
        let len = ((val.abs() / scale).clamp(0.0, 1.0) * f64::from(area.width.saturating_sub(16)))
            .round() as usize;
        let bar: String = std::iter::repeat_n(ch, len.max(1)).collect();
        write(
            buf,
            Rect::new(area.x + 1, y, area.width.saturating_sub(2), 1),
            &format!("{code} {val:+6.0} {bar}"),
            fg(station_ink(i)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracking::Tracking;
    use std::collections::BTreeMap;

    fn frame(index: usize, payload: usize, view: MagnetometerView, ascii: bool) -> String {
        let mut snap = Snapshot::default();
        crate::providers::magnetometer::demo_at(&mut snap, payload);
        let map = BTreeMap::from([("magnetometer".to_string(), snap)]);
        let mut track = Tracking::default();
        track.place = index;
        track.magnetometer.view = view;
        let mut st = SceneState::demo_for_test(&map, &track);
        st.ascii = ascii;
        holo::begin_frame(holo::kitty::GpuCaps::default(), ascii, false, false);
        let mut buf = Buffer::empty(Rect::new(0, 0, 120, 36));
        let area = buf.area;
        render(&mut buf, area, &st);
        buf.content.iter().map(|cell| cell.symbol()).collect()
    }

    #[test]
    fn views_reject_old_payloads_and_label_real_gaps() {
        let stale = frame(1, 0, MagnetometerView::ArrayDeck, false);
        assert!(!stale.contains("CMO"));
        assert!(stale.contains("AWAITING"));
        for view in [
            MagnetometerView::ArrayDeck,
            MagnetometerView::Hodogram3D,
            MagnetometerView::GicRate,
        ] {
            for ascii in [false, true] {
                let text = frame(4, 4, view, ascii);
                assert!(text.contains("PARTIAL"));
                assert!(text.contains("HON --"));
                assert!(text.contains("NO REPORT IN WINDOW"));
                assert!(text.contains("GUA"));
                assert!(!text.contains("CMO"));
            }
        }
    }

    #[test]
    fn same_timestamps_do_not_reuse_another_groups_curves() {
        let mut keys = std::collections::HashSet::new();
        let mut snap = Snapshot::default();
        for i in 0..GROUPS.len() {
            crate::providers::magnetometer::demo_at(&mut snap, i);
            let arr = snap.magnetometer.as_deref().unwrap();
            assert!(keys.insert(series_key(arr)));
        }
        let arr = std::sync::Arc::make_mut(snap.magnetometer.as_mut().unwrap());
        let station = arr[0].as_mut().unwrap();
        let stamp = station.samples[3].utc;
        station.samples[3].nt[0] = None;
        assert!(station_tip_3d(station, 1., stamp).is_none());
        assert!(keys.insert(series_key(arr)));
    }

    #[test]
    fn renders_all_three_magnetometer_views_without_panic() {
        let mut snap = Snapshot::default();
        crate::providers::demo_magnetometer(&mut snap);
        let mut map = BTreeMap::new();
        map.insert("magnetometer".to_string(), snap);
        let track = Tracking::default();
        let st = SceneState::demo_for_test(&map, &track);
        let arr = map["magnetometer"].magnetometer.as_deref().unwrap();
        let times = common_times(Some(arr));
        let mut buf = Buffer::empty(Rect::new(0, 0, 120, 32));
        render(&mut buf, Rect::new(0, 0, 120, 32), &st);
        let mut fb = PixelFb::default();
        fb.resize_clear(480, 260);
        let pal = theme::pal();
        for view in [
            MagnetometerView::ArrayDeck,
            MagnetometerView::Hodogram3D,
            MagnetometerView::GicRate,
        ] {
            let ctrl = MagnetometerCtrl {
                view,
                ..MagnetometerCtrl::default()
            };
            draw_gpu_canvas(&mut fb, &pal, &st, arr, &times, times[180], ctrl, 15);
            assert!(
                fb.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[0] > 40 || p[1] > 40)
            );
        }
    }
}
