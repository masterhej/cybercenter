# NOAA buoy 46026 spectrum replay

Two finite windows of measured variance spectral density from NOAA National
Data Buoy Center station [46026](https://www.ndbc.noaa.gov/station_page.php?station=46026),
off San Francisco. Samples come from the rolling real-time NOAA files,
downloaded and frozen on December 19, 2026. These fixtures are offline
observations, not coastal measurements, navigational advice, or a forecast.

- Wind-wave comparison: December 3 00:00 through December 5 00:00 UTC
  (end exclusive), 94 spectra. At the December 4 01:40 UTC reference the
  peak bin is 0.150 Hz (6.67 s), 5.630 m²/Hz; the separate exact-time NOAA
  summary reports 2.3 m wind waves at 6.7 s and 1.3 m swell at 11.4 s.
- Long-period comparison: December 18 00:00 through December 19 22:00 UTC
  (end exclusive), 91 spectra. At 20:40 UTC on December 19 the peak bin is
  0.058 Hz (17.24 s), 17.800 m²/Hz; the exact-time summary reports 3.3 m
  swell at 17.4 s and 0.4 m wind waves at 3.7 s.

The measured bins have irregular frequency spacing and retain their
centers from 0.033 through 0.485 Hz. A period label is 1 / frequency;
the density is still per Hz. The 46 values in each row are neither wave
heights nor integrals. Zero values are observations, not missing records.
Raw `Sep_Freq` 9.999 is missing, not a usable division. The cutoff is
NOAA's approximate partition. The published wave summary is joined
**only** on the identical UTC timestamp: just 18 and 4 rows align. No
nearest-time matching, inferred components, or renormalization.

`sources.csv` records both URLs and SHA-256 hashes of the frozen originals.
To reproduce from those exact original files:

```sh
python tools/make_wave_spectrum_fixture.py /path/to/originals src/providers/fixtures/wave_spectrum
```

- [NOAA NDBC raw spectrum format](https://www.ndbc.noaa.gov/data_spec.shtml)
- [NOAA NDBC measurements and units](https://www.ndbc.noaa.gov/faq/measdes.shtml)

## Additional stations

On December 21, 2026, we downloaded wave records from 23 additional
NDBC-operated stations. Each station has two separate 48-hour windows.
The primary sources are the corresponding rolling `.data_spec` and `.spec` files,
listed with their raw SHA-256 digests in `replay-sources.csv`.
`replays.csv.zlib` contains 4,405 spectra. Only 281 have an identical-time
summary. Thirteen separation frequencies are missing. All spectra passed
the same 46-bin axis check as 46026.

For each station the script selects an exact-time summary with complete
partitions maximizing wind height minus swell height, then the reverse for
a separate swell window. It uses the later row for ties. Each window must
contain at least 80 spectra. These deliberately contrasting examples do
not describe typical local conditions. Wind and swell label the **reference
instant**. The balance can change during playback. The pair shares a density
ceiling rounded up to the next multiple of 5 m²/Hz. Read the printed scale
when comparing different stations. The original San Francisco pair keeps
its 90 m²/Hz ceiling.

After zlib decompression, each window begins with an `@` row giving station
ID, start, exclusive end and reference UTC. Data rows follow the original
wind.csv layout. The compact text map samples column midpoints in time and
shows the strongest density in each group of bins. It labels each group
with the lowest bin centre. Blank columns mark gaps.

From the project root, regenerate with the original saved files, using
the filenames from `replay-sources.csv`. Re-fetching the rolling URLs later
will yield a different time range.

```sh
python3 tools/make_wave_replays.py /path/to/originals
```

Credit NOAA National Data Buoy Center. See [NOAA public domain and attribution
guidance](https://www.noaa.gov/office-education/outreach-communication/faq).
This extraction and comparison is independent of NOAA.
