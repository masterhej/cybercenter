# Passenger rail replay

Source [Fintraffic / Digitraffic](https://www.digitraffic.fi/en/railway-traffic/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). See the [attribution terms](https://www.digitraffic.fi/en/terms-of-service/) and [API instructions](https://www.digitraffic.fi/en/support/instructions/). Fintraffic provides the original station coordinates, timetables, actual times and GPS reports. This offline extract filters, downsamples and reformats those records. It uses departures on 17, 18 and 19 December 2026. All displayed times are UTC.

| Train number | Journey | Stations | Retained GPS fixes over three runs |
|---|---|---:|---:|
| 945 | Helsinki to Turku | 7 | 2,136 |
| 21 | Helsinki to Oulu | 9 | 5,801 |
| 401 | Oulu to Haaparanta pohjoinen (Haparanda, Sweden) | 5 | 1,777 |
| 150 | Jyväskylä to Helsinki | 7 | 3,058 |
| 723 | Pieksämäki to Joensuu | 6 | 2,274 |
| 2 | Imatra to Helsinki | 7 | 2,566 |
| 1661 | Lahti to Kouvola | 7 | 756 |
| 461 | Tampere to Pori | 8 | 1,542 |
| 910 | Tampere to Turku | 5 | 1,744 |
| 8039 | Helsinki to Leppävaara | 8 | 284 |

Each service follows the same ordered set of commercial stops on the three days. Train 21 changes from IC to S on the 19th, while train 2 changes from S to IC. The train number is the stable service key. The readout uses the train type reported for the selected day.

- `stations.csv` stores 51 distinct stations across the routes, plus each route's UTC axis start and duration. Station names omit the generic Finnish suffix “ asema”. Map points use station metadata and GPS separately. The flat map is north up with longitude scaled by the cosine of the central latitude. The speed relief rotates long north-south runs so north is to the right. The station strip uses even spacing to keep every station clickable.
- `stops.csv` preserves the 354 scheduled/actual time pairs for commercial arrivals and departures. A GPS gap does not erase a stop.
- `fixes.csv` contains 21,938 original GPS observations, restricted to recorded departure through arrival. The generator rejects conflicting positions at the same timestamp. For each occupied ten-second interval measured from departure it selects the observation closest to midpoint, preferring the earlier report on ties. A segment requires a gap of at most 25 seconds and an implied speed of at most 230 km/h. The cursor requires an observation within seven seconds. The display does not synthesize GPS reports.
- `sources.csv` lists the 61 original API URLs and SHA-256 digests of the decompressed responses collected on 2026-12-21 UTC. Later responses can differ. Check the digests before updating. Some older reports may require [the daily GPS archives](https://www.digitraffic.fi/rautatieliikenne/).

The world locator marks each route at the station selected when the replay opens. These are [Fintraffic station coordinates](https://rata.digitraffic.fi/api/v1/metadata/stations) from `stations.csv`. The initial selection is the middle commercial stop in travel order, taking the later of the two middle stops on an even-length list. For example, IC 945 opens at Karjaa. A route pin stays fixed as the replay runs.

## Reproduction

Run the following in Bash from the repository root. The manifest drives a series of gzip-enabled HTTPS requests. Keep the raw JSON outside the repository. The generator uses Python 3.9+ with assertions enabled and runs entirely offline.

```bash
set -eu
input=$(mktemp -d)
output=$(mktemp -d)
fixture=src/providers/fixtures/rail_replay
while IFS=, read -r url sha; do
  path=${url#https://rata.digitraffic.fi/api/v1/}
  name=${path//\//-}.json
  if [[ $path == metadata/stations ]]; then name=stations.json; fi
  curl -fsSL --compressed -H 'Digitraffic-User: ispeakleet/rail-replay' "$url" -o "$input/$name"
  printf '%s  %s\n' "$sha" "$input/$name" | sha256sum -c -
  sleep 1
done < <(tail -n +2 "$fixture/sources.csv")
python3 tools/make_rail_fixture.py "$input" "$output"
for file in "$output"/*.csv; do diff "$fixture/${file##*/}" "$file"; done
```
