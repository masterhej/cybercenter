# IC 945 passenger rail replay

[Fintraffic / Digitraffic railway data](https://www.digitraffic.fi/en/railway-traffic/)
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). This extract
covers the Helsinki–Turku service on December 17, 18 and 19, 2026.
`sources.csv` lists each input URL and the SHA-256 digest of the original
response. All times use UTC. The plots share a 06:35 to 08:43 window.

`stations.csv` contains seven station coordinates. `stops.csv` preserves
the separate scheduled and actual commercial-stop events. `fixes.csv`
contains 2,136 retained GPS positions. For each occupied ten-second interval
the exporter selects the observation closest to its midpoint. It rejects
conflicting positions at the same time. A segment requires a gap of at most
25 seconds and an implied speed of at most 230 km/h. A missing GPS interval
does not erase a recorded arrival.

Save the station response as `stations.json`. For each ISO date in
`sources.csv` save the schedule and position responses as
`YYYY-MM-DD-trains.json` and `YYYY-MM-DD-train-locations.json` in the
same folder. The service may revise past responses. Compare input digests
before refreshing.

```sh
python3 tools/make_rail_fixture.py INPUT_DIR src/providers/fixtures/rail_replay
```
