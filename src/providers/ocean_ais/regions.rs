//! The map, receiver filter, picker and fixture generators share these bounds.
//! Coordinates are chart centers and rectangles, not receiver locations.

use super::Fix;
use crate::places::Place;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feed {
    Kystverket,
    Fintraffic,
    Noaa(usize),
}
use Feed::*;

#[derive(Clone, Copy)]
pub(crate) struct Area {
    pub place: Place,
    pub feed: Feed,
    pub west: f32,
    pub south: f32,
    pub east: f32,
    pub north: f32,
}

impl Area {
    const fn new(
        id: &'static str,
        name: &'static str,
        region: &'static str,
        aliases: &'static str,
        feed: Feed,
        bounds: [f64; 4],
    ) -> Self {
        let (detail, url) = match feed {
            Fintraffic => ("Live AIS · Fintraffic", crate::providers::baltic_ais::URL),
            Kystverket => ("Live AIS · Kystverket", super::URL),
            Noaa(n) if n >= super::FIRST_JULY => ("NOAA AIS replay · 2025-07-15", super::NOAA),
            Noaa(_) => ("NOAA AIS replay · 2025-01-15", super::NOAA),
        };
        let [west, south, east, north] = bounds;
        Self {
            place: Place::new(id, name, region, detail, url)
                .aliases(aliases)
                .coords((south + north) / 2., (west + east) / 2.),
            feed,
            west: west as f32,
            south: south as f32,
            east: east as f32,
            north: north as f32,
        }
    }

    pub fn contains(self, p: Fix) -> bool {
        (self.west..=self.east).contains(&p.lon) && (self.south..=self.north).contains(&p.lat)
    }
}

pub(crate) const fn places<const N: usize>(areas: &[Area]) -> [Place; N] {
    let mut result = [areas[0].place; N];
    let mut i = 0;
    while i < N {
        result[i] = areas[i].place;
        i += 1;
    }
    result
}

// Keep the first six sectors in their legacy order, including the two
// annual traffic rasters. Noaa(n) is a stable ID shared by the dated captures.
#[rustfmt::skip]
pub(crate) const SECTORS: &[Area] = &[
    Area::new("north-sea", "North Sea / Skagerrak", "Norway", "Oslofjord Kristiansand Stavanger", Kystverket, [-4., 53., 13., 61.]),
    Area::new("norwegian-coast", "Norwegian coast", "Norway", "Bergen Ålesund Trondheim", Kystverket, [2., 59.5, 16., 66.]),
    Area::new("far-north", "Norwegian far north", "Norway", "Arctic Narvik Tromso Tromsø", Kystverket, [8., 65.5, 33., 72.8]),
    Area::new("southern-california", "Southern California", "Pacific · US", "Long Beach Los Angeles San Diego", Noaa(0), [-120., 32., -116., 35.]),
    Area::new("new-york-bight", "New York Bight", "Atlantic · US", "New Jersey NYC Long Island", Noaa(1), [-75., 39.5, -71., 42.]),
    Area::new("gulf-finland", "Gulf of Finland", "Finland / Estonia", "Helsinki Tallinn Kotka Baltic", Fintraffic, [22., 58.8, 31., 61.]),
    Area::new("aland-sea", "Åland Sea", "Finland / Sweden", "Baltic Aland Mariehamn", Fintraffic, [18., 59.25, 21.5, 60.85]),
    Area::new("bothnian-sea", "Bothnian Sea", "Finland / Sweden", "Gulf of Bothnia Vaasa Rauma", Fintraffic, [17.5, 60.8, 23., 63.5]),
    Area::new("bothnian-bay", "Bothnian Bay", "Finland / Sweden", "Gulf of Bothnia Oulu Kemi", Fintraffic, [20., 63.35, 26., 66.]),
    Area::new("saimaa", "Lake Saimaa", "Finland", "Finnish Lakeland Savonlinna", Fintraffic, [27.5, 60.95, 30.2, 62.6]),
    Area::new("puget-sound", "Puget Sound / Juan de Fuca", "Pacific · US / Canada", "Seattle Tacoma Washington", Noaa(2), [-124.9, 47.1, -122.1, 49.]),
    Area::new("san-francisco", "San Francisco Bay", "Pacific · US", "Oakland California", Noaa(3), [-123.3, 37., -121.8, 38.3]),
    Area::new("columbia", "Lower Columbia River", "Pacific · US", "Portland Astoria Oregon Washington", Noaa(4), [-124.6, 45.3, -122., 46.5]),
    Area::new("texas-gulf", "Galveston / Sabine Pass", "Texas · US", "Houston Gulf of Mexico", Noaa(5), [-96., 28., -93., 30.1]),
    Area::new("mississippi", "Lower Mississippi River", "Louisiana · US", "New Orleans Baton Rouge delta", Noaa(6), [-91.5, 28., -88.3, 30.55]),
    Area::new("chesapeake", "Chesapeake Bay", "Atlantic · US", "Baltimore Norfolk Virginia Maryland", Noaa(7), [-77., 36.7, -75.4, 39.5]),
    Area::new("savannah", "Savannah / Charleston", "Atlantic · US", "Georgia South Carolina", Noaa(8), [-82., 31., -79., 33.]),
    Area::new("florida", "Florida Straits", "Atlantic · US", "Miami Fort Lauderdale", Noaa(9), [-81.5, 25., -79.8, 27.5]),
    Area::new("superior", "Lake Superior", "Great Lakes · US / Canada", "Duluth Minnesota Michigan Ontario", Noaa(10), [-92.5, 46.5, -84.5, 49.]),
    Area::new("oahu", "Oʻahu", "Hawaii · US", "Oahu Honolulu Pacific", Noaa(11), [-158.8, 20.8, -157.5, 21.7]),
    Area::new("puerto-rico", "Puerto Rico", "Caribbean · US", "San Juan", Noaa(12), [-68., 17.6, -65., 18.8]),
    Area::new("huron-erie", "Lakes Huron / Erie", "Great Lakes · US / Canada", "Michigan Ohio Ontario St Clair", Noaa(13), [-84.5, 41., -78.75, 46.5]),
    Area::new("delaware", "Delaware River / Bay", "Atlantic · US", "Philadelphia Wilmington New Jersey", Noaa(14), [-75.9, 38.5, -74.6, 40.1]),
    Area::new("boston", "Boston / Cape Cod", "Atlantic · US", "Massachusetts Bay", Noaa(15), [-71.5, 41.7, -69.6, 43.3]),
    Area::new("mobile", "Mobile Bay", "Alabama · US", "Gulf of Mexico", Noaa(16), [-88.6, 29.55, -87.3, 30.9]),
    Area::new("jacksonville", "Jacksonville", "Florida · US", "St Johns River", Noaa(17), [-82., 29.7, -80., 31.]),
    Area::new("corpus-christi", "Corpus Christi", "Texas · US", "Gulf of Mexico", Noaa(18), [-98., 26.8, -96., 28.3]),
    Area::new("michigan-summer", "Lake Michigan / July", "Great Lakes · US", "Chicago Green Bay summer Wisconsin", Noaa(19), [-88.25, 41.55, -84.7, 46.1]),
    Area::new("ontario-summer", "Lake Ontario / July", "US / Canada", "Great Lakes Toronto Rochester summer", Noaa(20), [-80., 43.1, -75.8, 44.3]),
    Area::new("mackinac-summer", "Mackinac / July", "Michigan · US", "Huron straits Mackinaw summer", Noaa(21), [-85.9, 45.3, -83.4, 46.48]),
    Area::new("detroit-summer", "Detroit River / July", "US / Canada", "Detroit St Clair Windsor summer", Noaa(22), [-83.38, 41.87, -82.3, 43.13]),
    Area::new("superior-summer", "Lake Superior / July", "Great Lakes · US / Canada", "Duluth Michigan Ontario summer", Noaa(23), [-92.5, 46.5, -84.5, 49.]),
    Area::new("erie-summer", "Lake Erie / July", "US / Canada", "Ohio Ontario Great Lakes", Noaa(24), [-83.6, 41.2, -78.8, 42.9]),
    Area::new("huron-summer", "Lake Huron / July", "US / Canada", "Saginaw Georgian Bay summer", Noaa(25), [-84.5, 43.1, -79.7, 46.5]),
    Area::new("canal-summer", "Calcasieu / July", "Louisiana · US", "Cameron Lake Charles Gulf of Mexico", Noaa(26), [-93.55, 29.4, -93.12, 30.3]),
    Area::new("anchor-summer", "Mississippi Sound / July", "Mississippi · US", "Pascagoula Gulfport", Noaa(27), [-89.6, 29.3, -88.45, 30.59]),
    Area::new("port-fourchon-summer", "Port Fourchon / July", "Louisiana · US", "Grand Isle offshore oil Gulf of Mexico", Noaa(28), [-91.5, 27.3, -89.95, 29.54]),
    Area::new("sabine-summer", "Sabine Pass / July", "Texas · US", "Port Arthur Beaumont summer Gulf of Mexico", Noaa(29), [-94.3, 29.12, -93.6, 30.15]),
    Area::new("tampa-summer", "Tampa Bay / July", "Florida · US", "Gulf of Mexico Tampa", Noaa(30), [-83.4, 27.1, -82.2, 28.]),
    Area::new("puerto-rico-summer", "Puerto Rico / July", "Caribbean · US", "San Juan summer", Noaa(31), [-67.6, 17.6, -65.2, 18.9]),
];

#[rustfmt::skip]
pub(crate) const BASINS: &[Area] = &[
    Area::new("finland", "Southern Finland", "Baltic · Finland", "Helsinki Hanko Turku Baltic", Fintraffic, [21., 59.6, 27.2, 60.55]),
    Area::new("helsinki", "Helsinki / Tallinn", "Finland / Estonia", "Gulf of Finland Baltic", Fintraffic, [24.39, 59.36, 25.54, 60.32]),
    Area::new("kotka", "Kotka / Hamina", "Finland", "Gulf of Finland Baltic", Fintraffic, [25.6, 59.69, 27.6, 60.62]),
    Area::new("hanko", "Hanko", "Finland", "Gulf of Finland Baltic", Fintraffic, [22.6, 59.4, 24.3, 60.2]),
    Area::new("turku", "Turku / Åland", "Finland", "Aland Mariehamn Archipelago Sea", Fintraffic, [19.3, 59.7, 22.9, 60.65]),
    Area::new("rauma", "Rauma / Pori", "Finland", "Bothnian Sea", Fintraffic, [20.3, 60.7, 21.9, 61.9]),
    Area::new("vaasa", "Vaasa / Kvarken", "Finland", "Bothnia", Fintraffic, [20., 62.6, 23.36, 63.97]),
    Area::new("oulu", "Oulu / Kemi", "Finland", "Bothnian Bay", Fintraffic, [23., 64.3, 25.7, 65.9]),
    Area::new("saimaa", "Lake Saimaa", "Finland", "Finnish Lakeland Savonlinna", Fintraffic, [27.5, 60.95, 30.2, 62.6]),
    Area::new("oslofjord", "Oslofjord", "Norway", "Oslo Drøbak", Kystverket, [10.2, 58.92, 11.2, 59.95]),
    Area::new("stavanger", "Stavanger", "Norway", "Rogaland", Kystverket, [5.1, 58.7, 6.3, 59.41]),
    Area::new("bergen", "Bergen", "Norway", "Vestland", Kystverket, [4.7, 60., 5.7, 60.8]),
    Area::new("alesund", "Ålesund", "Norway", "Alesund Sunnmore", Kystverket, [5.4, 62., 7.15, 62.8]),
    Area::new("trondheim", "Trondheim Fjord", "Norway", "Trondheimsfjord", Kystverket, [9.3, 63.32, 11.3, 63.95]),
    Area::new("lofoten", "Lofoten / Vestfjord", "Norway", "Narvik Bodo Bodø", Kystverket, [12.1, 67.2, 16.9, 68.65]),
    Area::new("tromso", "Tromsø", "Norway", "Tromso Arctic", Kystverket, [17.3, 69.18, 19.9, 70.16]),
];

/// Closed land/lake rings and open river centerlines share the same
/// fixed-point format and map projection as the vessel fixes.
pub(crate) fn chart<T>(
    data: &str,
    index: usize,
    rivers: bool,
    project: impl Fn(Fix) -> T,
) -> Vec<Vec<T>> {
    data.split('#')
        .nth(index + 1)
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.is_empty() && line.starts_with('>') == rivers)
        .map(|line| {
            line.trim_start_matches('>')
                .split_whitespace()
                .map(|pair| {
                    let (x, y) = pair.split_once(',').expect("chart coordinate");
                    project(Fix {
                        lon: x.parse::<f32>().expect("chart longitude") / 10000.,
                        lat: y.parse::<f32>().expect("chart latitude") / 10000.,
                    })
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charts_keep_land_and_centerlines_separate_on_crlf_checkouts() {
        let input = "#\r\n10000,20000\r\n#\r\n30000,40000\r\n>50000,60000\r\n";
        let points = |p: Fix| (p.lon, p.lat);
        assert_eq!(chart(input, 1, false, points), [vec![(3., 4.)]]);
        assert_eq!(chart(input, 1, true, points), [vec![(5., 6.)]]);
        assert!(chart(input, 0, true, points).is_empty());
    }
}
