# Hunga Lightning Replay data and transformations

Van Eaton et al., *Lightning and volcanic plume data from the climactic
eruption of Hunga Volcano, Tonga, in January 2022*,
[Zenodo DOI 10.5281/zenodo.7379584](https://doi.org/10.5281/zenodo.7379584),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The accompanying
study is [10.1029/2022GL102341](https://doi.org/10.1029/2022GL102341).
The bundled fixtures are derived from the workbook and the authors' KMZ, not
an original lightning-detection product. They preserve the authors' ground
radio (merged networks) and GOES-17 GLM optical catalogs as separate series.

- The formulas put position records in lower-inclusive, upper-exclusive
  five-minute UTC windows between 04:10 and 15:10. Grid: 50×50 cells,
  approximately 20 km per side in a local equirectangular projection, centered
  on the [Smithsonian reference location](https://volcano.si.edu/volcano.cfm?vn=243040),
  20.5532°S, 175.3841°W. Natural Earth 1:10m land is a static reference, not
  a reconstruction of eruption-time coastline.
- All 192,166 radio and 262 GLM positions in this interval fall inside the
  plotted square. The published workbook's ground listing has longitude in the
  nominal latitude field and latitude in the nominal longitude field; values
  were range-checked and interpreted accordingly. Radio position counts match
  the separate published five-minute sums exactly.
- The published GLM per-minute rate column totals 261; GLM position timestamps
  total 262. Some five-minute bins differ (e.g., 04:15 has 16 positions and a
  rate sum of 18). The visuals use the position timestamps consistently, and
  the app flags disagreements without altering either source. Positions are
  detections, not a measure of the true number of flashes.
- Stereo plume outlines appear only in their actual five-minute bin
  (04:17–07:07 source times). Heights are study retrievals above mean sea
  level; any source interpolation is labeled. No later or nearest perimeter
  is carried forward. Dashed reference rings are 100, 250 and 300 km from the
  reference point, not a hazard or instrument-coverage boundary.

Download the [workbook and KMZ](https://zenodo.org/records/7379584) and
[Natural Earth 1:10m land](https://www.naturalearthdata.com/downloads/10m-physical-vectors/10m-land/).
Workbook SHA-256 `f9fc4bc00e639625440d446230a379873af13bafdb6769d28f3b7e4422cf1205`,
KMZ `04da4e993767687668130d3f976e681d0d4d68e689074a0fe7ced32617c205a6`,
land ZIP `e547d749445eaa0964aba76738090ec88f5e63c4585122170f98c67a7ea922dc`.

```
python tools/make_hunga_fixture.py hunga.xlsx umbrella.kmz ne_10m_land.zip src/providers/fixtures/hunga_lightning
```

The exporter needs openpyxl and pyshp. `grid.z` contains zlib-compressed
little-endian unsigned 16-bit cell counts, in time/radio-optical/row order.
