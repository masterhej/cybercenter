# El Niño Thermal Replay data

Data provided by NOAA Physical Sciences Laboratory, Boulder, Colorado, from its distribution of NOAA NCEI [ERSSTv6](https://psl.noaa.gov/data/gridded/data.noaa.ersst.v6.html). Product catalog and source links: [PSL THREDDS](https://psl.noaa.gov/thredds/catalog/Datasets/noaa.ersst.v6/catalog.html). The display archives reconstructed monthly sea surface temperature, not individual sensor samples or a forecast.

Download the `sst` variable from the official monthly [NCSS grid endpoint](https://psl.noaa.gov/thredds/ncss/grid/Datasets/noaa.ersst.v6/sst.mnmean.nc/dataset.html), with north=28, south=-28, west=126, east=292, accept=netcdf. For each of 1997, 2015, 2023, request September 1 through March 1 of the subsequent year (ISO UTC) and name the result `YYYY-wide.nc`. Download [sst.mon.ltm.1991-2020.nc](https://psl.noaa.gov/thredds/fileServer/Datasets/noaa.ersst.v6/sst.mon.ltm.1991-2020.nc) as `climatology.nc`. The climatology file's time variable explicitly verifies `climo_period=1991/01/01 - 2020/12/31`; the generic global climatology attribute inherited from the parent dataset is not used.

Regenerate with `python tools/make_enso_fixture.py PATH_TO_DOWNLOADS src/providers/fixtures/enso_replay` (requires netCDF4 and numpy for exporter only). The four files contain seven frames each, September–March, row-major 29 latitude centers from +28° to -28° and 84 longitude centers from 126°E to 292°E, all 2° apart. Entries are little-endian signed hundredths of °C; i16 minimum is missing. No fill or resampling. The anomaly is the archived cell minus the same calendar month's 1991–2020 mean at that cell. Map colors cap at displayed palette endpoints, not the inspected values. Existing project coast outlines are shown for orientation over the native grid and are not a substitute for the source mask.

The regional value is an area-weighted **monthly** reconstruction anomaly for 5°S–5°N, 170°W–120°W. The weights include half-width cells on the longitude boundaries and spherical latitude bands; all selected regional cells exist. It uses a fixed reference with no tropical-mean subtraction or 3-month averaging; **not** NOAA's operational ONI/RONI. The chart joins successive monthly means only as a visual guide. The default selected point is 0°, 134°W (226°E).

Source bytes, downloaded Dec 20 2026 (SHA-256):
- 1997-wide.nc: 1bbf573d08974b6857db04c8d4cc9ddfd10a740c567df081dcfb0ca7c514582d
- 2015-wide.nc: 5f4620ca32c23bf01ffcc509b7d52448d573e134bb952b7c9d5f5bafaa05fe93
- 2023-wide.nc: 79fa98d53f84b5ab634860ba1b5d9e6c5129215c12dfc210b47e34779f498d45
- climatology.nc: 6fdb6f03d9b42fb7bd8dcf7e9e3f84079c2e66039b8bd0b2e2cb8eb21aea216e
