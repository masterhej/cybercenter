# Night Migration Radar

Aloft [`ecog-04003` archive (CC0)](https://aloftdata.eu/faq/), processed
vertical profiles of biological scattering used in Nilsson, Dokter, et al.
(2019), [Revealing patterns of nocturnal migration using the European weather
radar network](https://doi.org/10.1111/ecog.04003), and the [original data
deposit](https://doi.org/10.5281/zenodo.1172801). We acknowledge EUMETNET/OPERA
for European weather radar data provided through its research collaboration
with ENRAM. The station coordinates here are from the historical CSV rows.

## Geographic coverage

The 48 stations form 12 four-site comparison groups across 11 countries.
The place picker can start on any site. The radar controls move among
its three peers and back. The initial comparison still uses Eisberg, Bordeaux,
Den Helder and Wideumont. The raw profiles and relief samples for these four
sites match the original extract.

Each block in [sites.txt](sites.txt) gives a nominal viewport in degrees
(west, south, east, north) followed by the four station IDs and display names.
These are display groups and do not imply shared migration paths. The generated
[site table](sites.rs) records each antenna height and geographic position,
plus the actual sampled grid bounds. The map codes are the last three letters of
the archive directory ID. The historical CSV radar field can instead contain
a WMO number, alternate identifier or “unknown”. The exporter checks that
the coordinates and antenna height stay constant for each directory.

The [Aloft radar list](https://aloftdata.eu/radars/) provides station names.
For legacy codes absent from that list, we used the historical coordinates,
with [Meteocat](https://www.meteo.cat/wpweb/divulgacio/equipaments-meteorologics/radar-meteorologic/xarxa-de-radars-xrad/)
for Puig d'Arques, [IPMA](https://www.ipma.pt/pt/media/noticias/news.detail.jsp?f=Radares_coruche_loule_prr.html&y=2023)
for Coruche and the Varna area for Bulgarian radar BGVAR.

## Measurements

Two archived windows start at 18:00 UTC on October 2 and 4 and end just before
06:00 UTC on October 3 and 5. Each window uses UTC, independent of local sunset. Each site is aligned to 48 fifteen-minute slots by choosing
the nearest actual scan within 450 seconds of the slot. Ties favor the
earlier scan. The scan time is retained and shown, even when the four
sites observed at different times. No across-station or across-time
interpolation is applied to the sample values. Ten native 200 m layers span
800–2,800 m above mean sea level (CSV v1.0 per [Aloft VPTS field
definitions](https://aloftdata.eu/vpts-csv/)). The selected layer is shown as
its lower and upper bound. Angle is ground movement direction **toward**,
clockwise from north. Vectors are only shown for a positive density and an
available speed/direction with sufficient angular coverage (source
`gap=FALSE`). That flag applies only to the velocity fit.
Arrow lengths and ring sizes are visual scales.
The density curtain uses a square-root color scale to keep weak detections
visible; the speed curtain uses a linear color scale.

The CSV `dens` field is the provider's estimate of animals/km³ given its
11 cm² radar cross-section assumption. The data cannot identify individual birds
or species. Weather, insects and other scatterers can contaminate the
estimates. A source zero is not proof of no animals. Missing slots stay blank
and are distinct from zero. In the selected Eisberg layer at 20:30:36 UTC,
the archive reports 0 on October 2 and 432.167755126953 estimated
animals/km³ on October 4. The paper's nightly migration traffic rate uses a different measure.

The map uses [NOAA NCEI ETOPO 2022](https://www.ncei.noaa.gov/products/etopo-global-relief-model),
sampled at every 32nd 15-arcsecond grid point, with exaggerated relief. The
elevation grid provides terrain context. The VPTS data supply the bin heights.

There are 4,599 occupied slots of a possible 4,608. Of 46,080 layer slots,
44,694 have density estimates and 26,785 have valid motion estimates.
Each site has at least 40 aligned scans and at least one usable velocity fit
on each night. On opening a station, the view starts on the 1,000–1,200 m
layer or the first reported density layer at the same slot when that layer
is unavailable. Moving among peers, slots and nights then preserves the selected
layer even when its data are missing.

## Reproduction

Run this from the fixture directory in Bash with Python 3.9+ and assertions
enabled. [sha256sums.txt](sha256sums.txt) records the original 192 CSVs and
NOAA grid downloaded 2026-12-21 UTC. The export is offline after download.
Only the extracted profiles and cropped elevation tiles ship with the application.

```bash
set -eu
input=$(mktemp -d)
mkdir "$input/raw"
base=https://aloftdata.s3-eu-west-1.amazonaws.com/ecog-04003/daily
while read -r site rest; do
  [[ $site =~ ^[a-z]{5}$ ]] || continue
  for day in 02 03 04 05; do
    curl -fsSL "$base/$site/2016/${site}_vpts_201610${day}.csv" -o "$input/raw/$site-$day.csv"
  done
done < sites.txt
curl -gfsSL 'https://coastwatch.pfeg.noaa.gov/erddap/griddap/ETOPO_2022_v1_15s.csv?z[(34):32:(72)][(-12):32:(34)]' -o "$input/europe.csv"
manifest="$PWD/sha256sums.txt"
(cd "$input" && sha256sum -c "$manifest")
python3 export.py "$input/raw" "$input/europe.csv" "$input/output"
for file in "$input"/output/*; do cmp "${file##*/}" "$file"; done
```

The observations are zlib-compressed in night, station, slot order. Each
little-endian u16 scan second relative to 18:00 UTC is followed by ten
triplets of tenths of density, hundredths of m/s and tenths of degrees.
65535 indicates a missing value. The relief stream stores one sampled
rectangle per group in signed little-endian i16 metres, south to north
then west to east.
