# Polar ice cores

## EPICA Dome C sample archive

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
sample**. Ice accumulates before the air is sealed into bubbles. EDC3 age
uncertainties are substantial. The displayed digits describe the source
precision. The
mid-core age difference at bag 1059 (top depth 581.90 m) is 4,670.375
modeled years, the largest in this file. The deepest listed sample starts at
3,189.45 m and has modeled ice age 801,662 years BP. The borehole extends
further. Temperature is a local reconstruction.

The source's fixed-width blank isotope field must be preserved. For bag 170,
δD is blank but the temperature estimate is +0.20 °C. There are 15 missing
isotope values, 12 missing temperature estimates, and 180 missing air ages.
No value is extrapolated or borrowed from a different bag.

Rebuild using the two exact files named in `sources.csv`:

```sh
python tools/make_ice_core_fixture.py path/to/raw src/providers/fixtures/ice_core
```

## Additional cores

All four records come from the [NOAA World Data Service for Paleoclimatology](https://www.ncei.noaa.gov/products/paleoclimatology/contributing-data), accessed 2026-12-21 UTC. NOAA makes the archive freely available. Retain the following data and publication credits. The listed sample depths delimit the extracted records. The age gap measures modeled ice age minus modeled gas age at a shared depth. Ages use years before 1950. Negative values describe dates after 1950.

| Core | Model | Depth range, m | Rows | Missing gas ages | Largest gap, yr | Depth at that gap, m |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Vostok, Antarctica | GT4 | 0–3,310 | 3,311 | 98 | 6,757 | 497 |
| Talos Dome, Antarctica | AICC2012 | 0–1,438 | 1,439 | 71 | 1,512 | 875 |
| EPICA Dronning Maud Land, Antarctica | AICC2012 | 18–2,416 | 1,564 | 4 | 1,700 | 2,395 |
| NorthGRIP, Greenland | AICC2012 | 8–3,082 | 3,075 | 14 | 1,196.6 | 2,484 |

**Vostok.** Petit, J.-R., et al. (2001-11-01), [NOAA/WDS Paleoclimatology — Vostok isotope and gas data and temperature reconstruction](https://doi.org/10.25921/kcry-ae86), GT4 timescale and deuterium tables, [NOAA study 2453](https://www.ncei.noaa.gov/access/paleo-search/study/2453). See [Petit et al., Nature (1999)](https://doi.org/10.1038/20859) and the [Barnola et al. (1991) air dating model](https://doi.org/10.3402/tellusb.v43i2.15249). The two tables agree on depth and modeled ice age at all 3,311 rows. The source combines several adjacent cores and interpolates deuterium to one-metre intervals. The first eight rows use −438‰. Local temperature changes above the inversion are reconstructed against the study’s recent mean. The isotope interpolation and temperature reference differ from Dome C.

**Talos Dome, Dronning Maud Land and NorthGRIP.** Bazin, L., et al. (2013-09-16), [NOAA/WDS Paleoclimatology — AICC2012 800KYr Antarctic Ice Core Chronology](https://doi.org/10.25921/msps-9989), TALDICE, EDML and NGRIP depth, ice age, gas age, accumulation and thinning tables, [NOAA study 15076](https://www.ncei.noaa.gov/access/paleo-search/study/15076). See [Bazin et al., Climate of the Past (2013)](https://doi.org/10.5194/cp-9-1715-2013) and [Veres et al., Climate of the Past (2013)](https://doi.org/10.5194/cp-9-1733-2013). These sites show the source’s modeled accumulation in millimetres of ice equivalent per year and dimensionless thinning function. Values slightly above one are retained. The original files report age uncertainties and lock-in depth, which the viewer omits. These estimates have appreciable uncertainties. The EDML depth increments vary, so the cylinder and linked charts use actual depth to locate each sample.

### Rebuilding the four added profiles

Download the five files listed in [polar_sources.csv](polar_sources.csv) to a single directory. The manifest includes SHA-256 checksums. Python 3.10 or newer with the standard library is sufficient.

```sh
python tools/make_polar_cores.py INPUT_DIR src/providers/fixtures/ice_core
```

Each zlib archive holds five columns of little-endian signed 32-bit first differences starting at zero. Columns contain depth in centimetres, ice and gas ages in hundredths of a year, then the two site-specific fields. Vostok stores temperature in hundredths of a degree Celsius and deuterium in hundredths of a per mille relative to SMOW. AICC2012 stores accumulation in ten-thousandths of a metre per year and thinning in ten-thousandths. The encoded missing gas age is −100,000,000. All other values round-trip to the source’s decimal precision. The plotted sample number counts rows from one. The upper window ends near 835 m and the deep window covers roughly the deepest quarter.
