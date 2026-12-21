# Yosemite River Replay

[USGS Happy Isles 11264500](https://waterdata.usgs.gov/monitoring-location/USGS-11264500/)
and [USGS Pohono 11266500](https://waterdata.usgs.gov/monitoring-location/USGS-11266500/):
published approved **daily mean discharge** (USGS parameter 00060, statistic
00003, cubic feet per second) for April 1–July 31, 2022 and 2023. Calendar
dates are USGS site dates, not UTC timestamps. The extract has 488
station-days, with 10 USGS estimates including one estimate with an ice
qualifier. Approval and estimation are distinct: the approved source can
still have estimates. All such values remain flagged and plots mark them
with open symbols. The exporter preserves gaps rather than interpolating
them. Lines only connect adjacent reports to aid comparison. The observations
do not describe gauge stage, flood extent, travel time between gauges,
the contribution of a particular snow station or a current forecast.

The static terrain is USGS 3DEP, 240×120 F32 WGS84 GeoTIFF (west –119.716,
east –119.545, north 37.7825, south 37.697). For this preview it is averaged
in 2×2 blocks and rounded to meters, little-endian signed 16-bit rows,
120×60. Native labels derive geographic positions from the USGS site
metadata. See [USGS 3DEP source information](https://www.usgs.gov/faqs/how-should-i-cite-datasets-and-services-national-map).
The relief view exaggerates height. The displayed gauge pins are
annotations on terrain, not real water sensors rendered to scale.

## Reproduce

Download the sources below (frozen 2026-12-20), using the ID substitution
for each site's JSON name, plus the relief GeoTIFF:

```
https://api.waterdata.usgs.gov/ogcapi/v1/collections/daily/items?monitoring_location_id=USGS-SITE&parameter_code=00060&statistic_id=00003&limit=500&f=json&time=2022-04-01%2F2023-07-31
https://api.waterdata.usgs.gov/ogcapi/v1/collections/monitoring-locations/items/USGS-SITE?f=json
https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage?bbox=-119.716%2C37.697%2C-119.545%2C37.7825&bboxSR=4326&imageSR=4326&size=240%2C120&format=tiff&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image
```

```sh
# Python with Pillow installed; no Python runtime dependency in Cybercenter.
python tools/make_merced_fixture.py RAW_DIR src/providers/fixtures/merced
```

Original SHA-256 (daily exports may change order or revisions):
```
73525ecf944f38eb313f1aabaa1137bb0c7f7c6c1a2f9fca8f01ead9be8d9ba4  11264500.json
07cf3641df90114512ebfeb51c43870910442a074f9614b215a8ac21f6848f02  11266500.json
03088fe797c6f54d2d026b341f5c15055058dab8e7e775b0870a8fee737c9ded  meta-11264500.json
011419a8baea010a6a7ec5a8b3355aacae7df575d11b6efa27e651ec1dd63832  meta-11266500.json
947d24692237d60b8dcec7d1d8230cb42f8252866cee6855d09f85a7dfb51eff  relief.tif
```
