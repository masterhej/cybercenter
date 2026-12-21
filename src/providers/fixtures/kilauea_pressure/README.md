# Volcano pressure replay

The default is the 2018 Kilauea summit and Fissure 8 pair. Each selection
compares two infrasound sensors recorded simultaneously. Place coordinates
identify the midpoint between the channel locations in StationXML. They
do not locate a vent or an acoustic source.

| Place | Date and recording interval (UTC, end exclusive) | Channels and native rates | Independent reference or approximate report |
|---|---|---|---|
| Kilauea, Hawaii | 2018-07-16 21:37:00–21:53:00 | `5L.FIS8.01.CDF` Fissure 8, `5L.HLE7.01.CDF` summit, both 400 Hz | [USGS hv70432927](https://earthquake.usgs.gov/earthquakes/eventpage/hv70432927/executive) at 21:42:35 |
| Shishaldin, Alaska | 2023-09-25 13:34:25–13:50:25 | `AV.SSLS..BDF` south and `AV.SSLN..BDF` north, both 50 Hz | [AVO September 25 infrasound caption](https://avo.alaska.edu/eruption/shishaldin-2023-07) reports main signal near 13:40 |
| Great Sitkin, Alaska | 2021-05-26 04:58:25–05:14:25 | `AV.ADKI.01.HDF` Adak Island, 100 Hz and `AV.GSMY..BDF` Middle Yoke Creek, 50 Hz | [AVO eruption history](https://avo.alaska.edu/eruption/great-sitkin-2021-05) reports explosion near 05:04 |
| Pavlof, Alaska | 2022-02-24 17:44:25–18:00:25 | `AV.HAG..BDF` Hague Volcano and `AV.PV6A..BDF` Pavlof North 6A, both 50 Hz | [Tan et al. (2025), section 4.3](https://doi.org/10.1016/j.jvolgeores.2025.108465) describes rapid vent switching near 17:50 |

Markers provide time references only. The Alaska Volcano Observatory (AVO) and Tan et al.
reference times are given to the minute and drawn at the beginning of that
minute. No correction for propagation time has been applied. Individual
peaks can have other sources. This is historical data without hazard or
forecast information.

## Data credits

- David Fee (2018), [Kilauea Volcano Temporary Deployment, Spring / Summer 2018, network 5L](https://doi.org/10.7914/SN/5L_2018).
- Alaska Volcano Observatory/USGS (1988), [Alaska Volcano Observatory, network AV](https://doi.org/10.7914/SN/AV).

Both networks are registered with the International Federation of Digital
Seismograph Networks. Waveforms and instrument responses were accessed
from the NSF National Geophysical Facility archive operated by EarthScope
Consortium ([NSF award 2435260](https://www.earthscope.org/how-to-cite/)).
These files contain derived measurements only.

## Processing

Each 16-minute archive has 96 non-overlapping 10-second windows per
station. UTC timestamps mark the start. A window must have all 500,
1,000 or 4,000 native samples depending on the station. No resampling
or gap filling is used. Pavlof samples begin 8 ms after the window boundary
at both sensors and stay inside the same 10-second interval. After removing the window mean and applying a
Hann taper, the exporter divides by the complex StationXML response
at each Fourier bin. It normalizes one-sided power spectral density
by sampling rate and window energy. Bins span 0.5–12.0 Hz in 0.1 Hz
steps. Band RMS in Pa is the square root of summed unrounded powers
multiplied by 0.1 Hz inside the root.

Each little-endian signed 16-bit value is in 0.1 dB re 1 Pa^2/Hz, ordered
by place, station, time then frequency. A value of -32768 or an empty RMS
field marks unavailable measurements. All eight records have complete
coverage. V changes the shared plotted range. Colors may saturate outside
that range and the timeline uses a log pressure axis.

## Reproduce

From the repository root, with NumPy and ObsPy installed, run

```sh
python tools/make_kilauea_pressure_fixture.py --download RAW_DIRECTORY src/providers/fixtures/kilauea_pressure
```

The exporter requests each exact interval and channel from EarthScope
[FDSN dataselect](https://service.iris.edu/fdsnws/dataselect/1/) and
[FDSN station](https://service.iris.edu/fdsnws/station/1/) with response
metadata. Omit `--download` to reuse local inputs. The frozen export used
NumPy 2.5.5 and ObsPy 1.5.2. See [sources.sha256](sources.sha256) for
input digests. StationXML headers contain service-generated timestamps
that can differ on a later request.
