# USGS ground magnetometer arrays

The [U.S. Geological Survey Geomagnetism Program](https://www.usgs.gov/programs/geomagnetism/science/observatories)
operates these fourteen observatories. USGS-produced data are in the
[U.S. public domain](https://www.usgs.gov/faqs/are-usgs-reportspublications-copyrighted).
Credit the U.S. Geological Survey.

All captures use the [USGS Geomagnetism Data Web Service](https://geomag.usgs.gov/ws/docs)
with `elements=X,Y,Z`, `type=adjusted`, `sampling_period=60` and `format=json`.
The common window runs from May 10, 2024 at 19:00 through May 11 at 01:00 UTC,
inclusive. Each response includes 361 timestamps. X points north, Y east and
Z down. Raw field components are in nanotesla. The display subtracts the
first valid reading of each component to show deviations. Rates use
adjacent minutes and require both values. Vector magnitude requires all
three components.

The locator marks the first observatory in each group.

| Group | Station codes | Locations |
| --- | --- | --- |
| `western` (default) | CMO / BOU / TUC | College, Alaska / Boulder, Colorado / Tucson, Arizona |
| `alaska` | BRW / DED / SHU | Barrow / Deadhorse / Shumagin |
| `pacific-coast` | SIT / NEW / FRN | Sitka, Alaska / Newport, Washington / Fresno, California |
| `eastern` | FRD / BSL / SJG | Fredericksburg, Virginia / Stennis, Mississippi / San Juan, Puerto Rico |
| `pacific-islands` | SHU / HON / GUA | Shumagin, Alaska / Honolulu, Hawaii / Guam |

The default stations retain the original individual JSON files. The
`regional.json` bundle holds the other eleven responses, including every
timestamp and field value. The exporter removes volatile server response
metadata. [Honolulu's response](https://geomag.usgs.gov/ws/data/?id=HON&starttime=2024-05-10T19:00:00Z&endtime=2024-05-11T01:00:00Z&elements=X,Y,Z&sampling_period=60&type=adjusted&format=json)
contains nulls for all 361 timestamps on all three axes. The Pacific islands
demo therefore shows two stations and a gap for HON. Live requests still
include HON. Shumagin appears in two groups with identical observations.

[USGS documents the May 10 storm](https://www.usgs.gov/programs/geomagnetism/science/may-10-2024-magnetic-disturbance-peak-dst-351-nt)
as a G5 event. This classification describes the event as a whole. The
display measures local field changes in nT/min. It does not measure currents
in power lines or derive a storm classification from local observations.

To regenerate the additional stations, use Python 3 with the standard library.
Use `--cache DIRECTORY` to save and reuse `CODE.json` responses across runs.

```sh
python tools/make_magnetometer_fixture.py src/providers/fixtures/magnetometer/regional.json
```

The bundle generated from responses retrieved December 21, 2026 has SHA-256
`97b5c3475142be79f32195c717058731f15a7190b6d8acc0edd859ab80deb0bf`.
Adjusted observations may be revised by the source.
