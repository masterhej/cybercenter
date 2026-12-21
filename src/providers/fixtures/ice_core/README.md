# EPICA Dome C sample archive

5,800 matched sample bags from two public NOAA World Data Service for
Paleoclimatology archives, accessed 2026-12-20 UTC. Exact download URLs and
SHA-256 checksums for the original text files are in `sources.csv`.

- Jouzel et al., measured deuterium (δD, ‰ relative to SMOW) and
  reconstructed local temperature anomaly (°C versus the average of
  the last 1,000 years of the record). See [NOAA 6080](https://doi.org/10.25921/8t7e-z147)
  and [Science 2007](https://doi.org/10.1126/science.1141038).
- Parrenin et al., EDC3 ice age model, and Loulergue et al., EDC3 air
  age (scenario 4 firn densification model). See [NOAA 6081](https://doi.org/10.25921/stvw-0679)
  and [Climate of the Past 2007](https://doi.org/10.5194/cp-3-485-2007).

Samples were joined only when bag number, physical top depth, and EDC3 ice
age agreed exactly. Ice and air ages are in years before 1950. The clock
offset is modeled ice age minus modeled air age at the **same physical
sample**, not a lag between climate variables. Ice accumulates before the
air is sealed into bubbles. EDC3 age uncertainties are substantial; treating
the displayed original precision as accuracy would be a mistake. The
mid-core age difference at bag 1059 (top depth 581.90 m) is 4,670.375
modeled years, the largest in this file. The deepest listed sample starts at
3,189.45 m and has modeled ice age 801,662 years BP, not the total borehole
depth. Temperature is a local reconstruction, not a global or instrumental
temperature record.

The source's fixed-width blank isotope field must be preserved. For bag 170,
δD is blank but the temperature estimate is +0.20 °C. There are 15 missing
isotope values, 12 missing temperature estimates, and 180 missing air ages.
No value is extrapolated or borrowed from a different bag.

Rebuild using the two exact files named in `sources.csv`:

```sh
python tools/make_ice_core_fixture.py path/to/raw src/providers/fixtures/ice_core
```
