//! Finite NOAA NDBC archives. Never substitute one timestamp for another.
use crate::asset_codec::inflate_zlib_str;
use sgp4::chrono::NaiveDateTime;
use std::sync::OnceLock;

pub(crate) const N: usize = 46;
const BINS: &[u8] = include_bytes!(concat!(env!("WORLDDATA_COMPRESSED_DIR"), "/bins.csv.zlib"));
const WIND: &[u8] = include_bytes!(concat!(env!("WORLDDATA_COMPRESSED_DIR"), "/wind.csv.zlib"));
const SWELL: &[u8] = include_bytes!(concat!(env!("WORLDDATA_COMPRESSED_DIR"), "/swell.csv.zlib"));
const DATETIME: &str = "%Y-%m-%dT%H:%MZ";

#[derive(Clone, Copy, Debug)]
pub(crate) struct Partition {
    pub(crate) total_m: Option<f32>,
    pub(crate) swell_m: Option<f32>,
    pub(crate) swell_s: Option<f32>,
    pub(crate) wind_m: Option<f32>,
    pub(crate) wind_s: Option<f32>,
}

#[derive(Clone, Debug)]
pub(crate) struct Frame {
    pub(crate) utc: NaiveDateTime,
    pub(crate) minute: u16,
    pub(crate) separation: Option<f32>,
    pub(crate) summary: Option<Partition>,
    pub(crate) density: [Option<f32>; N],
}

impl Frame {
    pub(crate) fn peak_bin(&self) -> Option<usize> {
        self.density
            .iter()
            .enumerate()
            .filter_map(|(i, d)| d.map(|v| (i, v)))
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .map(|(i, _)| i)
    }
}

pub(crate) struct Capture {
    pub(crate) label: &'static str,
    pub(crate) first_date: String,
    pub(crate) ceiling: f32,
    pub(crate) span: u16,
    pub(crate) reference: usize,
    pub(crate) frames: Vec<Frame>,
}

impl Capture {
    /// Each recorded slice covers a nominal 30-minute display window, clipped
    /// at midpoints against nearby rows. Does not bridge real reporting gaps.
    pub(crate) fn absolute_band(&self, index: usize) -> (f32, f32) {
        let f = f32::from(self.frames[index].minute);
        let midpoint = |near: usize| (f32::from(self.frames[near].minute) + f) / 2.;
        let left = index
            .checked_sub(1)
            .map_or(f - 15., midpoint)
            .max(f - 15.)
            .max(0.);
        let next = if index + 1 < self.frames.len() {
            midpoint(index + 1)
        } else {
            f + 15.
        };
        let right = next.min(f + 15.).min(f32::from(self.span));
        (left, right)
    }

    /// Hits on intentional gaps do not jump to an unrelated reading.
    pub(crate) fn frame_at(&self, minute: f32) -> Option<usize> {
        let i = self
            .frames
            .partition_point(|f| f32::from(f.minute) < minute);
        [i.checked_sub(1), Some(i)]
            .into_iter()
            .flatten()
            .filter(|&n| n < self.frames.len())
            .find(|&n| {
                let (l, r) = self.absolute_band(n);
                (l..r).contains(&minute)
            })
    }
}

fn timestamp(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, DATETIME).expect("valid bundled timestamp")
}

fn parse(csv: &str, label: &'static str, start: &str, end: &str, reference: &str) -> Capture {
    let t0 = timestamp(start);
    let span = (timestamp(end) - t0).num_minutes().try_into().unwrap();
    let frames: Vec<_> = csv
        .lines()
        .skip(1)
        .map(|line| {
            let mut f = line.split(',');
            let utc = timestamp(f.next().unwrap());
            let minute = (utc - t0).num_minutes().try_into().unwrap();
            let separation = f.next().unwrap().parse().ok();
            let has_summary = f.next() == Some("1");
            let mut read = || f.next().unwrap().parse().ok();
            let summary = Partition {
                total_m: read(),
                swell_m: read(),
                swell_s: read(),
                wind_m: read(),
                wind_s: read(),
            };
            let density = std::array::from_fn(|_| read());
            assert!(f.next().is_none(), "unexpected spectral bin");
            Frame {
                utc,
                minute,
                separation,
                summary: has_summary.then_some(summary),
                density,
            }
        })
        .collect();
    let reference = timestamp(reference);
    let reference = frames.iter().position(|f| f.utc == reference).unwrap();
    Capture {
        label,
        first_date: start[..10].to_owned(),
        ceiling: 90.,
        span,
        reference,
        frames,
    }
}

pub(crate) fn bins() -> &'static [f32; N] {
    static B: OnceLock<[f32; N]> = OnceLock::new();
    B.get_or_init(|| {
        inflate_zlib_str(BINS)
            .lines()
            .skip(1)
            .map(|f| f.parse().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap()
    })
}

fn san_francisco() -> &'static [Capture; 2] {
    static WINDOWS: OnceLock<[Capture; 2]> = OnceLock::new();
    WINDOWS.get_or_init(|| {
        [
            parse(
                &inflate_zlib_str(WIND),
                "WIND-WAVE CAPTURE",
                "2026-12-03T00:00Z",
                "2026-12-05T00:00Z",
                "2026-12-04T01:40Z",
            ),
            parse(
                &inflate_zlib_str(SWELL),
                "LONG-PERIOD CAPTURE",
                "2026-12-18T00:00Z",
                "2026-12-19T22:00Z",
                "2026-12-19T20:40Z",
            ),
        ]
    })
}

// These station pairs share a vertical scale so different energies remain
// comparable when switching between the wind-wave and swell examples.
fn window(csv: &str, id: &str, label: &'static str) -> Capture {
    let mut header = csv.lines().next().unwrap().split(',');
    assert_eq!(header.next(), Some(id));
    parse(
        csv,
        label,
        header.next().unwrap(),
        header.next().unwrap(),
        header.next().unwrap(),
    )
}

fn replays() -> &'static [[Capture; 2]] {
    static WINDOWS: OnceLock<Vec<[Capture; 2]>> = OnceLock::new();
    WINDOWS.get_or_init(|| {
        let csv = inflate_zlib_str(include_bytes!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/wave_spectrum/replays.csv.zlib"
        )));
        let mut windows = csv.split('@').skip(1);
        let pairs = crate::wave_spectrum::PLACES[1..]
            .iter()
            .map(|station| {
                let mut pair = [
                    window(windows.next().unwrap(), station.id, "WIND-WAVE CAPTURE"),
                    window(windows.next().unwrap(), station.id, "SWELL CAPTURE"),
                ];
                let max = pair
                    .iter()
                    .flat_map(|c| &c.frames)
                    .flat_map(|f| f.density.iter().flatten())
                    .copied()
                    .fold(0., f32::max);
                for c in &mut pair {
                    c.ceiling = (max / 5.).ceil().max(1.) * 5.;
                }
                pair
            })
            .collect();
        assert!(windows.next().is_none());
        pairs
    })
}

pub(crate) fn captures(station: usize) -> &'static [Capture; 2] {
    match station {
        0 => san_francisco(),
        i => &replays()[i - 1],
    }
}

/// Display support only. Internal boundaries are midpoints in **frequency**;
/// outer edges extend half the adjacent bin spacing. Not integration widths.
pub(crate) fn edges() -> &'static [f32; N + 1] {
    static E: OnceLock<[f32; N + 1]> = OnceLock::new();
    E.get_or_init(|| {
        let b = bins();
        std::array::from_fn(|i| match i {
            0 => b[0] - (b[1] - b[0]) / 2.,
            N => b[N - 1] + (b[N - 1] - b[N - 2]) / 2.,
            _ => (b[i - 1] + b[i]) / 2.,
        })
    })
}

pub(crate) fn bin_at(frequency: f32) -> Option<usize> {
    let e = edges();
    if !(e[0]..e[N]).contains(&frequency) {
        return None;
    }
    Some(e.partition_point(|&x| x <= frequency) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_anchors_and_no_nearest_summary() {
        let [w, s] = captures(0);
        assert_eq!([w.frames.len(), s.frames.len()], [94, 91]);
        assert_eq!(
            [w, s].map(|c| c.frames.iter().filter(|f| f.summary.is_some()).count()),
            [18, 4]
        );
        for (c, f, d, sw, ww) in [(w, 0.15, 5.63, 1.3, 2.3), (s, 0.058, 17.8, 3.3, 0.4)] {
            let a = &c.frames[c.reference];
            let i = a.peak_bin().unwrap();
            assert_eq!(bins()[i], f);
            assert_eq!(a.density[i], Some(d));
            let row = a.summary.unwrap();
            assert_eq!(row.swell_m, Some(sw));
            assert_eq!(row.wind_m, Some(ww));
            assert!(a.density.contains(&Some(0.)));
            assert!(
                c.frames
                    .windows(2)
                    .all(|frames| frames[0].minute < frames[1].minute)
            );
        }
        assert!(
            s.frames
                .iter()
                .find(|f| f.utc == timestamp("2026-12-19T21:20Z"))
                .unwrap()
                .summary
                .is_none()
        );
        assert_eq!(
            s.frames.iter().filter(|f| f.separation.is_none()).count(),
            1
        );
    }

    #[test]
    fn replay_pairs_have_ordered_rows_common_scale_and_exact_contrasting_partitions() {
        for [wind, swell] in replays() {
            assert_eq!(wind.ceiling, swell.ceiling);
            for c in [wind, swell] {
                assert!(c.frames.len() >= 80);
                assert!(c.frames.array_windows().all(|[a, b]| a.utc < b.utc));
                for (i, frame) in c.frames.iter().enumerate() {
                    assert_eq!(c.frame_at(f32::from(frame.minute)), Some(i));
                    assert!(
                        frame
                            .density
                            .iter()
                            .flatten()
                            .all(|v| (0.0..=c.ceiling).contains(v))
                    );
                }
            }
            let a = wind.frames[wind.reference].summary.unwrap();
            let b = swell.frames[swell.reference].summary.unwrap();
            assert!(a.wind_m.unwrap() > a.swell_m.unwrap());
            assert!(b.wind_m.unwrap() < b.swell_m.unwrap());
        }
    }

    #[test]
    fn frequency_and_time_use_real_variable_spacing_and_gaps() {
        for (i, &v) in bins().iter().enumerate() {
            assert_eq!(bin_at(v), Some(i));
        }
        assert_eq!(bin_at(0.), None);
        assert!(edges()[1] - edges()[0] < edges()[N] - edges()[N - 1]);
        for c in captures(0) {
            let frames = &c.frames;
            for (i, f) in frames.iter().enumerate() {
                assert_eq!(c.frame_at(f32::from(f.minute)), Some(i));
            }
            let gap = frames
                .windows(2)
                .find(|f| f[1].minute - f[0].minute > 30)
                .unwrap();
            assert_eq!(
                c.frame_at((f32::from(gap[1].minute) + f32::from(gap[0].minute)) / 2.),
                None
            );
        }
    }
}
