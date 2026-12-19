use crate::{
    basin_replay_ctrl::{BasinCtrl, Pick},
    basin_replay_data::{DAYS, N, Reading, series},
    basin_replay_gpu::{self as gpu, GRAPH, LOW_DAY},
    holo::{self, kitty},
    scenes::SceneState,
    theme::{self, AMBER, BAR, MINT, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};

pub(crate) const NASA: &str = "https://science.nasa.gov/earth/earth-observatory/lake-powell-rebounds-but-drought-remains-152082/";
pub(crate) const USBR: &str = "https://www.usbr.gov/rsvrWater/table/HistoricTable.html?datatype=Daily+Data&elev=1928&endDate=21-Oct-2023&reservoirtype=Reservoir&siteID=919&siteName=LAKE+POWELL&startDate=22-Sep-2022&stor=1719";
const HINT: &str =
    " A/D Curtain   W/S Day   +/- Two Weeks   V Stage/Storage   F Image Dates   T Tour/Lock";

fn ctrl(st: &SceneState) -> BasinCtrl {
    st.tracking.map(|t| t.basin_replay).unwrap_or_default()
}

fn canvas(r: Rect) -> Option<Rect> {
    (r.width >= 96 && r.height >= 27).then(|| Rect::new(r.x, r.y + 2, r.width, r.height - 3))
}

pub(crate) fn pick(r: Rect, x: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = canvas(r)?;
    let caps = kitty::runtime_caps();
    if !a.contains((x, y).into()) || st.ascii || st.reduced_color || !caps.enabled() {
        return None;
    }
    let cell = (f32::from(caps.cell_w), f32::from(caps.cell_h));
    pick_at(
        (
            (f32::from(x - a.x) + 0.5) * cell.0,
            (f32::from(y - a.y) + 0.5) * cell.1,
        ),
        (f32::from(a.width) * cell.0, f32::from(a.height) * cell.1),
    )
}

fn pick_at((x, y): (f32, f32), (w, h): (f32, f32)) -> Option<Pick> {
    let [l, t, r, b] = gpu::image_rect(w, h);
    if (l..=r).contains(&x) && (t..=b).contains(&y) {
        return Some(Pick::Wipe(((x - l) * 100. / (r - l)).round() as u8));
    }
    let [l, t, r, b] = GRAPH;
    if (l..=r).contains(&(x / w)) && (t..=b).contains(&(y / h)) {
        return Some(Pick::Day(
            (((x / w - l) / (r - l)) * (N - 1) as f32).round() as usize,
        ));
    }
    None
}

fn stage(d: Reading) -> String {
    d.stage
        .map_or_else(|| "not reported".into(), |v| format!("{v:.2} ft"))
}
fn storage(d: Reading) -> String {
    d.storage.map_or_else(
        || "not reported".into(),
        |v| format!("{:.3} M acre-ft", f64::from(v) / 1e6),
    )
}

fn txt(buf: &mut Buffer, a: Rect, x: f32, y: f32, s: &str, style: Style) {
    let x = (x * f32::from(a.width)) as u16;
    let y = (y * f32::from(a.height)) as u16;
    write(
        buf,
        Rect::new(a.x + x, a.y + y, a.width.saturating_sub(x), 1),
        s,
        style,
    );
}

fn readouts(buf: &mut Buffer, a: Rect, d: Reading, l: BasinCtrl) {
    txt(buf, a, 0.73, 0.085, "USBR DAILY RECORD", bold(TEAL));
    txt(buf, a, 0.73, 0.149, d.date, bold(MINT));
    txt(buf, a, 0.73, 0.250, "POOL ELEVATION", fg(MUTED));
    txt(buf, a, 0.73, 0.308, &stage(d), bold(MINT));
    txt(buf, a, 0.73, 0.410, "REPORTED STORAGE", fg(MUTED));
    txt(buf, a, 0.73, 0.469, &storage(d), bold(AMBER));
    txt(buf, a, 0.73, 0.557, "ARCHIVE LOW", fg(MUTED));
    txt(
        buf,
        a,
        0.73,
        0.612,
        &format!("{}  {}", series()[LOW_DAY].date, stage(series()[LOW_DAY])),
        bold(AMBER),
    );
    let (hi, lo, label) = if l.storage {
        ("10", "5", "STORAGE / MILLION ACRE-FT")
    } else {
        ("3590", "3510", "POOL ELEVATION / FEET")
    };
    txt(buf, a, 0.086, 0.768, label, bold(TEAL));
    txt(buf, a, 0.021, GRAPH[1], hi, fg(MUTED));
    txt(buf, a, 0.021, GRAPH[3] - 0.011, lo, fg(MUTED));
}

fn captions(buf: &mut Buffer, a: Rect, wipe: u8) {
    txt(buf, a, 0.045, 0.016, "LANDSAT OPTICAL CURTAIN", bold(TEAL));
    let tag = match wipe {
        0 => "LANDSAT 8 / 2023-10-20".into(),
        100 => "LANDSAT 9 / 2022-09-23".into(),
        n => format!("{}  |  {n:02}%  |  {}", DAYS[0], DAYS[1]),
    };
    txt(buf, a, 0.045, 0.716, &tag, bold(MINT));
}

fn compact(buf: &mut Buffer, r: Rect, d: Reading) {
    write(
        buf,
        row(r, 2),
        &format!(" {} | USBR daily record", d.date),
        bold(TEAL),
    );
    write(
        buf,
        row(r, 3),
        &format!(" ELEVATION  {}", stage(d)),
        bold(MINT),
    );
    write(
        buf,
        row(r, 4),
        &format!(" STORAGE    {}", storage(d)),
        bold(AMBER),
    );
    write(
        buf,
        row(r, 5),
        " LANDSAT: 2022-09-23 / 2023-10-20",
        fg(MUTED),
    );
    write(
        buf,
        row(r, 6),
        " W/S Day   F Image Dates   T Tour/Lock",
        fg(MUTED),
    );
}

pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let l = ctrl(st);
    let d = series()[l.day(st.tick)];
    let head = row(r, 0);
    theme::fill(buf, head, BAR);
    write(buf, head, " BASIN REPLAY / LAKE POWELL", bold(TEAL));
    if r.width >= 36 {
        theme::right(
            buf,
            head,
            if l.touring() { "[TOUR]" } else { "[LOCK]" },
            bold(MINT),
        );
    }
    write(
        buf,
        row(r, 1),
        " NASA / USGS LANDSAT + USBR HISTORICAL RECORDS",
        fg(MUTED),
    );
    let Some(a) = canvas(r) else {
        compact(buf, r, d);
        return;
    };
    let p = theme::pal();
    let sig = holo::sig_hash(&[
        0x004c_504f_5745_4c4c,
        u64::from(l.wipe),
        l.day(st.tick) as u64,
        u64::from(l.storage),
        u64::from(holo::palette_hash(p)),
    ]);
    if !st.ascii
        && !st.reduced_color
        && kitty::render_panel_raw(a, sig, |f| gpu::draw(f, &p, l, st.tick))
    {
        holo::register_rect(a);
        captions(buf, a, l.wipe);
        readouts(buf, a, d, l);
    } else {
        compact(buf, r, d);
    }
    write(buf, row(r, r.height - 1), HINT, fg(MUTED));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_and_timeline_picks_do_not_collide() {
        let p = (1440., 750.);
        let [l, t, r, b] = gpu::image_rect(p.0, p.1);
        let [gl, gt, gr, gb] = GRAPH;
        assert!(matches!(
            pick_at(((l + r) / 2., (t + b) / 2.), p),
            Some(Pick::Wipe(50))
        ));
        assert!(matches!(
            pick_at(((gl + gr) * p.0 / 2., (gt + gb) * p.1 / 2.), p),
            Some(Pick::Day(196))
        ));
        assert!(pick_at((p.0 * 0.88, p.1 * 0.4), p).is_none());
    }
}
