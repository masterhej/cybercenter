# Lake Erie storm replay inputs

NOAA National Ocean Service, Center for Operational Oceanographic Products and
Services (CO-OPS). Water level and wind at Toledo (9063085), Cleveland (9063063),
Fairport (9063053), and Buffalo (9063020), 2022-12-22 00:00 to 2022-12-25 23:54
UTC, on the native six-minute grid. Exact source URLs and original response
SHA-256 hashes are in `sources.csv`.

Water levels are metres relative to IGLD 1985, **not** depth or elevation above
local low water. The selection retains only verified, uninferred levels with
zero flags and numeric values; it leaves 6 Toledo and 12 Buffalo times missing.
Wind is speed and gust in m/s, and direction **from** in degrees true. All
three wind fields must be present and both flags zero; 27 Buffalo times are
missing. Wind and water masks are independent. Blanks are never replaced
with zero, extrapolation, or interpolation. Original numeric precision and
timestamps are retained. The data reflect individual gauge measurements, not
a continuous lake surface, navigational guidance, forecast, or attribution
of the measured slope to any one mechanism.

At 21:00 UTC December 23, both endpoints reported an eligible observation:
Buffalo 176.269 m IGLD and Toledo 171.184 m IGLD, a difference of +5.085 m.
That is the largest simultaneous Buffalo-minus-Toledo difference in this
selected four-day record, not the difference of the stations' separate peaks.
NOAA separately labels the December 23 Buffalo event a seiche and cold front
passage. Cite NOAA CO-OPS; no agency endorsement is implied.

- [NOAA Buffalo inundation history](https://tidesandcurrents.noaa.gov/inundationdb/inundation.html?id=9063020)
- [CO-OPS data API](https://api.tidesandcurrents.noaa.gov/api/prod/)
- [CO-OPS response flags](https://api.tidesandcurrents.noaa.gov/api/dev/responseHelp.html)
- [NOAA Great Lakes datums](https://www.tidesandcurrents.noaa.gov/gldatums.html)

Download the URLs listed in `sources.csv` as `STATION.csv`
for water level, `wind_STATION.csv` for wind, `meta_STATION.json` for metadata,
and `ne_lakes.json` for the public-domain Natural Earth 1:10m shoreline. Then run:

```sh
python tools/make_erie_fixture.py path/to/raw src/providers/fixtures/erie
```
