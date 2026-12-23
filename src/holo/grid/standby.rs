//! Empty instruments retain the display scale or reference geometry and
//! the channel's own source, retry and error text. No synthetic samples.
use crate::holo::{self, cache, color_rgb, fb::PixelFb, stage25d};
use crate::{catalog::Kind, scenes::SceneState, theme};
use ratatui::{buffer::Buffer, layout::Rect};
use std::f32::consts::{PI, TAU};

/// Most extension views have a self-contained sample to allow previews
/// without a provider. In live panes, wait for their typed measurements
/// instead of drawing the sample under a WAIT or ERROR badge.
pub(crate) fn extension(buf: &mut Buffer, r: Rect, kind: Kind, st: &SceneState) -> bool {
    let Some(key) = crate::ext_registry::source_key(kind) else {
        return false;
    };
    let snapshot = st.snapshots.get(key);
    if kind == Kind::HarborClockwork
        || snapshot
            .and_then(|s| s.ext.as_deref())
            .and_then(|e| crate::ext_registry::live_reading(kind, e))
            .is_some()
    {
        return false;
    }
    let error = snapshot.and_then(|s| s.error.as_deref());
    let status = if error.is_some() {
        "FEED OFFLINE"
    } else {
        "AWAITING DATA"
    };
    let lines = if r.height >= 7 && error.is_some() {
        2
    } else {
        1
    };
    let head = theme::row(r, 0);
    theme::fill(buf, head, theme::BAR);
    let ink = if error.is_some() {
        theme::CORAL
    } else {
        theme::TEAL
    };
    theme::fields(buf, head, status, theme::bold(ink));
    if lines > 1
        && let Some(detail) = error
    {
        theme::fields(buf, theme::row(r, 1), detail, theme::fg(theme::MUTED));
    }
    if r.height > lines {
        let area = Rect::new(r.x, r.y + lines, r.width, r.height - lines);
        let offset = key.bytes().fold(0u64, |v, byte| v + u64::from(byte));
        receiver(
            buf,
            area,
            st.tick.wrapping_add(offset),
            error.is_some(),
            Guide::for_kind(kind),
        );
    }
    true
}

pub(crate) fn feed(buf: &mut Buffer, inner: Rect, state: &SceneState, kind: Kind, source: &str) {
    if !state.tiled && !matches!(source, "WAIT" | "ERROR" | "CACHED") {
        return;
    }
    // The origin describes the whole snapshot. A cached status line can
    // survive a refresh even when there is no series for this projection.
    let failed = match source {
        "ERROR" | "CACHED" => true,
        // A custom desk can intentionally have no symbols or locations,
        // including while the rest of the wall is displaying demo data.
        "DEMO" | "SIM" if kind.source_key().is_some() => false,
        "WAIT" | "LIVE" | "HOST" | "CALC" | "PROBE" => false,
        _ => return,
    };
    if holo::skip_rects(|slots| slots.iter().any(|r| r.intersects(inner))) {
        return;
    }
    let area = inner.intersection(buf.area);
    // Dedicated Braille projections use ordinary terminal cells, so they
    // do not reserve a native image rectangle.
    if !holo::kitty::is_active() && area.positions().any(|p| super::is_graphic_cell(&buf[p])) {
        return;
    }
    let top = (area.y..area.bottom())
        .rev()
        .find(|&y| (area.x..area.right()).any(|x| !buf[(x, y)].symbol().trim().is_empty()))
        .map_or(area.y, |y| y + 1);
    let plot = Rect::new(area.x, top, area.width, area.bottom() - top);
    receiver(buf, plot, state.tick, failed, Guide::for_kind(kind));
}

pub(crate) fn local(buf: &mut Buffer, area: Rect, state: &SceneState, kind: Kind, label: &str) {
    theme::fields(buf, theme::row(area, 0), label, theme::fg(theme::MUTED));
    if area.height > 1 {
        let plot = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
        receiver(buf, plot, state.tick, false, Guide::for_kind(kind));
    }
}

/// The only moving mark is a scan around an empty ring. It does not
/// represent observations, sound levels, or a percentage of completion.
fn receiver(buf: &mut Buffer, plot: Rect, tick: u64, error: bool, guide: Guide) {
    if plot.width < 8 || plot.is_empty() {
        return;
    }
    let step = if error { 0 } else { (tick / 4) % 48 };
    let sig = holo::sig_hash(&[
        0x4944_4c45,
        guide as u64,
        step,
        u64::from(error),
        holo::palette_hash(theme::pal()).into(),
    ]);
    super::present(buf, plot, sig, |fb| draw_receiver(fb, step, error, guide));
}

#[derive(Clone, Copy)]
enum Guide {
    Scale,
    Map,
    Orbits,
    Echo,
    Chip,
    Dial,
}

impl Guide {
    fn for_kind(kind: Kind) -> Self {
        use Kind::*;
        match kind {
            Flights | Threats | GlobalThreats | EarthContactSheet | EarthRotation
            | WeatherRadar | RadioAbsorption | FireballArchive | TorMesh | OoniPressure
            | BgpStorm => Self::Map,
            Satellites | ExoplanetAtlas | FlybyDesk | Solar | Moon | DsnNow | CosmicImpact
            | ClockOrrery => Self::Orbits,
            Coastal | WaveWatch | RiverGauge | DartTsunami | OceanDrifters | RfFoundry
            | LogRadar | LanReef => Self::Echo,
            System | Trees | StatusDeck | ReleaseRadar | Probe | SocketMatrix | PodForge
            | FleetRack => Self::Chip,
            Stocks | Transfers | Logs | YieldCurve | GridPulse | Magnetometer | SoundingDesk
            | TraceLab | GammaLab | MempoolQuarry => Self::Scale,
            _ => Self::Dial,
        }
    }

    fn draw(self, fb: &mut PixelFb, center: (f32, f32), r: f32) {
        let p = theme::pal();
        let edge = color_rgb(p.edge);
        let (x, y) = center;
        fb.fill_bg(color_rgb(p.panel));
        match self {
            Self::Map => holo::geo::reference_globe(fb, center, r * 0.81),
            Self::Scale => {
                for i in 1..12 {
                    fb.vline_1px(fb.w * i / 12, edge, 0.44, 3);
                }
                for i in 1..6 {
                    fb.hline_1px(fb.h * i / 6, edge, 0.52, 0);
                }
            }
            Self::Orbits => {
                let w = (x * 0.89).min(2.1 * r);
                for m in [0.68, 1.] {
                    stage25d::draw_ellipse_ring(
                        fb,
                        center,
                        w * m,
                        r * 0.42 * m,
                        edge,
                        0.86,
                        0.95,
                        0,
                    );
                }
                stage25d::draw_ellipse_ring(fb, center, r * 0.3, r * 1.23, edge, 0.78, 0.85, 3);
            }
            Self::Echo => {
                for i in 1..=5 {
                    let outer = r * (1. + i as f32 * 0.28);
                    for a in [0., PI] {
                        stage25d::draw_arc_band(
                            fb,
                            center,
                            outer - 1.3,
                            outer,
                            a - 0.52,
                            a + 0.52,
                            edge,
                            0.83,
                        );
                    }
                }
            }
            Self::Chip => {
                for i in -4..=4 {
                    let v = r * i as f32 * 0.195;
                    for side in [-1., 1.] {
                        let end = (x * 0.85).min(r * (1.8 - v.abs() / r * 0.5));
                        fb.line_aa(
                            (x + side * r, y + v),
                            (x + side * end, y + v),
                            edge,
                            0.75,
                            0.,
                            0.80,
                            false,
                        );
                        fb.line_aa(
                            (x + v, y + side * r),
                            (x + v, y + side * r * 1.22),
                            edge,
                            0.75,
                            0.,
                            0.80,
                            false,
                        );
                    }
                }
            }
            Self::Dial => {
                for y in [y * 0.5, y * 1.5] {
                    fb.hline_1px(y as usize, edge, 0.48, 5);
                }
            }
        }
    }
}

fn draw_receiver(fb: &mut PixelFb, step: u64, error: bool, guide: Guide) {
    let pal = theme::pal();
    let edge = color_rgb(pal.edge);
    let color = color_rgb(if error { pal.alert } else { pal.secondary });
    let (cx, cy) = (fb.w as f32 * 0.5, fb.h as f32 * 0.5);
    let radius = cx.min(cy) * 0.70;
    let a = TAU * step as f32 / 48.;
    let key = cache::BackdropKey {
        tag: 0x4944,
        w: fb.w as u16,
        h: fb.h as u16,
        pal_hash: holo::palette_hash(pal),
        params: guide as u64,
    };
    cache::get_or_render(fb, key, false, |fb| guide.draw(fb, (cx, cy), radius));
    stage25d::draw_chamber_frame(fb, edge, color);
    for side in [-1., 1.] {
        let end = cx + side * radius * 1.35;
        let start = cx + side * cx * 0.91;
        fb.line_aa((start, cy), (end, cy), edge, 0.65, 0., 0.73, false);
        let blink = 0.5 + 0.5 * a.cos();
        let marker = (start - end) * blink + end;
        fb.line_aa(
            (marker, cy - radius * 0.115),
            (marker, cy + radius * 0.115),
            color,
            0.95,
            3.,
            0.94,
            true,
        );
    }
    let size = (radius * 0.045).clamp(0.7, 3.);
    fb.ring_aa(cx, cy, radius * 0.83, edge, 0.7, 0., 0.94, false);
    for i in 0..16 {
        let offset = TAU * i as f32 / 16.;
        stage25d::draw_arc_band(
            fb,
            (cx, cy),
            radius - size,
            radius,
            offset,
            offset + 0.28,
            edge,
            0.87,
        );
    }
    if error {
        for d in [-1., 1.] {
            let h = radius * 0.32;
            fb.line_aa(
                (cx - h, cy - d * h),
                (cx + h, cy + d * h),
                color,
                size,
                2.,
                0.95,
                true,
            );
        }
    } else {
        for offset in [a, a + PI] {
            stage25d::draw_arc_band(
                fb,
                (cx, cy),
                radius * 0.62 - size,
                radius * 0.62 + size,
                offset,
                offset + 1.66,
                color,
                0.88,
            );
        }
        fb.ring_aa(cx, cy, radius * 0.22, color, 0.8, 1., 0.72, true);
    }
}

pub(crate) fn audio(buf: &mut Buffer, area: Rect, rgb: [u8; 3]) {
    let key = holo::sig_hash(&[
        0x4d55_5445,
        u32::from_le_bytes([rgb[0], rgb[1], rgb[2], 0]).into(),
        holo::palette_hash(theme::pal()).into(),
    ]);
    super::present(buf, area, key, |fb| {
        let pal = theme::pal();
        fb.fill_bg(color_rgb(pal.panel));
        for x in 1..12 {
            fb.vline_1px(fb.w * x / 12, color_rgb(pal.edge), 0.52, 3);
        }
        let mid = fb.h as f32 / 2.;
        fb.line_aa((0., mid), (fb.w as f32, mid), rgb, 0.6, 1.8, 0.62, true);
        fb.draw_hud_ticks(color_rgb(pal.edge));
    });
}
