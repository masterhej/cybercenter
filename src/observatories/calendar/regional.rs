//! CRU-CY is an independent ODbL database. Decode one 125-year record on
//! demand. Its annual column is a published value, not a monthly average.
use super::{Archive, Group, Place, Record, Sample, Scale, inflate_zlib};
use std::sync::{LazyLock, OnceLock};
const CRU: &str =
    "https://crudata.uea.ac.uk/cru/data/hrg/cru_ts_4.10/crucy.2606161920.v4.10/countries/";
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/atlas/climate.inc"
));
pub(super) const ARCHIVE: Group = Group {
    record: Record::Regional,
    first: 0,
    names: &[
        "Mean temperature",
        "Precipitation",
        "Wet days",
        "Ground frost",
        "Mean daily low",
        "Mean daily high",
    ],
    places: AREAS,
    unit: "deg C",
    credit: "CRU-CY 4.10 / ODbL",
    sources: &[
        "CRU-CY v4.10 / Climatic Research Unit, University of East Anglia",
        "https://crudata.uea.ac.uk/cru/data/hrg/cru_ts_4.10/",
        CRU,
        "https://doi.org/10.1038/s41597-020-0453-3",
        "Country and territory land averages, 1901-2025. All land is a separate spatial mean.",
        "Annual temperature means and precipitation, wet day and ground frost totals from CRU-CY.",
        "V shows monthly departures from the 1991-2020 average calculated here. Lower chart shows actual values.",
        "CRU-CY extract available under ODbL 1.0 / individual contents under DbCL 1.0.",
        "https://opendatacommons.org/licenses/odbl/1-0/",
        "https://opendatacommons.org/licenses/dbcl/1-0/",
    ],
};
pub(super) fn archive(site: usize, metric: usize) -> &'static Archive {
    static STREAMS: LazyLock<Vec<OnceLock<Archive>>> =
        LazyLock::new(|| (1..OFFSET.len()).map(|_| OnceLock::new()).collect());
    let i = site * ARCHIVE.names.len() + metric;
    STREAMS[i].get_or_init(|| {
        let data = include_bytes!(concat!(env!("WORLDDATA_FIXTURES_DIR"), "/atlas/climate.z"));
        let raw = inflate_zlib(&data[OFFSET[i]..OFFSET[i + 1]]);
        assert_eq!(raw.len(), 125 * 26);
        let rows = raw
            .as_chunks::<26>()
            .0
            .iter()
            .map(|row| {
                std::array::from_fn(|m| {
                    let x = u16::from_le_bytes([row[m * 2], row[m * 2 + 1]]);
                    (x != u16::MAX).then(|| Sample::exact((x as f32 - 1000.) / 10.))
                })
            })
            .collect();
        Archive { first: 1901, rows }
    })
}
pub(super) fn baseline(a: &Archive, month: usize) -> Option<f32> {
    let total =
        (1991..=2020).try_fold(0., |sum, y| Some(sum + f64::from(a.value(y, month)?.value)))?;
    Some((total / 30.) as f32)
}
pub(super) fn departures(a: &Archive, base: &[Option<f32>; 13]) -> Scale {
    let limit = a
        .rows
        .iter()
        .flat_map(|row| row.iter().zip(base).skip(1))
        .filter_map(|(&s, &b)| Some((s?.value - b?).abs()))
        .fold(0.1, f32::max);
    Scale {
        min: -limit,
        max: limit,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn national_totals_and_monthly_mean_have_distinct_units() {
        let rain = archive(0, 1);
        assert_eq!(rain.value(2025, 0).unwrap().value, 756.8);
        assert_eq!(rain.value(2025, 1).unwrap().value, 45.6);
        assert_eq!(archive(0, 0).value(2025, 1).unwrap().value, -2.8);
        assert!(rain.value(1900, 0).is_none());
        assert_eq!(OFFSET.len(), 1 + 6 * 292);
    }
    #[test]
    fn incomplete_reference_period_has_no_comparison() {
        let mut a = Archive {
            first: 1991,
            rows: vec![[Some(Sample::exact(14.)); 13]; 30],
        };
        a.rows[3][2] = None;
        assert_eq!(baseline(&a, 2), None);
        assert_eq!(baseline(&a, 3), Some(14.));
    }
}
