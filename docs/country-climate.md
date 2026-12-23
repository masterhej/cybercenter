# Country Climate data

The [Country Climate viewer](global-atlas.md#read-a-monthly-record) contains a separate database adapted from **CRU-CY v4.10, Climatic Research Unit, University of East Anglia**. The [June 2026 release](https://crudata.uea.ac.uk/cru/data/hrg/cru_ts_4.10/) covers 1901–2025. Cite Harris, Osborn, Jones and Lister (2020), [Version 4 of the CRU TS Monthly High-Resolution Gridded Multivariate Climate Dataset](https://doi.org/10.1038/s41597-020-0453-3).

The original and adapted country databases are available under the [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Individual contents are available under the [Database Contents License 1.0](https://opendatacommons.org/licenses/dbcl/1-0/). Retain these notices with the country data. These terms apply to this independent database. Other products in Cybercenter have their own terms in [NOTICE](../NOTICE).

## What the records measure

The [source tables](https://crudata.uea.ac.uk/cru/data/hrg/cru_ts_4.10/crucy.2606161920.v4.10/countries/) report area-weighted land averages for 291 named areas. **All land** is the publisher’s separate aggregate. Several islands have independent series. A territory is never filled with a parent country's values. The release updates the [grid cells assigned to Malta and Italy](https://crudata.uea.ac.uk/cru/data/hrg/cru_ts_4.10/crucy.2606161920.v4.10/Read_Me_CRU_CY_Updated_Country_Definitions.txt). These are estimates from gridded data. Weather at an individual station will differ.

| Source column | Reading | Annual column |
| --- | --- | --- |
| `tmp` | Mean temperature in °C | Mean |
| `pre` | Precipitation in mm | Total |
| `wet` | Wet days | Total |
| `frs` | Ground frost days | Total |
| `tmn` | Mean daily minimum in °C | Mean |
| `tmx` | Mean daily maximum in °C | Mean |

The year view uses the published ANN column. Averaging or summing the rounded monthly numbers can give a different result. The calendar subtracts the 1991–2020 mean for the same month and area. A baseline requires all 30 observations. This calculation takes place in the viewer and leaves the stored reports unchanged.

## Obtain and read the database

The complete machine-readable extract consists of [climate.z](../src/providers/fixtures/atlas/climate.z) and [climate.inc](../src/providers/fixtures/atlas/climate.inc). The [conversion program](../tools/make_climate.py) is available with the source tree. Run `python3 tools/make_climate.py` with Python 3.10 or later and requests to reproduce the extract. It caches the original tables under `target/atlas-dev/cru`.

The conversion uses the publisher’s [country file format](https://crudata.uea.ac.uk/cru/data/hrg/cru_ts_4.10/crucy.2606161920.v4.10/Read_Me_CRU_CY.txt). It extracts ANN and JAN–DEC, drops the four seasonal fields, preserves the original precision of one decimal place and gives each area a stable ID and display name. The source filename remains searchable. Each area and field has a separate zlib stream in the order above. Offsets appear in `climate.inc`. The following Python example reads the first series from a checkout.

```python
from pathlib import Path
import struct
import zlib

data = Path("src/providers/fixtures/atlas/climate.z").read_bytes()
series = zlib.decompress(data)
for year, row in enumerate(struct.iter_unpack("<13H", series), 1901):
    annual, *months = [None if v == 65535 else (v - 1000) / 10 for v in row]
    print(year, annual, months)
```
