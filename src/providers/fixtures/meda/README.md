# Jezero weather

[NASA Planetary Data System, Atmospheres Node](https://atmos.nmsu.edu/PDS/data/PDS4/Mars2020/mars2020_meda/)
distributes the Mars 2020 Perseverance Mars Environmental Dynamics Analyzer
(MEDA) products. `sources.csv` lists the eight input URLs and their SHA-256
digests. The selection covers sols 300, 310, 350 and 390.

`meda-lmst.csv` groups the derived pressure in Pa and five calibrated
local air temperatures in K independently by ten minutes of local mean
solar time. Each row retains the sensor, sample count and median.
The exporter drops blank or nonfinite values and applies broad bounds
of 200–1200 Pa and 140–350 K to exclude fill values. Display values use
the individual probes. Empty intervals stay blank. No wind series is bundled.

Download each CSV from `sources.csv` to `INPUT_DIR` under its original
filename, preserving case. Run from the repository root with

```sh
python3 tools/make_meda_fixture.py INPUT_DIR src/providers/fixtures/meda
```
