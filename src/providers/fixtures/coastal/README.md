# Coastal Signal and Wave Watch station demos

These are finite snapshots of public station products captured December 21,
2026. Times are UTC. They support offline demos for explicit catalog IDs.
Live requests use only the selected station. Neither panel is a navigation
or marine warning service.

## NOAA water levels

NOAA National Ocean Service, Center for Operational Oceanographic Products
and Services (CO-OPS). The 96 selected stations came from the [water level
directory](https://api.tidesandcurrents.noaa.gov/mdapi/prod/webapi/stations.json?type=waterlevels).
Each returned both six-minute observations and tide predictions in metres
relative to its own mean lower low water (MLLW). MLLW varies locally.
The stations include tidal rivers as well as open coasts.

Each station in `levels.json.zlib` has two arrays of integer millimetres,
with nulls for missing values. The 241 observation slots span Dec 20 08:00
through Dec 21 08:00 inclusive. The 361 predicted slots continue through
Dec 21 20:00. All returned water-level observations in this capture were
preliminary. Of 23,136 possible observations, 23,022 have values. The 34,656
predictions are astronomical tides. Observed minus predicted can have many
causes.

Use [CO-OPS Data API](https://api.tidesandcurrents.noaa.gov/api/prod/) with
these URL templates, replacing `ID` with a seven-digit station ID.

```text
https://api.tidesandcurrents.noaa.gov/api/prod/datagetter?station=ID&datum=MLLW&time_zone=gmt&units=metric&application=cybercenter&format=json&begin_date=20261220%2008:00&end_date=20261221%2008:00&product=water_level
https://api.tidesandcurrents.noaa.gov/api/prod/datagetter?station=ID&datum=MLLW&time_zone=gmt&units=metric&application=cybercenter&format=json&begin_date=20261220%2008:00&end_date=20261221%2020:00&product=predictions&interval=6
```

## Norway, including Svalbard

Credit the **Norwegian Mapping Authority, Hydrographic Service (Kartverket)**.
The [water level API](https://vannstand.kartverket.no/tideapi_en.html) and
[terms](https://kartverket.no/en/api-and-data/tides-and-water-level-data)
allow use under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The station list and observations are reformatted and abridged here.
Display values are in metres relative to each station's local **chart
datum (CD)**. A CD reading is not interchangeable with a NOAA MLLW reading.

The [station directory](https://vannstand.kartverket.no/tideapi.php?tide_request=stationlist&lang=en)
listed 33 permanent gauges. Each returned ten-minute water levels and
predictions. Use the station code without the app's `NO-` prefix. The
[communication protocol](https://vannstand.kartverket.no/API%20for%20water%20level%20and%20tides%20-%20communication%20protocol_revJune2025.pdf)
distinguishes direct station observations from estimates for arbitrary
positions. The app requests `stationdata`, sets the time zone to UTC with
no DST, checks each series' unit and datum, and reads timestamp offsets.

```text
https://vannstand.kartverket.no/tideapi.php?tide_request=stationdata&stationcode=CODE&fromtime=2026-12-20T08:00&totime=2026-12-21T20:00&datatype=all&refcode=cd&interval=10&dst=0&tzone=0&lang=en
```

`norway.json.zlib` stores integer millimetres, converted from centimetres.
It has 145 observation slots and 217 prediction slots per station over the
same UTC boundaries as NOAA. Only `obs` values in the observation series
count as readings and only `pre` values in the prediction series count as
astronomical tides. A prediction within Kaupanger's observation series at
02:00 UTC remains a gap. Recent observations are treated as preliminary.

## Queensland network, Australia

**Queensland Government, Coastal Data System**. [Near-real-time storm tide
data](https://www.data.qld.gov.au/dataset/coastal-data-system-near-real-time-storm-tide-data)
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The app
filters, converts, plots and calculates residuals from government data.
The [network glossary](https://www.qld.gov.au/environment/coasts-waterways/beach/storm/storm-glossary)
explains the **Lowest Astronomical Tide (LAT)** reference used by the
recorders and the local chart datum. The app reads metres and Unix seconds.
The [field notes](https://www.data.qld.gov.au/dataset/18049dc2-d12d-47f9-85a8-0e8d1b2c10d4/resource/0c954abb-c51b-4d21-a889-55f12b609fb7/download/cds-nrt-storm-tide-data-.txt)
describe measured levels, expected tides and residuals. The local date
column corresponds to AEST (UTC+10). The packed data use UTC.

`queensland.json.zlib` covers 51 sites. Each has 145 ten-minute samples
from Dec 20 08:00 to Dec 21 08:00 UTC, stored as integer millimetres.
The measured and predicted levels reproduce the supplied residual within
one millimetre. The source supplies a historical comparison only. Charts
end at the latest published slot and omit future high and low tides.
The gauge archive excludes six sites with no measurements for the
selected day and Karumba, whose rows were duplicated. Preserve the exact
site spelling after the app's `AU-` prefix, including case.

For live use the [station-filtered service](https://www.data.qld.gov.au/api/3/action/datastore_search?resource_id=7afe7233-fae0-4024-bc98-3a72f05675bd&filters=%7B%22Site%22%3A%22cairns%22%7D&sort=Seconds%20desc&limit=180)
returns at most 180 rows from one site. Missing `-99.000` values are
omitted. For archive preparation the [rolling CSV](https://apps.des.qld.gov.au/data-sets/storm-tides/tide-7dayopdata.csv)
provides the same series together with coordinates and residuals.
Recent observations are treated as preliminary. Source publication can
lag measurement, so use observation age to assess freshness.

## Waves

NOAA National Data Buoy Center (NDBC) and the station operators credited
in `sources.csv`. The [active station directory](https://www.ndbc.noaa.gov/activestations.xml)
gives the nominal locations and reporting partners, including lightships.
Each of 112 stations had usable height observations in its own
[5-day file](https://www.ndbc.noaa.gov/data/5day2/46026_5day.txt).
Replace 46026 with a five-digit ID.

`waves.json.zlib` holds the last valid significant wave height (WVHT,
metres) per UTC hour, dominant period (DPD, seconds) and incoming direction
at that period (MWD, degrees clockwise from true north) at the same instant.
The 24 hourly slots run from Dec 20 09 through Dec 21 08, cut at 08:00
exactly. Of the 2,598 observations, 250 lack DPD and 474 lack MWD.
Missing hours remain null. APD is an average period and cannot replace DPD.
See [NDBC definitions](https://www.ndbc.noaa.gov/faq/measdes.shtml).

## Reproduction and use

`sources.csv` lists raw filenames, credits and SHA-256 digests. Save the two
directories as `stations.json` and `activestations.xml`, each CO-OPS response
as `ID.water_level` or `ID.predictions`, and NDBC files as `ID_5day.txt`.
Under the same originals directory save the Kartverket station list as
`tides/stations.xml`, each station response as `tides/CODE.xml` and the
Queensland CSV as `tides/storm.csv`. Run from the project root using the
original saved downloads.

```sh
python3 tools/make_coastal_places.py /path/to/originals
```

Live files roll forward and provisional data may be revised. A later query
will not recreate the exact source bytes. Coordinates in the place lists
are nominal positions from those directories. Short display names have
been edited for clarity. Some offshore buoys lie hundreds of miles from
the named coast.

See [NOAA reuse guidance](https://www.noaa.gov/office-education/outreach-communication/faq),
[NOS public domain guidance](https://oceanservice.noaa.gov/about/faq.html)
and the license metadata for [NDBC standard meteorological observations](https://erddap.aoml.noaa.gov/hdb/erddap/info/NDBC_BUOY_1997_present/index.html)
allowing free use and redistribution, with no warranty for legal purposes.
Partner station credits are retained. No endorsement is implied.
