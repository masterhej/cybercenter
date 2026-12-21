# Collision Spectrum fixture

Thomas McCauley (2014), [Dimuon event information derived from the Run2010B public Mu dataset](https://opendata.cern.ch/record/700), DOI 10.7483/OPENDATA.CMS.CB8H.MFFA, CC0-1.0. CERN's selected sample is intended for education, not full physics analyses.

Download the [full CSV](https://opendata.cern.ch/eos/opendata/cms/Run2010B/Mu/CSV/Apr21ReReco-v1/MuRun2010B.csv), SHA-256 `47d09d16c01db9a45ce349c9730f032fdd22bf27980ecf524e7fb1fd84572cdb`, and run:

```
python tools/make_collision_fixture.py MuRun2010B.csv src/providers/fixtures/collision
```

There are 100,000 distinct (run, event) IDs; 63,946 are opposite-sign and 41,798
are opposite-sign with both muons global. All 48 bins in each window are
uniform in mass; edges are lower-inclusive and upper-exclusive except the
overview includes the final 110 GeV/c² boundary. The 2–110 overview and
2–4.4 / 8–12.8 / 60–108 GeV/c² details are independent bin views of the same
archive. Counts from different windows must not be added.

The histograms keep all source rows and use the published mass, not a
reconstruction from rounded vectors. The example pool does not use the 149
rows for which the recomputed and published masses differ by more than
0.01 GeV/c². Example choices are closest to bin center (the default bin
prioritizes CERN's published tutorial row), narrowest opening, and widest
opening among the eligible rows; these can coincide and are not statistical
summaries. Uncertainty and detector-hit information are not provided.
