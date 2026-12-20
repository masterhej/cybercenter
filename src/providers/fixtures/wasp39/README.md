# WASP-39b transmission: native bins

- **Webb:** Feinstein et al., [Nature 614, 670–675](https://doi.org/10.1038/s41586-022-05674-1).
  [Authors' Zenodo v2 data archive](https://doi.org/10.5281/zenodo.7709712),
  licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  The two Webb series are the nirHiss and supreme-SPOON reductions of **the
  same** NIRISS/SOSS transit, not separate observations. The source HDF5
  members are the order-1 R=300 transmission products; retained only quality
  flag 0 and centers from 1.13 to 1.65 µm (84 and 86 bins respectively).
  The wavelength error column is used as the plotted horizontal **half
  width**, consistent with the authors' figure. Transit-depth error retains
  the product's reported ppm. The changes are selection, decimal formatting
  and column renaming, not rebinning.
- **Hubble:** Wakeford et al., [Astronomical Journal 155, 29](https://doi.org/10.3847/1538-3881/aa9e4e),
  [Table 1](https://esahubble.org/static/archives/releases/science_papers/heic1804/heic1804a.pdf),
  with the higher precision numerical rows from the
  [authors' figure repository](https://github.com/afeinstein20/wasp39b_niriss_paper/tree/0608071e1e70ec7ff12707774ea03ace4b52ea85).
  Retains the 28 WFC3 G141 rows cross-identified by the paper's wavelength,
  bin width, radius ratio and reported error. The published table contains
  total bin width; the compiled CSV gives the half width. We square the
  radius ratio and multiply by 10⁶ to report depth in ppm. The associated
  uncertainty uses first-order propagation, 2 × radius ratio × reported
  radius-ratio uncertainty × 10⁶. The figure-repository notice is included
  here. No ground-based, Spitzer or STIS rows are included.

The plotted values are fitted transit depths, not measured molecular
concentrations. Comparisons use nearest native bin centers, with actual
centers and widths shown separately. Do not treat the nearby bins as exact
matches or the two reductions as independent measurements. The shaded plot
guide merely locates the published 1.4 µm water feature; it is not a claim
about absolute spectral bounds.

## Reproduce

Put the two order-1 R_300 HDF5 members from
`zenodo_upload/4_TRANSMISSION_SPECTRA` in RAW_DIR, plus the Wakeford CSV
from `data/ts` in the pinned figure repository. Save the Table 1 PDF as
`wakeford.pdf`. Then run (requires poppler and Python with h5py; neither
is a runtime dependency):

```sh
pdftotext -layout RAW_DIR/wakeford.pdf RAW_DIR/wakeford-columns.txt
python tools/make_wasp39_fixture.py RAW_DIR src/providers/fixtures/wasp39/wasp39-native-bins.csv
```

SHA-256:

```
0fa376a8fa579653b10f6a007473afa170bfbbc9acae3bb592b65e91e8fe9734  nirHiss_transmission_spectrum_R_300_order_1.h5
dd4bff618e26f9ee92ca0428ed25559fdc596c1a308c485f2b997f96754d4e12  supreme-SPOON_transmission_spectrum_R_300_order_1.h5
ecf1038f9e093b56fe690f05d59c9a3692adeed3157be7201b5f5c3fb63b0c3e  WASP-39b_Wakeford_2018_AJ.csv
db2303ba92200720411b93fd3e33ae6d8d7987ee15e461030f5661b01348c9cd  wakeford.pdf
894c97ecf61ff1ec23fdabcecbff35370c709f18c87a23424612323af6b78621  wasp39-native-bins.csv
```
