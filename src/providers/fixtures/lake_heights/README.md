# SWOT water levels

The instrument combines 17,011 LakeSP and RiverSP satellite measurements. The
place picker covers 79 lakes and reservoirs and 128 river reaches. **Measure** toggles
between the height relative to the selected site's median and either detected
water area in km² for a lake or width in metres for a river.

For river locations, see [RiverSP locations, filtering, data sources and rebuilding](RIVERS.md).
The map follows an open SWORD reference line. A reach's width estimate applies
to the pass, independently of the line thickness. The percentage of nodes with
a valid height appears with the reported width and uncertainty. **Q1 SUSPECT**
marks a measurement that may contain large errors even after filtering. It
applies to 10,192 of the 10,202 river passes. Open rings identify these
passes in river plots. [NASA's Version D notes, issue 390](https://archive.podaac.earthdata.nasa.gov/podaac-ops-cumulus-docs/web-misc/swot_mission_docs/SWOT_VersionD_KaRIn_Products_Release_Note_20250423b.pdf#page=23)
explain the propagation of quality flags from individual nodes. The lake
archive below uses quality zero only.

## LakeSP coverage

Explore 6,809 individual satellite passes over 79 lakes and reservoirs on six
inhabited continents. The first archived measurement is July 1, 2023 and the
last is November 16, 2026. Coverage varies by lake. This is a selected historical
sample of the [SWOT Level 2 Lake Single-Pass Vector Data Product, Version D](https://doi.org/10.5067/SWOT-LAKESP-D).

## Reading a lake observation

- **Height** shows each selected pass in metres above or below the median of
  this lake's retained observations. The header gives the water surface
  elevation (WSE) relative to the EGM2008 geoid in the mean-tide system.
  The instrument calculates one median over the whole sample, weighting each
  pass equally. It is not time-weighted, a normal seasonal level or a flood
  threshold. The Great Lakes storm replay uses a different datum, IGLD 1985.
- **U** is the source's total WSE uncertainty, `wse_u`, in metres. Vertical bars
  show plus and minus that reported value. Most are smaller than a pixel.
  Hydrocron returned zero in 2,696 retained rows. A zero at the reported
  precision does not indicate perfect accuracy.
- **Area** shows `area_detct`, the water detected in this observation in square
  kilometres. An open ring indicates `partial_f=1`, where the lake met a swath
  edge. A filled point indicates `partial_f=0`. The spacecraft's changing view
  can dominate the apparent area change. Of 6,809 observations, 5,797 are
  partial. All retained observations are partial at 48 lakes, including
  Titicaca. The outline stays fixed. Its exaggerated vertical position shows
  height relative to the median. It carries no shoreline-change, bottom,
  storage or depth measurement.
- **Pass** steps through observations. **Year** goes to the first retained pass
  in another year. **Median** selects an actual pass nearest to the sample
  median. The tour advances one observation at a time. The timeline uses
  elapsed UTC time. Selecting an empty interval picks the closest pass.
  There is no interpolation across gaps.
- **Q0** means the product's summary quality flag is zero. **ICE CLIM 0** means
  climatology indicates ice is unlikely on that date. Dynamic ice data were
  unavailable throughout this sample. Neither flag rules out local ice,
  land contamination, changes to the observed footprint or retrieval errors.
  See [the Version D release notes](https://archive.podaac.earthdata.nasa.gov/podaac-ops-cumulus-docs/web-misc/swot_mission_docs/SWOT_VersionD_KaRIn_Products_Release_Note_20250423b.pdf).

## How the lake sample was built

The [lake index](lakes.csv) connects stable place IDs to NASA Prior Lake Database
(PLD) identifiers and Natural Earth feature IDs. We used [UNESCO IHP-WINS SWOT
World](https://doi.org/10.63253/hdfim3z4) to find candidate IDs geographically.
The names in a PLD entry can include a river, marina or bay connected to the
lake. The generator checks that the PLD reference point in NASA's response
falls within the chosen Natural Earth polygon and outside island rings.
The picker coordinates identify this reference point. All measurements come
directly from the [PO.DAAC Hydrocron API](https://podaac.github.io/hydrocron/).

1. Request `PriorLake` from July 1, 2023 to December 20, 2026 UTC, explicitly
   selecting `SWOT_L2_HR_LakeSP_D`. Validate the collection, units and ID.
   Keep PLD version 202 for consistent identifiers and reference geometry.
   This omits the most recent rows from version 203.
2. Require `quality_f=0`, `ice_clim_f=0`, `ice_dyn_f` clear or unavailable
   (0 or -999), a UTC time, and `partial_f` 0 or 1. Check all numeric fields
   separately. In the raw responses, 104 rows with quality 0 still had missing
   values in WSE, its uncertainty or detected area.
3. Apply this archive's additional screens. Require WSE between -500 and
   6,000 m, a reported uncertainty of 0 to 0.25 m, and at least 1 km² of
   detected water. Remove duplicate measurements at identical times. Omit
   any instant with conflicting eligible values, which occurred once at
   Hulun Lake.
4. To reduce the influence of narrow swath fragments, require detected water
   area of at least a third of the largest eligible pass for that lake.
   9,679 unique observations passed the earlier checks. 6,809 passed this one.
   This selection can underrepresent low-water periods. The thresholds are
   choices for this display, not NASA quality classifications.
5. Include lakes with at least 24 retained observations and coverage in all
   four years. Project static shoreline rings using the cosine of the central
   latitude and normalize by the longer dimension. Quantize to 1/10,000 of
   that dimension. Heights, uncertainties, detected area and timestamps
   retain the precision returned by Hydrocron.

See the [LakeSP product description, sections 4.1 and 4.2](https://archive.podaac.earthdata.nasa.gov/podaac-ops-cumulus-docs/web-misc/swot_mission_docs/pdd/SWOT-TN-CDM-0673-CNES_Product_Description_L2_HR_LakeSP_20250307_RevC_signed.pdf)
for measurement definitions. The [source manifest](sources.csv) includes exact
requests, sample counts, intervals, medians and SHA-256 hashes. For Hydrocron
the digest covers the CSV in `results.csv` encoded as UTF-8, excluding the
variable server runtime. The coastline digest covers the full GeoJSON.

## Rebuild the lake files

Use Python 3.9+ from the repository root. The script only needs the standard library.

```sh
python3 tools/make_lake_heights_fixture.py --download target/lakes-raw src/providers/fixtures/lake_heights
```

Existing raw files are reused. Leave out `--download` for an offline build with
`ne_lakes.json` and `nasa-<lake_id>.json` already present. Use a fresh pair of
directories and compare manifests to inspect source revisions. The generator
writes `catalog.in` with place metadata and offsets into `passes.z`, one
independent zlib stream per lake, and `sources.csv`. Each stream contains
a PLD ID, projected coordinate rings, a blank line, then pass rows with UTC,
elapsed seconds from January 1, 2023 UTC, WSE, uncertainty, detected area,
partial coverage and dynamic ice flags. The application loads only requested
lakes and requires no network access.

## Lake attribution

Surface Water Ocean Topography (SWOT), 2025. *SWOT Level 2 Lake Single-Pass
Vector Data Product, Version D*. NASA/JPL PO.DAAC, NASA/CNES mission.
[DOI 10.5067/SWOT-LAKESP-D](https://doi.org/10.5067/SWOT-LAKESP-D).
The [collection metadata](https://cmr.earthdata.nasa.gov/search/collections.umm_json?short_name=SWOT_L2_HR_LakeSP_D)
specify no additional use restriction. See [NASA Earthdata reuse guidance](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance).
The filtered display is independent of NASA and CNES. Shoreline reference
polygons are from [Natural Earth 1:10m lakes v5.1.2](https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/ne_10m_lakes.geojson)
under [public-domain terms](https://www.naturalearthdata.com/about/terms-of-use/).
