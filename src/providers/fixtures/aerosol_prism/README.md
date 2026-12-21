# Aerosol Prism archived observations

NASA AERONET Version 3 Direct Sun, quality-assured AOD Level 2.0,
all points. Public-domain data contributed by the International AERONET
Federation. The [data usage guidelines](https://aeronet.gsfc.nasa.gov/data_usage.html)
recommend consulting the principal investigators about reuse. The original
downloads include their contact information.

We thank the principal investigators and their staff for establishing
and maintaining these ten sites. The downloads credit the following teams.

| Site | Principal investigators |
|---|---|
| GSFC | Pawan Gupta, Elena Lind |
| Wallops | Pawan Gupta, Elena Lind |
| Cape_San_Juan | Olga Mayol-Bracero |
| Ilorin | Rachel T. Pinker |
| Kanpur | S. N. Tripathi, Pawan Gupta, Elena Lind |
| Beijing | Hong-Bin Chen, Philippe Goloub |
| Alta_Floresta | Paulo Artaxo, Pawan Gupta, Elena Lind |
| Tamanrasset_INM | Sidi Baika, Africa Barreto |
| Lille | Philippe Goloub |
| Fowlers_Gap | Ian Lau, David Barker |

## Read the instrument

The rack shows dimensionless aerosol optical depth (AOD) at nominal 440,
500, 675, 870 and 1020 nm. The receipt shows AERONET's dimensionless
440–870 nm Ångström exponent (AE), which describes the dependence of
optical depth on wavelength. Ratio mode divides each observed band by
the same sample's positive 500 nm value. An unavailable denominator
leaves all ratios blank. A source `-999` is blank per field. No other
negative values occur in these five bands in this capture.

All times are UTC. Each 14-hour window contains every Level 2.0 report
from one daylight session, including partial spectra. The compact CSV
keeps time of day and preserves chronological order. Beijing and Fowlers
Gap cross UTC midnight, so times earlier than the window start hour
belong to the next UTC date. The chart displays the exact reports with
no averaging or interpolation. A time click selects the nearest original
report within six minutes, or displays a gap.

The example at each site is the complete spectrum nearest a chosen AOD
at 500 nm. GSFC through Beijing use a target of 1.8 and a 0–3 vertical
scale. Alta Floresta through Fowlers Gap use a target of 0.4 and a 0–1
scale. Ratio mode uses 0–1.5 throughout. The fixed reference belongs to
another site in the same group and retains its own timestamp. Similar
500 nm optical depth can coincide with very different slopes. These
comparisons are illustrative. Observations need not be simultaneous.

The event labels at GSFC, Wallops and Cape San Juan use independent
regional context from [NASA GMAO on the June 2023 smoke](https://gmao.gsfc.nasa.gov/science-snapshots/exceptional-wildfire-smoke-across-canada-inundates-the-northeastern-united-states/)
and [NASA's June 2020 dust overview](https://ntrs.nasa.gov/api/citations/20240005059/downloads/Colarco%20UPR%20Dust%20Forecasting.pdf#page=11).
Column measurements alone cannot establish surface exposure, aerosol
mass, source or chemical composition.

## Reproduce

Save each linked response as `<site>.csv`. These are
[AERONET V3 Data Service](https://aeronet.gsfc.nasa.gov/print_web_data_help_v3.html)
requests with `AOD20=1&AVG=10&if_no_html=1`. The table gives the UTC start
of each 14-hour extraction, inclusive. The end is exclusive. Coordinates
come from the site latitude and longitude in the archived reports.
Provider reprocessing may change future downloads.

| Site and raw download | Start UTC | Rows | Original SHA-256 |
|---|---|---:|---|
| [GSFC](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=GSFC&year=2023&month=6&day=5&year2=2023&month2=6&day2=8&AOD20=1&AVG=10&if_no_html=1) | 2023-06-06T10:00 | 71 | `bd39d50dad3259183fe8191e25ca79e20f7ad105ef6999ea571b4f71f75f366d` |
| [Wallops](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Wallops&year=2023&month=6&day=5&year2=2023&month2=6&day2=8&AOD20=1&AVG=10&if_no_html=1) | 2023-06-06T10:00 | 105 | `ba721bc8b7d12e4b50b90a0b10237cae440d3bd06d3e14e062f0eddf5cd63a6e` |
| [Cape_San_Juan](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Cape_San_Juan&year=2020&month=6&day=20&year2=2020&month2=6&day2=26&AOD20=1&AVG=10&if_no_html=1) | 2020-06-22T10:00 | 77 | `b4a767a47941be8b2554bfc5563933362865295cbb0bf7d857d6ad03d7e56601` |
| [Ilorin](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Ilorin&year=2020&month=1&day=1&year2=2020&month2=1&day2=20&AOD20=1&AVG=10&if_no_html=1) | 2020-01-08T05:00 | 86 | `66d3308d4052682a3f6ca761bd0f3648aff1bb15466c066884c8384b14bd5d6c` |
| [Kanpur](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Kanpur&year=2022&month=11&day=1&year2=2022&month2=11&day2=12&AOD20=1&AVG=10&if_no_html=1) | 2022-11-05T00:00 | 105 | `d3121a0cc5f35690741c7ef5a95a3274327d4f6dbafc8a5d8ed5cb5e3ead0d32` |
| [Beijing](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Beijing&year=2019&month=3&day=1&year2=2019&month2=3&day2=14&AOD20=1&AVG=10&if_no_html=1) | 2019-03-01T22:00 | 48 | `1a2610533a68ca3f7a0fe178a802479416e7522324afab61935263a3063916a5` |
| [Alta_Floresta](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Alta_Floresta&year=2019&month=8&day=15&year2=2019&month2=8&day2=28&AOD20=1&AVG=10&if_no_html=1) | 2019-08-28T09:00 | 42 | `899e2ce731862653adfd644cba33ed847d0d4c6ab21ac7af68070de5fabc258e` |
| [Tamanrasset_INM](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Tamanrasset_INM&year=2020&month=6&day=12&year2=2020&month2=6&day2=26&AOD20=1&AVG=10&if_no_html=1) | 2020-06-16T04:00 | 65 | `42916bd3ddd4f03805bae4bf97cb2f69a256426d9c551443c5a0800727a5a062` |
| [Lille](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Lille&year=2022&month=3&day=12&year2=2022&month2=3&day2=24&AOD20=1&AVG=10&if_no_html=1) | 2022-03-22T05:00 | 80 | `ac7e7de2db3972903aa5de772d3843d08ab0b8afea9de630035648ed1db09da2` |
| [Fowlers_Gap](https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Fowlers_Gap&year=2019&month=12&day=16&year2=2019&month2=12&day2=30&AOD20=1&AVG=10&if_no_html=1) | 2019-12-17T20:00 | 77 | `c9e7ce17f3a1656adec51a46602c796165fe201bf883ba8e618f0d2dc0cf1f1d` |

```sh
python tools/make_aerosol_prism_fixture.py RAW_CSV_DIRECTORY src/providers/fixtures/aerosol_prism/direct-sun.csv
```
