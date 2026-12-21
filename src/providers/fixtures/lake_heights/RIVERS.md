# SWOT river heights and widths

Search for **river** or a river name in the [SWOT water levels viewer](README.md).
The archive covers **128 reaches and 10,202 satellite passes** between July 1,
2023 and November 16, 2026. Each reach has its own reference point, interval
and sample median. Try the two Ganges reaches in Bihar and Uttar Pradesh or
the two Yangtze reaches in Hubei and Sichuan.

**Almost all of these passes carry NASA's suspect rating.** The archive has
10 Q0 observations and 10,192 Q1 observations. Open rings identify Q1. The
[Version D release notes, page 23](https://archive.podaac.earthdata.nasa.gov/podaac-ops-cumulus-docs/web-misc/swot_mission_docs/SWOT_VersionD_KaRIn_Products_Release_Note_20250423b.pdf#page=23)
explain how sensor flags propagate from pixels and nodes to nearly every reach.
Errors can be large even when reported uncertainty is small. For example,
extra water detections near fields, wetlands or cities can inflate widths.
Use this historical selection for exploration. Navigation, flood decisions
and assessments of local water depth require other information.

## Reading a reach

- **Height** compares the fitted water surface elevation (`wse`) with the
  median of this reach's retained passes. The absolute measurement uses the
  EGM2008 geoid in the mean-tide system. Gauge readings with a local zero
  require a datum conversion.
- **Width** uses the reach-wide estimate from water surface area (`width`).
  Both measurements and their reported total uncertainties (`wse_u` and
  `width_u`) are in metres. The archive excludes the product's separately
  constrained estimates, reference widths and discharge models.
- **Nodes** shows the fraction of reference nodes with a valid elevation in
  the pass. Coverage can change between passes. The line follows the fixed
  SWORD river centerline. Its thickness has no physical scale. It conveys
  neither the observed banks nor the spacecraft's flight path.

## Selection

The [site index](rivers.csv) maps place names and aliases to SWORD reach IDs.
[UNESCO IHP-WINS SWOT World](https://doi.org/10.63253/hdfim3z4) helped identify
candidates. All observations, reference positions and lines come from
[NASA PO.DAAC Hydrocron](https://podaac.github.io/hydrocron/). The following
display filters follow the field definitions in the [RiverSP product description,
sections 4.1 and Appendix C](https://archive.podaac.earthdata.nasa.gov/podaac-ops-cumulus-docs/web-misc/swot_mission_docs/pdd/D-56413_SWOT_Product_Description_L2_HR_RiverSP_20250224a_RevC_clean_sig_final.pdf).
The numerical cutoffs are choices for this archive.

1. Query `SWOT_L2_HR_RiverSP_D` from July 1, 2023 UTC through December 19,
   2026 UTC. Of 21,579 returned records, 21,048 use SWORD 17b. Keep this
   version and river-type identifiers ending in 1. Require consistent
   metadata, valid observation times and cycle/pass numbers.
2. Keep Q0 with zero bitmask or Q1 with only the classification (2),
   geolocation (4) or water-fraction (8) suspect bits or their combinations.
   Reject degraded and bad passes. Require `ice_clim_f=0` and `ice_dyn_f`
   either zero or missing. All retained dynamic ice flags are missing
   (`-999`). Climatology alone cannot rule out ice.
3. Require `partial_f=0`, which by itself indicates at least half the nodes
   have a valid elevation. Also require at least eight such nodes and
   80% coverage, checked against the reference node count.
4. Keep elevations from −500 to 6,000 m with uncertainty at most 0.25 m,
   positive widths up to 100,000 m and uncertainty at most 20% of width.
   Require nonnegative uncertainties. Collapse identical observations at
   a time and exclude times with conflicting retained values.
5. Include reaches with median width of at least 50 m and 24 or more
   observations spanning all four calendar years. Sampling varies with
   the orbit and filters, particularly in winter and at low water.

## Rebuilding

Use Python 3.9+ with its standard library from the repository root.

```sh
python3 tools/make_river_heights_fixture.py --download target/rivers-raw src/providers/fixtures/lake_heights
```

The generator reuses `station-<reach_id>.json` and `line-<reach_id>.json`.
Omit `--download` for offline use. Each place's source link requests its
measurement table. A GeoJSON request for the first retained UTC day supplies
the matching reference line. The [manifest](river_sources.csv) records
SHA-256 hashes of the UTF-8 CSV payload and original coordinate array
serialized with Python's compact JSON separators. Use fresh input and output
directories to compare source revisions.

`rivers.in` indexes independent zlib streams in `rivers.z`. Each starts with
the reach ID, an open polyline and a blank line. The generator applies a
local cosine correction to longitude, normalizes the longer span to 10,000
units and simplifies the line to a tolerance of six units. Each pass row
contains UTC, seconds from January 1, 2023 UTC, height, height uncertainty,
width, partial and dynamic ice flags, width uncertainty, observed node
fraction, cycle, pass and quality code. Source measurements keep their
original decimal precision.

## Attribution

Surface Water Ocean Topography (SWOT), 2025. [SWOT Level 2 River Single-Pass
Vector Data Product, Version D](https://doi.org/10.5067/SWOT-RIVERSP-D).
NASA/JPL PO.DAAC, NASA/CNES mission. The [collection metadata](https://cmr.earthdata.nasa.gov/search/collections.umm_json?short_name=SWOT_L2_HR_RiverSP_D)
specify no additional use restrictions. See [NASA Earthdata reuse guidance](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance).
The selection and display are independent of NASA and CNES.

Elizabeth H. Altenau et al., 2025. [SWOT River Database (SWORD), version 17b](https://doi.org/10.5281/zenodo.15299138),
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The viewer uses selected reach metadata and projected, quantized and
simplified centerlines.
