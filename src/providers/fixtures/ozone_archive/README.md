# NASA Ozone Watch Antarctic archive

Source: NASA Goddard Space Flight Center, [2019 Ozone Watch](https://ozonewatch.gsfc.nasa.gov/meteorology/ozone_2019_MERRA2_SH.html)
and [2023 Ozone Watch](https://ozonewatch.gsfc.nasa.gov/meteorology/ozone_2023_MERRA2_SH.html).
The original browse plates are NASA's OMPS (Suomi-NPP) daily total-column
ozone maps with GEOS assimilated fill; they are not raw gridded retrievals.
The date labels identify UTC product days. Map colors remain the agency's
own browse coloring; the interactive widget does not infer numeric ozone
from the image. It plots the daily values directly from the separate NASA
text tables. Area is the region south of 40°S with total ozone under 220
Dobson units. The alternate trace is NASA's daily minimum total ozone.
Missing records are not represented as zero. Two seasons do not establish
a climate trend, and these data do not represent surface ozone or a UV index.

Reproduce with `/usr/bin/python3 tools/make_ozone_archive.py
src/providers/fixtures/ozone_archive` (Pillow required). `maps.bin` stores
NASA's ten maps from September 1, 10, and 21 and October 1 and 20, each
matched by day across 2019 and 2023 and re-encoded as 256-square JPEGs.
The bundle has magic `OZM1`, then ten little-endian u32 length-prefixed
JPEGs in day/year order, then 369 RGB entries sampled from the horizontal
axis of NASA's `ozone_legend_full.png`. The UI masks the white margin.
`daily.bin` has magic `OZT1`, then each year in order with 61 daily pairs
of little-endian i16 values, September 1–October 31. Each pair is hole area
in hundredths of a million square kilometers and total-column minimum in
tenths of a Dobson unit. -32768 represents unavailable values.

Credit NASA Ozone Watch / NASA Goddard Space Flight Center.
