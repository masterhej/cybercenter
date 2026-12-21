# Soil Pulse Replay

[NOAA NCEI U.S. Climate Reference Network](https://www.ncei.noaa.gov/access/crn/products.html),
USCRN Hourly02 / CRNH0203. The archived UTC stamps are **hour ending**:
00:00 is the last hour of the preceding UTC day. The fixture uses
`P_CALC` (mm), `SOIL_MOISTURE_5/10/20/50/100` (m³ water per m³ soil),
and `SOIL_TEMP_5/10/20/50/100` (degrees Celsius), from the
[official column and missing-value definitions](https://www.ncei.noaa.gov/pub/data/uscrn/products/hourly02/README.txt).
The UI converts the moisture fraction to volume percent, not percent
saturation or water depth. The five sensors sample discrete depths.
The orbitable stack is a schematic, not a soil texture classification,
continuous moisture profile or estimate of infiltration speed.

| Record | Source | 96 UTC hours ending | Precipitation |
| --- | --- | --- | ---: |
| Durham 11 W, NC (03758) | [2018 station archive](https://www.ncei.noaa.gov/pub/data/uscrn/products/hourly02/2018/CRNH0203-2018-NC_Durham_11_W.txt) | 2018-09-14 01:00 to 2018-09-18 00:00 | 206.6 mm |
| Tucson 11 W, AZ (53131) | [2021 station archive](https://www.ncei.noaa.gov/pub/data/uscrn/products/hourly02/2021/CRNH0203-2021-AZ_Tucson_11_W.txt) | 2021-07-01 01:00 to 2021-07-05 00:00 | 55.4 mm |

The windows show specific events, not site climatologies. Durham shows
43.1 mm in the hour ending 2018-09-17 11:00 UTC; at that time, source
volumetric water is 40.5% at 5 cm and 47.7% at 100 cm. Tucson recorded
39.3 mm in the hour ending 2021-07-02 23:00 UTC, then 13.4 mm in the
hour ending 00:00. At those two readings, 5 cm moisture reads 9.4% and
23.7%; 10 cm reads 6.6% and 16.3%. Tucson has no supplied readings for
20–100 cm in either field in this window. Durham has 477/480 valid water
and 478/480 valid temperature cells. No gap is interpolated, including
in the selected-depth trace.

Save the two official files as durham.txt and tucson.txt. Run
`python export.py INPUT_DIRECTORY observations.bin`. Readings are signed
little-endian i16; each hour stores tenths of a millimetre precipitation,
five thousandths-of-fraction moisture values, and five tenths-of-degree
temperatures. -32768 encodes missing. The exact official input hashes:

```text
45ac6581d43d693503881de9bf6a51b06a80f7310706758b19dca35143471697  raw/durham.txt
8c333e6faf7594d2173ad62db4cc2767a5d2ec3b334c97df342102ed667a60a1  raw/tucson.txt
4ace9cbbb3d63c98d8bbcf909e626d98ee4cc2ab8c1e4e59eece88eeec665872  raw/FORMAT.txt
```
