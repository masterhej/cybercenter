use jpeg_decoder::{Decoder, PixelFormat};
use sgp4::chrono::NaiveDate;
use std::{io::Cursor, sync::OnceLock};

const CSV: &str = include_str!("providers/fixtures/basin_replay/powell.csv");
const BEFORE: &[u8] = include_bytes!("providers/fixtures/basin_replay/2022-09-23.jpg");
const AFTER: &[u8] = include_bytes!("providers/fixtures/basin_replay/2023-10-20.jpg");
pub(crate) const N: usize = 393;
pub(crate) const DAYS: [&str; 2] = ["2022-09-23", "2023-10-20"];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Reading {
    pub date: &'static str,
    pub stage: Option<f32>,
    pub storage: Option<u32>,
}

fn row(text: &'static str) -> Option<Reading> {
    let mut col = text.split(',');
    let date = col.next()?;
    let stage = col.next()?;
    let storage = col.next()?;
    if col.next().is_some() {
        return None;
    }
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
    let stage = if stage.is_empty() {
        None
    } else {
        Some(stage.parse::<f32>().ok()?)
    };
    let storage = if storage.is_empty() {
        None
    } else {
        Some(storage.parse::<u32>().ok()?)
    };
    if stage.is_some_and(|n| !n.is_finite() || !(3000. ..=3800.).contains(&n))
        || storage.is_some_and(|n| n > 32_000_000)
    {
        return None;
    }
    Some(Reading {
        date,
        stage,
        storage,
    })
}

pub(crate) fn series() -> &'static [Reading; N] {
    static DATA: OnceLock<[Reading; N]> = OnceLock::new();
    DATA.get_or_init(|| {
        CSV.lines()
            .skip(1)
            .map(|l| row(l).expect("pinned USBR row"))
            .collect::<Vec<_>>()
            .try_into()
            .expect("pinned USBR date range")
    })
}

pub(crate) struct Photo(pub Vec<u8>);

fn decode(bytes: &[u8]) -> Option<Photo> {
    let mut d = Decoder::new(Cursor::new(bytes));
    d.read_info().ok()?;
    let info = d.info()?;
    if (info.width, info.height, info.pixel_format) != (720, 480, PixelFormat::RGB24) {
        return None;
    }
    Some(Photo(d.decode().ok()?))
}

pub(crate) fn plates() -> &'static [Photo; 2] {
    static IMAGES: OnceLock<[Photo; 2]> = OnceLock::new();
    IMAGES.get_or_init(|| [BEFORE, AFTER].map(|image| decode(image).expect("pinned NASA image")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_series_matches_both_nasa_capture_dates_and_keeps_all_dates() {
        let s = series();
        assert_eq!((s[0].date, s[N - 1].date), (DAYS[0], DAYS[1]));
        assert_eq!((s[0].stage, s[N - 1].stage), (Some(3529.46), Some(3572.93)));
        assert_eq!(
            (s[0].storage, s[N - 1].storage),
            (Some(5805107), Some(8740787))
        );
        for pair in s.windows(2) {
            let date = |r: Reading| NaiveDate::parse_from_str(r.date, "%Y-%m-%d").unwrap();
            assert_eq!(date(pair[0]).succ_opt(), Some(date(pair[1])));
        }
    }
    #[test]
    fn missing_is_not_zero_and_jpegs_are_distinct() {
        assert!(row("2023-04-01,,").unwrap().storage.is_none());
        assert!(row("2023-04-01,NaN,0").is_none());
        assert_ne!(plates()[0].0, plates()[1].0);
    }
}
