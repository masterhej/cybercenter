# Ocean Cargo Radar and Harbor Basin

[The region table](../../ocean_ais/regions.rs) holds the stable place IDs,
display names, source and west/south/east/north extent of every chart.
Picker coordinates indicate the chart center. Each position is a reported
AIS fix. Coverage varies, vessel metadata can be wrong or stale, and absence
of a fix says nothing about waterway conditions. These displays are unsuitable
for navigation, safety decisions or enforcement.

## Regional feeds

| Provider | Cargo sectors | Harbor basins |
| --- | --- | --- |
| [Kystverket](https://www.kystverket.no/en/sea-transport-and-ports/ais/access-to-ais-data/) | North Sea / Skagerrak, Norwegian coast, Norwegian far north | Oslofjord, Stavanger, Bergen, Ålesund, Trondheim Fjord, Lofoten / Vestfjord, Tromsø |
| [Fintraffic / digitraffic.fi](https://www.digitraffic.fi/en/marine-traffic/) | Gulf of Finland, Åland Sea, Bothnian Sea, Bothnian Bay, Lake Saimaa | Southern Finland, Helsinki / Tallinn, Kotka / Hamina, Hanko, Turku / Åland, Rauma / Pori, Vaasa / Kvarken, Oulu / Kemi, Lake Saimaa |

Widgets reuse a regional download for up to 40 seconds, including failed
attempts. The receiver filter uses the original timestamps, with 12 minutes
of history and at most 60 seconds of clock skew into the future. Only the
latest qualified fix per MMSI enters a roster. Ocean Cargo Radar includes
cargo and tanker ship types 70–89. Local harbor charts add passenger types
60–69 and display up to 16 most recent vessels. The original Southern Finland
overview continues to accept other classes and unclassified vessels. The
quay examples appear only in the original unconfigured demo. Selecting
Southern Finland explicitly loads recorded AIS just like any other basin.
Recorded timelines indicate the absence of berth data.

### Norway

The Norwegian Coastal Administration (Kystverket) provides
[open AIS](https://www.kystverket.no/en/sea-transport-and-ports/ais/access-to-ais-data/)
under the Norwegian Licence for Open Government Data (NLOD).
The [Kystdatahuset GeoJSON service](https://kystdatahuset.kystverket.no/ws/api/ais/realtime/geojson)
supplies recent tracks. Its timestamp belongs to the latest report.
Intermediate coordinates have no independent times.

- `kystverket-cargo.json` preserves the original 30-vessel sample from
  December 19, 2026 at 09:31:30 UTC with up to 64 positions per vessel.
  SHA-256 of the original response was `ba19600a9320ccb8bac701e1be999da87d8db759698935c872cbb21339625efc`.
- `harbor-capture.json` is a filtered subset of a December 21, 2026 download.
  It keeps 600 regional track records with the last two coordinates and
  selected properties. The export sets its archive clock to the latest retained
  report at 09:01:14 UTC. Norway's basin view uses only the last coordinate
  and omits destinations. The same freshness and region rules apply at playback.

### Finland

Source © Fintraffic / [digitraffic.fi](https://www.digitraffic.fi/en/marine-traffic/),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
See [terms of service](https://www.digitraffic.fi/en/terms-of-service/)
and [Class A AIS messages](https://www.digitraffic.fi/en/marine-traffic/ais/).
The reduced `baltic-capture.json` joins two position collections to selected
metadata by MMSI, retaining 483 passenger, cargo and tanker records per
collection across the combined chart bounds. Their reported collection times
are December 21, 2026 at 09:00:03 and 09:01:14 UTC. Captures omit destinations.
Live Harbor Basin can show a sanitized AIS destination from metadata at most
24 hours old. Ocean Cargo Radar builds live trails only from observations in
the current session, capped at 32 fixes or 30 minutes per vessel. Gaps over
five minutes break a trail. No extrapolated positions are inserted.

## US historical replays

NOAA Office for Coastal Management (2025), AIS Vessel Broadcast Points,
[Marine Cadastre](https://coast.noaa.gov/accessais/), from US Coast Guard
NAIS. The underlying US Government material is in the public domain in
the United States. See the [NOAA AIS FAQ, appropriate use](https://coast.noaa.gov/data/marinecadastre/ais/faq.pdf#page=10).
This derived sample is for historical visualization. It is not a current
vessel inventory or a complete survey.

The 19 January sectors cover Southern California, New York Bight, Puget Sound /
Juan de Fuca, San Francisco Bay, the lower Columbia, Galveston / Sabine Pass,
the lower Mississippi, Chesapeake Bay, Savannah / Charleston, Florida Straits,
Lake Superior, Oʻahu, Puerto Rico, Lakes Huron / Erie, Delaware River / Bay,
Boston / Cape Cod, Mobile Bay, Jacksonville and Corpus Christi.

`noaa-20250115.json` contains 2,122 fixes for 186 vessels between 00:00 and
00:20 UTC on January 15, 2025. The exporter uses bytes 0–2,999,999 of the
[bulk archive](https://noaaocm.blob.core.windows.net/ais/csv2/csv2025/index.html)
and discards the incomplete last line. It selects cargo and tanker rows
with valid course and speed, at least six distinct report times and a
report at or after minute 17. Each sector keeps at most 14 tracks, favoring
more underway reports and longer series. A minute displays only reports
already received within three minutes. An empty first minute is possible.
A gap over three minutes breaks a trail. The sample favors motion and cannot
estimate class shares, counts or traffic density.

The 13 sectors in `noaa-20250715.json` use the same filters for 15 July 2025. The sample contains 1,806 fixes across 146 regional tracks for 132 distinct MMSIs. A vessel can appear in overlapping sectors. The summer charts cover all five Great Lakes, Mackinac, Detroit River, Calcasieu, Mississippi Sound, Port Fourchon, Sabine Pass, Tampa Bay and Puerto Rico. The January IDs are unchanged. July uses bytes 0–7,999,999 of the source file, SHA-256 `49de0b346bea494912a0d345ab4fe1365de094cba4fa53b920f535214b1650c2`.

## Reproduction

Run these commands from the repository root with Python 3, the `zstd` CLI,
PyShp and Shapely. Geometry generation was checked with PyShp 3.2.0,
Shapely 2.2.0 and GEOS 3.14.1. The NOAA prefix and Natural Earth archives
are SHA-256 pinned by the exporters.

```sh
mkdir -p target/ais
curl -fsS --range 0-2999999 https://noaaocm.blob.core.windows.net/ais/csv2/csv2025/ais-2025-01-15.csv.zst -o target/ais/noaa.zst
curl -fsS --range 0-7999999 https://noaaocm.blob.core.windows.net/ais/csv2/csv2025/ais-2025-07-15.csv.zst -o target/ais/july.zst
python tools/make_shipping_ais.py target/ais --only noaa
python tools/make_shipping_ais.py target/ais --only july
for layer in land lakes rivers_lake_centerlines
do
  curl -fsS "https://naturalearth.s3.amazonaws.com/10m_physical/ne_10m_${layer}.zip" -o "target/ais/ne_10m_${layer}.zip"
done
python tools/make_shipping_charts.py target/ais
```

The charts use [Natural Earth public-domain vectors](https://www.naturalearthdata.com/about/terms-of-use/)
at 1:10 million, with land v5.1.1, lakes v5.0.0 and river centerlines v5.0.0.
The exporter clips land, subtracts lake polygons and simplifies the shapes.
Narrow waters, docks and islands can be displaced or omitted at this scale.
It stores longitude/latitude pairs in ten-thousandths of a degree, one
ring per line and one `#` section per chart. A leading `>` marks an open
river centerline. Harbor charts add plotting margins around the selection.

Live endpoints change. The following commands demonstrate a fresh capture.
Use the original inputs listed below to reproduce the pinned observations
exactly. The commands intentionally replace the corresponding sample files.

```sh
url=https://meri.digitraffic.fi/api/ais/v1
curl -fsS --compressed -H 'Digitraffic-User: Cybercenter/1.16.0' "$url/locations" -o target/ais/first.json
curl -fsS --compressed -H 'Digitraffic-User: Cybercenter/1.16.0' "$url/vessels" -o target/ais/vessels.json
curl -fsS --compressed https://kystdatahuset.kystverket.no/ws/api/ais/realtime/geojson -o target/ais/kyst.json
sleep 90
curl -fsS --compressed -H 'Digitraffic-User: Cybercenter/1.16.0' "$url/locations" -o target/ais/second.json
python tools/make_shipping_ais.py target/ais --only fintraffic
python tools/make_shipping_ais.py target/ais --only norway
```

| Raw input | SHA-256 before reduction |
| --- | --- |
| `first.json` | `c95cc0c9d6519c1ad917bff70a402e4286708ca811f05663cc4803e449821262` |
| `vessels.json` | `137e85255b984b868a8862124b9d97646a55fd6519318d59a79a9d3874063d2f` |
| `second.json` | `3433f77256f4590949908517c98af01b2529c470b89f2f74df0b234f1436d844` |
| `kyst.json` | `34009af0aab7e037c6379cfd868ac67091bccf8d27c555e531707c5193997ef5` |
| `noaa.zst` | `76815b78c15d7d74965ff688b32aa4abc9fba780f8e2b810fc130a8a574878a6` |

## Annual transit layer

`ocean-lanes.bin` is a reduced **all-vessel** historical observation product,
from NOAA Office for Coastal Management, BOEM and USCG:
[AIS Vessel Transit Counts 2023](https://www.fisheries.noaa.gov/inport/item/73063)
and [AIS Vessel Transit Counts 2024](https://www.fisheries.noaa.gov/inport/item/75938).
A source count records how often a reconstructed AIS track crosses, starts,
or ends in a 100 m projected cell. It is not a unique vessel count. Each color
bin keeps the maximum valid source-cell count in the bin, not a bin-wide sum.
The source cells attaining the peak may differ between years. No valid source
cell means missing, not a measured zero; coverage and recording can change.

This existing two-region layer was generated from bounded GDAL and NumPy
windows in the original NOAA cloud-optimized GeoTIFFs. Only Southern
California and New York Bight have this layer.
The output starts with `AIS1`, four little-endian u16 fields (width, height,
number of years, number of coasts), then little-endian u32 counts in
year/coast/row/column order; 0 is no valid source cell. Because NOAA's
[map service](https://coast.noaa.gov/arcgismc/rest/services/marinecadastre/AISVesselTransitCounts2023/MapServer)
declares 3857, the exporter uses spherical Web Mercator rather than inferring
an ellipsoidal Mercator from the legacy GeoTIFF metadata.
