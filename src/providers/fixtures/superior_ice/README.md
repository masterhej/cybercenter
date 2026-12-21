# Great Lakes ice replay

The archive pairs February 1–28 in 2014 and 2024. Lake Superior remains the default. The other Great Lakes and nearby Lake St. Clair have their own maps, daily records and five keyboard sites. Each opens on the highest **published lakewide percentage in the 28-day 2024 window**. The comparison excludes leap day. A winter maximum can occur outside this window.

| Lake | NOAA ID | Grid origin (column, row) | Width × height | Lake cells | February 2024 high in replay |
| --- | ---: | ---: | ---: | ---: | ---: |
| Superior | 1 | 10, 144 | 498 × 256 | 54,277 | Feb 19 · 12.0% |
| Michigan | 2 | 261, 410 | 223 × 402 | 33,502 | Feb 19 · 10.9% |
| Huron | 3 | 464, 392 | 332 × 304 | 35,387 | Feb 19 · 20.0% |
| Erie | 4 | 544, 687 | 304 × 144 | 13,930 | Feb 1 · 10.1% |
| Ontario | 5 | 774, 571 | 246 × 109 | 10,779 | Feb 19 · 2.3% |
| St. Clair | 6 | 579, 711 | 43 × 37 | 573 | Feb 1 · 48.05% |

## Sources and reuse

NOAA Great Lakes Environmental Research Laboratory (2020). [Daily Great Lakes Ice Concentration, 1973 Onward, Version 1](https://doi.org/10.7265/krkb-f591) (G10029). Boulder, Colorado, USA. National Snow and Ice Data Center. Subset above, accessed 2026-12-21 from [NOAA GLERL winter 2014](https://www.glerl.noaa.gov/data/ice/glicd.php?year=2014) and [winter 2024](https://www.glerl.noaa.gov/data/ice/glicd.php?year=2024). See the [archive record and citation requirement](https://nsidc.org/data/g10029/versions/1) and [NOAA@NSIDC access and reuse guidance](https://nsidc.org/data/data-programs/noaa-nsidc/about-noaansidc). Keep the citation with the data. This visualization is an independent adaptation of public NOAA data. No agency endorsement is implied.

[NOAA GLERL daily averages](https://www.glerl.noaa.gov/data/ice/) supply the five Great Lakes curves. [NOAA GLERL CoastWatch](https://coastwatch.glerl.noaa.gov/statistics/great-lakes-ice-concentration/) supplies St. Clair from the `St.Clr` column on days 32–59 of each calendar year. The published percentages remain separate from the chart cells and may differ from pixel averages. The [daily file guide](https://www.glerl.noaa.gov/data/ice/glicd/daily/README.txt) distinguishes missing observations from measured zeroes. Both series have all 28 daily readings for every lake here. Each mean weights these 28 days equally.

Every map shows ice concentration. The charts identify the U.S. National Ice Center as source for 55 dates and GLERL temporal interpolation for February 27, 2014. The interpolation symbol applies to that map only. A difference is the 2024 value minus the 2014 value at the same grid cell and February date, in percentage points. Land shading is schematic. Lake Michigan is displayed with north to the right to fit the paired maps. Ice thickness and navigability cannot be inferred from this replay.

## Reproduction

Download the linked files into one directory. SHA-256 values describe the exact inputs accessed on 2026-12-21. The daily tables can gain more years over time.

| Source file | SHA-256 |
| --- | --- |
| [coords.zip](https://www.glerl.noaa.gov/data/ice/glicd/grids/coords.zip) | `6308cbb358289e8255334a22c258f0ecbdd0b9dee46b53c3b64f20409e1a3531` |
| [grid2014.zip](https://www.glerl.noaa.gov/data/ice/glicd/grids/grid2014.zip) | `cf69b4d878bdc540d5b374a1fd9f0948f11fea52daae896a15df7a79bbca9a7a` |
| [grid2024.zip](https://www.glerl.noaa.gov/data/ice/glicd/grids/grid2024.zip) | `dfb05add9f04d05b559ee872ae921bea229692007c79bf84d153ab9273024126` |
| [sup.txt](https://www.glerl.noaa.gov/data/ice/glicd/daily/sup.txt) | `66eb8a76eb807f63d5856fb86c7d0065777611d474602ae2fddf49dc33c46143` |
| [mic.txt](https://www.glerl.noaa.gov/data/ice/glicd/daily/mic.txt) | `2952122c248f7dee6e6b71d7f7bbf2043ddee6608aff2021edb4e096be17d2f7` |
| [hur.txt](https://www.glerl.noaa.gov/data/ice/glicd/daily/hur.txt) | `eeeaf123a6520c5144a3760c0995ef2f89c4c42c1e18051ff1b101463fbec7a2` |
| [eri.txt](https://www.glerl.noaa.gov/data/ice/glicd/daily/eri.txt) | `cc61ab64940fdf962b77aed658381e2ada7d6b4c567ad50ec3b7f9ea22d2176a` |
| [ont.txt](https://www.glerl.noaa.gov/data/ice/glicd/daily/ont.txt) | `03a1072df82b133c43070c70cde694413efa32eec3aaaec948827b9d569b818b` |
| [g2013_2014_ice.dat](https://apps.glerl.noaa.gov/coastwatch/webdata/statistic/ice/dat/g2013_2014_ice.dat) | `5cf14e983d1c31853e3438559e8e44e4f7abcff73a873908eabdd9dc0a6f26d6` |
| [g2023_2024_ice.dat](https://apps.glerl.noaa.gov/coastwatch/webdata/statistic/ice/dat/g2023_2024_ice.dat) | `40fd88f58b26d375a50dfd6296a45f71300293832c143acb8d592e02ab65dd83` |

Run the generator from the repository root with Python 3 and its standard library.

```sh
python tools/make_superior_fixture.py DOWNLOAD_DIR src/providers/fixtures/superior_ice
```

The generator checks NOAA's 1024 × 1024 grid registration and extracts each lake's native mask in row-major order, with a small margin. Origins are zero-based. Latitude is constant across a row, longitude down a column. The generator checks both properties and retains all five decimal places on the two axes. It rejects missing or out-of-range lake concentrations. All 8,313,088 values in the selected water cells are within 0–100%.

Each lake's zlib stream begins with little-endian width and height (two unsigned 16-bit integers) and five zero-based site offsets in the crop (unsigned 32-bit integers). The mask follows with one original lake ID per cell, including land (zero) and adjacent lakes. The coordinate axes follow as signed 32-bit integers in hundred-thousandths of a degree, latitude then longitude. The remaining bytes contain the 28 charts for 2014 followed by 28 for 2024, one concentration byte per cell matching this lake's ID. The CSV stores the separately published percentages and the two map-source flags for each date and lake.
