# Pacific Harbor Replay

The [NOAA NCEI Kamchatka event archive](https://www.ncei.noaa.gov/products/natural-hazards/tsunamis-earthquakes-volcanoes/tsunamis/recent-significant-events/kamchatka-jul-2025-tsunami-dart-summary)
lists 60 NOS CO-OPS coastal gauges. All 60 are included for **00:00–23:59 UTC on
July 30, 2025**. The [USGS reviewed origin](https://earthquake.usgs.gov/earthquakes/eventpage/at00t06p1k/origin)
of the M8.8 earthquake was July 29 at 23:24:52 UTC. Local calendar dates vary.
The separate offshore DART records use different sampling intervals and sensors.

## Reading the plots

Each view opens at the low of the station with the widest observed daily range.
The place coordinates identify that gauge. The default remains Kahului at
06:09 UTC. Press `F` to jump to the other extreme and `V` to cycle through
the day, the ranges and a two-hour detail. Where only one station was available,
the trace fills the chart. The text range chart there compares the day's low,
the current reading and the high.

The NOAA residual is observed water level minus NOAA's fitted tidal component,
in meters. The raw residuals include station-specific offsets. Martinez, for
example, spans −11.7477 to −11.5962 m. We make no assumption about the cause
of those offsets or about a common vertical datum.

Each centered trace subtracts its own station's fixed median of available
residuals from 00:00 to 03:59 UTC inclusive. This window can include the
disturbance itself. Its only purpose is to center the plots. It does not
correct an official datum, isolate a tsunami signal or estimate an undisturbed
tide. The readout shows the uncentered NOAA residual and reference separately.
The vertical chart scale and marker heights share one scale **within** a
view and can change between views. Use the numbers to compare places.

Of 86,400 possible station-minutes, 86,134 have values. The remaining 266 are
missing rows or NOAA fill values, including Kahului's 02:27 and 17:21.
No gaps are interpolated. The daily range is the highest available residual
minus the lowest in the selected day. Subtracting the median leaves that range
unchanged. Kahului's −1.9364 m at 06:09 and +1.5490 m at 06:26 span 3.4854 m.
Daily ranges cannot establish the cause of differences between harbors.
They are neither wave run-up nor inundation measurements. This historical
replay has no warning, forecast or navigational function.

## Views

The groups overlap where a station connects adjoining coasts. Each gauge
has one stored record. The short labels on the maps are local abbreviations.

| View ID | Gauges in chart order | Centered chart limit (±m) |
| --- | --- | ---: |
| `hawaii` | Nawiliwili, Honolulu, Kahului, Hilo | 2 |
| `oahu` | Pearl Harbor, Honolulu, Mokuoloe | 0.5 |
| `hawaii-island` | Kawaihae, Hilo | 2 |
| `midway` | Sand Island | 0.5 |
| `guam` | Apra Harbor, Pago Bay | 0.15 |
| `pago-pago` | Pago Pago | 0.75 |
| `kwajalein` | Kwajalein | 0.5 |
| `wake` | Wake Island | 0.3 |
| `socal` | San Diego, La Jolla, Los Angeles, Santa Monica | 0.5 |
| `central-california` | Santa Barbara, Port San Luis, Monterey, San Francisco | 1 |
| `sf-bay` | San Francisco, Redwood City, Alameda, Richmond | 0.5 |
| `san-pablo` | Richmond, Martinez, Port Chicago | 0.3 |
| `north-california` | Point Reyes, Arena Cove, North Spit, Crescent City | 1.5 |
| `oregon` | Port Orford, Charleston, South Beach, Garibaldi | 0.75 |
| `columbia` | Astoria, Cape Disappointment, Toke Point, Westport | 0.2 |
| `juan-de-fuca` | La Push, Neah Bay, Port Angeles, Port Townsend | 0.5 |
| `salish` | Tacoma, Port Townsend, Friday Harbor | 0.15 |
| `alexander` | Ketchikan, Port Alexander, Sitka, Elfin Cove | 0.2 |
| `yakutat` | Elfin Cove, Skagway, Yakutat | 0.25 |
| `kenai` | Cordova, Valdez, Seward, Seldovia | 0.2 |
| `kodiak` | Seldovia, Kodiak Island, Alitak | 0.25 |
| `alaska-peninsula` | Sand Point, King Cove | 0.3 |
| `andreanof` | Adak Island, Atka | 0.75 |

## Coordinates and relief

Station locations come from [CO-OPS metadata](https://api.tidesandcurrents.noaa.gov/mdapi/prod/webapi/stations.json?type=waterlevels).
Some coordinates on the event index differ from the gauge metadata, notably
Kahului's latitude. Each marker and its relief use the same geographic
bounds. The terrain is [NOAA NCEI ETOPO 2022 v1, 15 arc-second surface
elevation](https://doi.org/10.25921/fd45-gt74) from
[NOAA CoastWatch ERDDAP](https://coastwatch.pfeg.noaa.gov/erddap/griddap/ETOPO_2022_v1_15s.html).
The default Hawaiian Islands crop retains every tenth grid node in each
direction (134 × 83). Rendering visits every second retained node and
the edges. Other views sample 68 × 42 nodes at integer strides calculated
from gauge spacing, with longitude stride adjusted for latitude.
The terrain is vertically exaggerated. Small landforms can fall between
samples. The marker stems have a separate scale from the terrain.

## Reproduction

Run from this directory with Python 3.10+ and the standard library.
The generator downloads missing files and reuses files in the cache.
The application itself makes no requests.

```sh
python3 export_pacific_harbor.py /tmp/harbor-input /tmp/harbor-output
diff sources.sha256 /tmp/harbor-output/sources.sha256
cmp pacific.json.z /tmp/harbor-output/pacific.json.z
```

The [source checksums](sources.sha256) cover the December 21, 2026 freeze of
the station catalog, all 60 [station files](https://www.ngdc.noaa.gov/hazard/data/DART/20250729_kamchatka/c1615680_20250727to20250804_resid.txt)
and all 23 terrain queries. CO-OPS can update the station catalog independently
of the archived tide series. The code uses explicit date and time fields,
since several files omit entire days outside the replay window. It checks
the published residual against observation minus fit to within 0.0001 m.

`pacific.json.z` is zlib-compressed JSON. Each gauge has 1,440 signed integer
residuals in 0.0001 m units or `null`, a median in 0.00005 m units and the
earliest minute of each extreme. Each coast has gauge indices, chart limit
in meters, west/east/south/north node coordinates and rounded elevations in
meters ordered north to south, then west to east within a row.
The compressed file SHA-256 is
`cfac12226dd123c71a1a00b44321b97bee3180517e3a5f9e380caf65292aabc5`.
Compression bytes can differ among zlib versions.

## Attribution and use

NOAA NOS CO-OPS and NOAA National Centers for Environmental Information
provided the source observations and residuals. The US government material is
in the public domain under the [CO-OPS use notice](https://tidesandcurrents.noaa.gov/disclaimers.html).
The archive does not establish final quality assurance of each raw reading.
NOAA NCEI releases [ETOPO 2022 under CC0](https://www.ncei.noaa.gov/access/metadata/landing-page/bin/iso?id=gov.noaa.ngdc.mgg.dem%3Aetopo_2022).
The geographic groupings, display references and visualizations are this
project's own processing. NOAA does not endorse the replay.
