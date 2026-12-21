use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

// Two sectors can have identical time grids, track and platform counts.
// Every cached layer must also distinguish their positions and velocities.
pub(super) fn plot_key(arr: &DrifterArray) -> u64 {
    let mut h = DefaultHasher::new();
    arr.title.hash(&mut h);
    for track in &arr.tracks {
        track.id.hash(&mut h);
        for fix in &track.fixes {
            fix.utc.hash(&mut h);
            fix.lat.to_bits().hash(&mut h);
            fix.lon.to_bits().hash(&mut h);
            fix.ve_ms.map(f64::to_bits).hash(&mut h);
            fix.vn_ms.map(f64::to_bits).hash(&mut h);
        }
    }
    for fix in &arr.swarm {
        fix.lat.to_bits().hash(&mut h);
        fix.lon.to_bits().hash(&mut h);
        fix.sst_c.map(f64::to_bits).hash(&mut h);
    }
    h.finish()
}

pub(super) fn coordinates(f: DrifterFix) -> String {
    let ns = if f.lat < 0. { "S" } else { "N" };
    let ew = if f.lon < 0. { "W" } else { "E" };
    format!("{:.2}{ns} {:.2}{ew}", f.lat.abs(), f.lon.abs())
}

pub(super) fn compact_reading(f: Option<DrifterFix>, utc: u64, columns: u16) -> String {
    let Some(f) = f else {
        return format!(" {} / GAP", format_utc(utc, "%H:%MZ"));
    };
    let speed = f
        .speed_ms()
        .map_or_else(|| "-- m/s".into(), |s| format!("{s:.2} m/s"));
    let dt = format_utc(
        f.utc,
        if columns >= 29 {
            "%Y-%m-%d %H:%MZ"
        } else {
            "%H:%MZ"
        },
    );
    let heading = f
        .heading_deg()
        .map(|d| format!(" / {:03.0}deg", d.round() % 360.))
        .unwrap_or_default();
    format!(" {dt} / {speed}{heading}")
}

pub(super) fn mode(
    s: Option<&Snapshot>,
    arr: Option<&DrifterArray>,
    reference: bool,
) -> (&'static str, Color) {
    if reference {
        (" [REF] ATLANTIC 2012 ", AMBER)
    } else if s.is_some_and(|s| s.error.is_some()) {
        (" [ERR] AOML ERDDAP ", CORAL)
    } else {
        match arr {
            Some(a) if a.live => (" [LIVE] IRIDIUM SBD ", MINT),
            Some(a) if a.swarm.is_empty() => (" [DEMO] ATLANTIC 2012 ", AMBER),
            Some(_) => (" [DEMO] IRIDIUM SBD ", AMBER),
            None => (" [SYNC] NOAA GDP ", TEAL),
        }
    }
}

pub(super) fn track_info(f: &DrifterFix, tr: &DrifterTrack) -> String {
    let extra = match (f.sst_c, tr.drogue_attached) {
        (Some(temp), _) => format!("SST {temp:.1}C"),
        (_, Some(true)) => "DROGUE OK".into(),
        _ => "GPS".into(),
    };
    format!("  {} | {extra}", coordinates(*f))
}

/// Sparse Iridium reports can be hundreds of kilometres apart. Show each
/// latest reported position in context, without filling in a velocity field.
pub(super) fn positions(
    fb: &mut PixelFb,
    pal: &Palette,
    arr: &DrifterArray,
    bounds: (f64, f64, f64, f64),
    mbox: (f32, f32, f32, f32),
) {
    let (south, north, west, east) = bounds;
    let color = color_rgb(pal.secondary);
    for fix in &arr.swarm {
        let lon = relative_lon(fix.lon, (west + east) * 0.5);
        if (south..=north).contains(&fix.lat) && (west..=east).contains(&lon) {
            let (x, y) = map_ll((fix.lat, lon), bounds, mbox);
            fb.dot_glow(x, y, color, 1.8, 4., 0.65, true);
        }
    }
}

pub(super) fn diagnostic(tr: &DrifterTrack, utc: u64, peak: f64) -> String {
    let short: String = tr
        .id
        .chars()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let Some(spd) = tr.fix_near(utc, 1800).and_then(DrifterFix::speed_ms) else {
        return format!(" {short:<6} --");
    };
    let fill = ((spd / peak).clamp(0., 1.) * 12.).round() as usize;
    let bar: String = std::iter::repeat_n('█', fill)
        .chain(std::iter::repeat_n('░', 12 - fill))
        .collect();
    format!(" {short:<6} {bar} {spd:4.2}m/s")
}

/// Keep the projected distances close to equal at the map centre. The
/// longitude interval can straddle 180 degrees, as in the Fiji view.
pub(super) fn bounds(arr: &DrifterArray, dims: (usize, usize)) -> (f64, f64, f64, f64) {
    let (south, north, west, east) = arr.bounds();
    let lat = (north + south) * 0.5;
    let lon = (east + west) * 0.5;
    let ratio = (dims.0 as f64 * 0.51) / (dims.1.max(1) as f64 * 0.82);
    let aspect = ratio.clamp(0.44, 3.) / lat.to_radians().cos().max(0.18);
    let width = (east - west).max((north - south) * aspect).min(360.);
    let height = (north - south).max((east - west) / aspect).min(180.);
    let y = (lat - height / 2.).clamp(-90., 90. - height);
    (y, y + height, lon - width / 2., lon + width / 2.)
}

pub(super) fn chart_land(
    fb: &mut PixelFb,
    pal: &Palette,
    bounds: (f64, f64, f64, f64),
    mbox: (f32, f32, f32, f32),
) {
    let (x, y, w, h) = mbox;
    let mut chart = PixelFb::default();
    chart.resize_no_clear((w.round() as usize).max(2), (h.round() as usize).max(2));
    let mut sea = *pal;
    sea.panel = pal.night_bg;
    crate::holo::region::Region::from_bounds(bounds).geography(&mut chart, sea);
    fb.blit_fb(x.round() as usize, y.round() as usize, &chart);
}

// Use the same cell boundaries for the lane frame, speed curve, labels
// and the moving rings. The last row is reserved for the common clock.
#[derive(Clone, Copy)]
pub(super) struct Lanes {
    rows: usize,
    n: usize,
    labels: bool,
}
impl Lanes {
    pub(super) fn new(area: Rect, n: usize) -> Self {
        Self {
            rows: area.height.max(1).into(),
            n: n.max(1),
            labels: area.width >= 36 && area.height >= 12,
        }
    }
    pub(super) fn caption(self, i: usize) -> f32 {
        (i * (self.rows - 1) / self.n) as f32
    }
    pub(super) fn interval(self, i: usize, h: f32) -> (f32, f32) {
        if self.labels {
            let row = h / self.rows as f32;
            (
                (self.caption(i) + 1.05) * row,
                (self.caption(i + 1) - 0.10) * row,
            )
        } else {
            let step = h * 0.91 / self.n as f32;
            (
                h * 0.045 + (i as f32 + 0.06) * step,
                h * 0.045 + (i as f32 + 0.94) * step,
            )
        }
    }
}
