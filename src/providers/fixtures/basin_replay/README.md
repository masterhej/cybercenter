# Basin Replay / Lake Powell

Two optical browse scenes from [NASA Earth Observatory's 2023 comparison](https://science.nasa.gov/earth/earth-observatory/lake-powell-rebounds-but-drought-remains-152082/),
images by Michala Garrison using USGS Landsat data. The left scene was acquired
2022-09-23 by Landsat 9 OLI-2 and the right scene 2023-10-20 by Landsat 8 OLI.
These are co-presented natural-color browse images from the original
comparison, not independently georeferenced survey products. They do not
estimate water depth, inundated area, or a shoreline on intervening days.
The chart is independent of the curtain.

Bureau of Reclamation [historic water operations table](https://www.usbr.gov/rsvrWater/table/HistoricTable.html?datatype=Daily+Data&elev=1928&endDate=21-Oct-2023&reservoirtype=Reservoir&siteID=919&siteName=LAKE+POWELL&startDate=22-Sep-2022&stor=1719).
Reported elevation in feet and storage in acre-feet are transcribed at source
precision for 393 consecutive date labels inclusive. Do not interpret these
labels as precise image acquisition times or convert their elevation datum for
spatial analysis. Storage is the agency's published series, not a derivation
from visible imagery. Endpoint readings 3529.46 ft, 5,805,107 acre-ft and
3572.93 ft, 8,740,787 acre-ft. The visible archive low was 2023-04-13:
3519.92 ft, 5,257,060 acre-ft. No gaps in this frozen window.

## Reproduce from public copies

Save the Historic Water Operations table linked above as `powell.html`. Use
the image names declared in `tools/make_basin_replay_fixture.py`, appended to
`ROOT` there with the suffix `.jpg?fit=clip&w=1600`, and preserve filenames
without the query. Run:

```sh
python3 tools/make_basin_replay_fixture.py INPUT_DIR src/providers/fixtures/basin_replay
```

Pillow 13.0.0 regenerated the checked-in 720×480 JPEGs. Original image
hashes are in the tool. CSV SHA-256
`71dde5ff34b9699a038d46f2cfba63fcc8b539500f77b17d7b9ccb43004b5790`.
The table's page metadata and access-date decorations are not archived.
