# Great Lakes storm replay

Compare the same [December 2022 winter storm](https://www.weather.gov/dtx/December-22-25-2022-Winter-Storm)
on five lakes. Each replay contains four US gauges from NOAA National Ocean Service,
Center for Operational Oceanographic Products and Services (CO-OPS). All use the
same 960 six-minute UTC times from December 22 at 00:00 through December 25 at 23:54.
The default Lake Erie data remain at the root of this directory. Each other lake
has its own folder. The links below give the request URLs and SHA-256 hashes of
the original responses.

## Reading the replay

The **Peak gap** action finds the largest signed difference for the named pair
among simultaneous, eligible water levels in this four-day window. The pair
remains fixed when you select another gauge. The four stations show different
parts of the US shore where observations are available. The first and fourth
stations define a comparison from west to east, sometimes across a bay or
along one shore. A difference between two particular gauges does not describe
the slope of the whole lake.

| Archive | Fourth minus first | Largest gap | December 2022 UTC | Eligible pairs |
| --- | --- | ---: | --- | ---: |
| [Erie](sources.csv) | Buffalo minus Toledo | +5.085 m | 23 at 21:00 | 942 |
| [Superior](superior/sources.csv) | Point Iroquois minus Duluth | +0.598 m | 24 at 18:00 | 960 |
| [Michigan](michigan/sources.csv) | Holland minus Green Bay East | +0.539 m | 24 at 07:24 | 960 |
| [Huron](huron/sources.csv) | Harbor Beach minus Mackinaw City | +0.308 m | 25 at 10:54 | 959 |
| [Ontario](ontario/sources.csv) | Cape Vincent minus Olcott | +0.788 m | 23 at 17:48 | 958 |

For example, on December 23 at 21:00 UTC, Buffalo recorded 176.269 m and Toledo
recorded 171.184 m. Subtracting their separate highs and lows would give a
different result. NOAA identifies a seiche and cold front at
[Buffalo](https://tidesandcurrents.noaa.gov/inundationdb/inundation.html?id=9063020).
The replay makes no claim that a single mechanism explains every level change.

Each column and its matching trace use the labeled level range for that lake.
These are elevations relative to [IGLD 1985](https://tidesandcurrents.noaa.gov/gldatums.html).
The lower edge of a chart is a plotting limit. It is neither water depth nor
local chart datum. The map uses an equirectangular projection at each lake's
central latitude and includes the polygon's island rings. Michigan rotates
clockwise to fit the panel. The north arrow and wind arrows follow the map.

## Coverage and quality

| Station metadata | Gauge order | Missing level counts | Missing wind counts |
| --- | --- | --- | --- |
| [Erie](stations.csv) | Toledo, Cleveland, Fairport, Buffalo | 6, 0, 0, 12 | 0, 0, 0, 27 |
| [Superior](superior/stations.csv) | Duluth, Grand Marais, Marquette C.G., Point Iroquois | 0, 0, 0, 0 | 0, 960, 0, 0 |
| [Michigan](michigan/stations.csv) | Green Bay East, Calumet Harbor, Port Inland, Holland | 0, 0, 0, 0 | 0, 0, 0, 1 |
| [Huron](huron/stations.csv) | Mackinaw City, De Tour Village, Alpena, Harbor Beach | 0, 0, 0, 1 | 0, 0, 0, 1 |
| [Ontario](ontario/stations.csv) | Olcott, Rochester, Oswego, Cape Vincent | 1, 0, 0, 1 | 960, 960, 0, 960 |

- The [CO-OPS API](https://api.tidesandcurrents.noaa.gov/api/prod/) supplies metric water levels and wind.
  Only verified, uninferred levels with all four flags zero and a numeric value are retained.
- Wind speed and gust are in m/s. Direction is **from** true north in degrees
  clockwise. Arrows point downwind and use speed. The chart shows gusts.
  All three fields must be present with both wind flags zero. See the
  [CO-OPS flag definitions](https://api.tidesandcurrents.noaa.gov/api/dev/responseHelp.html).
- NOAA returned an explicit no-data message for wind at Grand Marais, Olcott,
  Rochester and Cape Vincent. Ontario opens at Oswego, the only wind series
  available there. All gauges retain their independent level observations.
  Empty fields remain empty. No interpolation, substitution or extrapolation.
- A place's coordinates identify the initially selected gauge. The three-letter
  labels are local display abbreviations. The station tables retain NOAA IDs.

## Sources and rebuilding

NOAA describes [public-domain reuse and limitations](https://tidesandcurrents.noaa.gov/disclaimers.html).
This is a filtered replay for exploration. NOAA has not endorsed it. Do not use it for
navigation or forecasts. Shorelines are the [public-domain](https://www.naturalearthdata.com/about/terms-of-use/)
[Natural Earth 1:10m lakes polygons, v5.1.2](https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/ne_10m_lakes.geojson).

Run with Python 3.9+ from the project root. The generator needs only the standard library.

```sh
python3 tools/make_erie_fixture.py --download target/erie-raw src/providers/fixtures/erie
```

The downloader skips existing files. Leave out `--download` to use the saved
responses offline. Files are named `STATION.csv`, `wind_STATION.csv`,
`meta_STATION.json`, and `ne_lakes.json`. Pass `--lake Erie` (or another lake
name) to rebuild a single archive. To check for upstream revisions, use fresh
raw and output directories and compare the manifests and CSVs with this snapshot.
