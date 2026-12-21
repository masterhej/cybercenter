# Mars Impact Replay: S1094b, December 24, 2021

## HiRISE

[HiRISE DTM product](https://www.uahirise.org/dtm/ESP_073578_2155):
`DTEEC_073578_2155_073077_2155_A01`, a stereo model from MRO HiRISE
images ESP_073578_2155 and ESP_073077_2155. Credit: NASA/JPL-Caltech/University
of Arizona ([usage policy](https://www.uahirise.org/media/usage.php)).
The PDS3 embedded label declares 6,607 samples by 11,583 lines, one
little-endian IEEE-754 float per sample, 26,428-byte records, and the image
starting at record 2. Samples are elevations in meters relative to the
Mars 2000 equipotential datum, not measured depths or heights above the crater.
The equirectangular raster has 0° map rotation; columns go east and rows
go south. Native pitch is 1.0039498991581 m/pixel at projection center.

`crater-3m.i16le` retains 144 × 144 elevations at every third source pixel,
starting at zero-based row 4634, column 3095. The 431 m is the approximate
sample-center span, not crater diameter. Values are signed centimeters
relative to a storage reference of −3940 m; this reference is not the rim.
All 20,736 retained samples are valid. Surface rendering uses every third
fixture sample for its shaded mesh (about 9 m); the section uses the retained
3 m samples. The projected relief uses 3.5× vertical exaggeration. The author
description gives approximate crater diameter and depth (150 m and 21 m)
because the rim is irregular. Do not interpret the difference between any
two arbitrary model pixels as the official crater depth.

## InSight

InSight Mars SEIS Data Service. (2019). *SEIS raw data, InSight Mission.*
IPGP, JPL, CNES, ETHZ, ICL, MPS, ISAE-Supaero, LPG, MFSC.
[DOI 10.18715/SEIS.INSIGHT.XB_2016](https://doi.org/10.18715/SEIS.INSIGHT.XB_2016).
Instrument: [Lognonné et al. (2019), SEIS: InSight’s Seismic Experiment for
Internal Structure of Mars](https://doi.org/10.1007/s11214-018-0574-6).

Acknowledgment for the SEED SEIS data: NASA and CNES; UKSA, SSO, DLR, JPL,
IPGP-CNRS, ETHZ, IC, and MPS-MPG; and JPL flight operations, SISMOC, MSDS,
IRIS-DMC, and PDS.
The data were accessed from the NSF NGF archive operated by EarthScope
Consortium (NSF award 2435260).

`elyse-counts-1s.i16le` represents 22:35:08–23:05:00 UTC (exclusive end)
for XB.ELYSE.02.BHU/BHV/BHW, independently. Each UTC second has three
triples in U/V/W order: sample count, raw minimum and raw maximum, as
signed little-endian 16-bit integers. There are 35,840 readings per channel,
all 20 Hz, twenty values in every second, and no gaps larger than
0.051 s in this excerpt. No conversion to physical velocity, rotation,
smoothing or deglitching was applied; raw offsets remain visible. The
plots share a raw-count scale. This excerpt ends before all event energy decays.

The EarthScope [MQS v14 catalog](https://ds.iris.edu/ds/mars-events/#v14)
59.7° solution marks the origin at 22:38:02 UTC, P at 22:45:09, S at
22:50:51, and R1 at 22:58:50. These are analyst picks, not new automatic
picks from the plotted envelopes. The [matching impact study, Posiolova
et al. (2022)](https://doi.org/10.1126/science.abq7704), gives a separate
seismic estimate of 3,530 ± 360 km and 3,460 km to the orbital location.
Both are surface distances from InSight, not a trajectory, and neither is
computed from the small elevation crop.

## Reproduction

Use `curl --fail --location --range 0-8191` with the
[official DTM IMG](https://hirise-pds.lpl.arizona.edu/PDS/DTM/ESP/ORB_073500_073599/ESP_073578_2155_ESP_073077_2155/DTEEC_073578_2155_073077_2155_A01.IMG)
to save `terrain.head`, and range `118952428-137452027` to save
`terrain-4500-5200.bin` (verify HTTP 206, not a full download). Save the
[EarthScope GeoCSV subset](https://service.earthscope.org/fdsnws/dataselect/1/query?net=XB&sta=ELYSE&loc=02&cha=BHU,BHV,BHW&start=2021-12-24T22:35:08&end=2021-12-24T23:05:00&format=geocsv&nodata=404)
as `waveform.geocsv`. Freeze checked December 20, 2026. Run
`python export_mars_impact.py INPUT_DIR OUTPUT_DIR`. SHA-256:

| File | SHA-256 |
| --- | --- |
| terrain.head | `39adc4f09925695850590d57d620d5796f0989d51746f4886bdf548d92ba505e` |
| terrain-4500-5200.bin | `8df81956a5c006c77a4631f0396543354c38c63770e431c2ba8674d4e1e53092` |
| waveform.geocsv | `5bcd46fd566361eff72f9e99c7376372ad4560fbc4908ece3056448fa3eb2363` |
| crater-3m.i16le | `96bd5243be50f207153e3f4a46455251b5be707d6cc9e94299728f3da9fada0d` |
| elyse-counts-1s.i16le | `8017467d6a4163cf53961ad635754a72855326dba840a48db8e96163b41b5264` |
