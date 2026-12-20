# Kilauea Pressure Replay

Source: [2018 Kilauea Volcano Temporary Deployment, network 5L](https://doi.org/10.7914/SN/5L_2018).
Waveforms and response metadata were accessed from the NSF National
Geophysical Facility archive operated by EarthScope Consortium. This
uses channels `5L.FIS8.01.CDF` and `5L.HLE7.01.CDF`, recorded near Fissure
8 and near the summit, respectively. Both are pressure sensors at 400 Hz.
The [USGS catalog entry hv70432927](https://earthquake.usgs.gov/earthquakes/eventpage/hv70432927/executive)
independently records an event at 21:42:35 UTC. Its marker is not an
infrasound arrival, a source identification, a hazard zone, or a forecast.

The 2018-07-16 21:37–21:53 UTC archive is split into 96 non-overlapping
10-second windows per station (timestamps mark the start, UTC). A
window must have all 4,000 native samples. Its mean is removed and
a Hann taper is applied. The complex StationXML response is divided
out per Fourier bin, and the one-sided power spectral density is
normalized by sampling rate and window energy. The power bins are
0.5–12.0 Hz in 0.1 Hz steps. Band RMS in Pa uses the square root of
the sum of unrounded power multiplied by 0.1 Hz. Data outside the
band are not shown. Each packed little-endian signed 16-bit value is
0.1 dB re 1 Pa^2/Hz, ordered by station, time then frequency.
The sentinel -32768 or an empty RMS field means unavailable; neither
means zero. Both frozen records had complete coverage. V changes the
shared plotted range, not the measured values; colors at each end may
saturate outside the stated range. The timeline uses a log pressure axis.

## Reproduce

1. At [EarthScope FDSN dataselect](https://service.iris.edu/fdsnws/dataselect/1/)
   request `query?net=5L&sta=FIS8&loc=01&cha=CDF&starttime=2018-07-16T21:37:00&endtime=2018-07-16T21:53:00`.
   Save as `FIS8-event.mseed`. Repeat for `HLE7`.
2. At [FDSN station](https://service.iris.edu/fdsnws/station/1/) request
   `query?net=5L&sta=FIS8&loc=01&cha=CDF&starttime=2018-07-16&endtime=2018-07-17&level=response`.
   Save as `FIS8.xml`. Repeat for `HLE7`. Service-generated XML header
   timestamps may vary.
3. With Python, NumPy and ObsPy installed:
   `python tools/make_kilauea_pressure_fixture.py RAW_DIRECTORY src/providers/fixtures/kilauea_pressure`.

| Input | SHA-256 |
|---|---|
| FIS8-event.mseed | `0678b2de9c60d442b8baf592e02ee1a8931ff6a53c9d25a659c53d14703d283e` |
| HLE7-event.mseed | `9cff1cbf26b31aa8307794d69d1d92d593d048c1ead9d505ec128b7178bd9209` |
| FIS8.xml | `f25fd7b8b4fd21df2ce08646c1a8fd46ada93bb736c5eeecb4b09a59c76252fa` |
| HLE7.xml | `4f8e6ac5825faaba150fd657b4ec79d80bd8bda562465d17e14076fc1bb63710` |
