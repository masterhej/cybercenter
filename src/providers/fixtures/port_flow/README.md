# Port container flow

The archive compares matching periods in adjacent years from 2019
through 2025. Los Angeles opens first. Each of the 82 monthly selections
covers 84 months. The [158 Eurostat selections](EUROSTAT.md) each cover
28 calendar quarters. A quarter is a single observation. The viewer
compares it with the same quarter one year earlier. For Koper, choose
the monthly SURS or quarterly Eurostat series explicitly.

Volumes are in twenty-foot equivalent units (TEU). Terminal coverage
and treatment of domestic movements and transshipment vary by source.
Compare changes within a port. Keep the reporting period in mind when
viewing ports side by side.

The lane control steps through each reported breakdown and the total.
Use the Total and Lanes buttons on the full chart to switch directly.
Singapore and Hong Kong show only the published total. For every other
series the total sums the reported lanes, including when source subtotals
differ. Totals and breakdowns each keep their own scale across all seven
years. The text view includes the selected value and change.

## Los Angeles

The [Port of Los Angeles](https://portoflosangeles.org/business/statistics/container-statistics)
publishes monthly loaded and empty container volumes in twenty-foot equivalent
units (TEU). This extract covers 84 consecutive calendar months. It excludes
fiscal-year and year-to-date rows.

[2019](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2019) ·
[2020](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2020) ·
[2021](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2021) ·
[2022](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2022) ·
[2023](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2023) ·
[2024](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2024) ·
[2025](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2025)

`portla-transcribed.csv` records the four monthly lanes, import and export
subtotals and grand totals. `portla-totals.csv` keeps the separate annual rows.
The exporter validates all seven years and produces `portla-flow.csv`. The
viewer adds loaded imports, empty imports, loaded exports and empty exports
using integer hundredths of a TEU. Choose adjacent years with `+` or `-`. Both
views compare the same calendar month. `V` switches between volume and change.

### Discrepancies in the published tables

The five marked months remain in the archive. The columns below give each
published subtotal less its two lanes, and the published grand total less
both published subtotals, in TEU. November 2020 retains the printed string
`889.,748.15`. The exporter leaves that comparison undefined.

| Month | Imports | Exports | Grand total |
| --- | ---: | ---: | ---: |
| 2020-07 | 0 | +0.05 | 0 |
| 2020-11 | 0 | 0 | unavailable |
| 2022-11 | 0 | +100 | −100 |
| 2025-03 | 0 | +2 | −2 |
| 2025-10 | +3 | +4 | −7 |

The 2020 sum of monthly empty exports is 0.05 TEU below the printed annual
figure. The other annual lane sums agree. The viewer uses the four lanes
consistently, even when the grand total differs. These statistics describe
throughput. They cannot identify ships, cargo value or individual boxes.

From the repository root, regenerate the runtime data with

```sh
python3 tools/make_port_flow_fixture.py src/providers/fixtures/port_flow
```

SHA-256 of `portla-flow.csv` is
`57e968799a6e3257d41fe91753f8db7c5e1281257679c01c98c33b532b4b479d`.

## Additional ports

`ports.csv` contains 6,804 additional port-month records. The first four amount
columns hold loaded and empty inbound movements, then loaded and empty
outbound movements. Ports without a reported load split use the separate inbound
and outbound columns when available. The `total_only` column holds throughput
for ports without directional figures. Blank fields mean the category is unavailable.
A reported zero remains zero. Each port uses only its populated columns
for the stacks, lane controls, totals, shares and changes. All amounts are
stored as integer hundredths during playback.

### United States

| Selection | Source and scope |
| --- | --- |
| Seattle / Tacoma | [Northwest Seaport Alliance historical cargo statistics](https://www.nwseaportalliance.com/about-us/cargo-statistics), [July 2026 workbook](https://s3.us-west-2.amazonaws.com/nwseaportalliance.com.if-us-west-2-or/s3fs-public/2026-07/NWSA%20Historical%20Cargo%20Stats.xlsx). The TEUs sheet reports the two ports together. The four lanes cover only international containers. The exporter checks domestic rows against the inclusive port total before excluding them. |
| Houston | [Port Houston](https://porthouston.com/about/our-port/statistics/), [November 2026 series](https://porthouston.com/wp-content/uploads/2026/12/Container-Volume-TEU-stats-in-depth-November-2026.pdf). Authority-owned facilities only. Unaudited figures include estimates. |
| Savannah | [Georgia Ports Authority](https://gaports.com/sales/by-the-numbers/), [September 2026 report](https://gaports.com/wp-content/uploads/2026/10/Monthly-TEU-Throughput-September-2026.pdf). All Savannah terminals. The source publishes whole TEU. |
| Port of Virginia | [Virginia Port Authority](https://operations.portofvirginia.com/port-statistics/), [December 2026 workbook](https://wp.portofvirginia.com/wp-content/uploads/2026/12/Port-of-Virginia-Website-Statistics.xlsx). The Data sheet supplies TEU, separately from container counts. |
| Baltimore | [Maryland Port Administration General Cargo](https://opendata.maryland.gov/Transportation/Maryland-Port-Administration-General-Cargo/2ir4-626w), [CSV](https://opendata.maryland.gov/resource/2ir4-626w.csv). Public terminals only. The exporter uses the year and month of each monthly record, disregarding the day. |

The flag marks a discrepancy in a monthly total or subtotal for either
month of the displayed pair. In Savannah, 49 records have at least one
difference of 1 TEU between a reported figure and its two components.
In Baltimore the printed loaded subtotal in February 2020 exceeds its
two components by 1 TEU. In December 2021 the reported total of 96,070
exceeds the four lanes by 3,247 TEU. The viewer uses 92,823 for that
month. No adjustment is made to individual lanes.

US entries use numerical facts in a common format. See the
[US Copyright Office guidance on facts](https://www.copyright.gov/help/faq/faq-protect.html).
The source reports, graphics and logos are excluded. No blanket open
license for those materials is claimed. Maryland's catalog leaves the
license unspecified.

### Taiwan

[Taiwan International Ports Corporation, Ltd. (2026), Taiwan International
Commercial Port Container Throughput](https://data.gov.tw/en/datasets/8368),
dataset 8368, 7 December 2026 edition. Available to the public subject to
the [Open Government Data License, version 1.0](https://data.gov.tw/license).
The extract selects four ports, translates their names and reformats dates
and amounts.

The [published CSV](https://www.twport.com.tw/fapi/opendata?id=13878)
supplies only the month, port, total, inbound and outbound columns,
despite the additional fields listed in the catalog. Kaohsiung, Keelung,
Taichung and Taipei therefore show two lanes without separating loaded
and empty boxes. Each pair sums to the published monthly total.

### Singapore

This archive contains information from the Maritime and Port Authority of
Singapore (MPA), [Container Throughput, Monthly](https://data.gov.sg/datasets/d_da030f7028200d19ffcbe4a2d71af39c/view),
accessed 21 December 2026 via data.gov.sg and made available under the
[Singapore Open Data Licence version 1.0](https://data.gov.sg/open-data-licence).
This attribution and licence link should accompany copies. Cybercenter
selects 2019–2025 from the published series and converts thousands of TEU
to TEU. See the [Ministry of Trade and Industry's units](https://www.mti.gov.sg/-/media/MTI/Resources/Economic-Survey-of-Singapore/2025/Economic-Survey-of-Singapore-Second-Quarter-2025/SA_2Q25.pdf#page=38).
The monthly sums round to [MPA's reported annual totals](https://www.mpa.gov.sg/media-centre/details/singapore-posts-record-port-performance-in-2025-and-develops-future-readiness-through-industry-collaborations-for-2026)
of 41.12 million TEU in 2024 and 44.66 million in 2025.

### Hong Kong

The source is the Transport and Logistics Bureau, [Container Throughput of
Hong Kong Port](https://data.gov.hk/en-data/dataset/hk-tlb-tlb-mpb/resource/342f3752-d2d0-41f2-9083-c924f9915777),
accessed 21 December 2026 via DATA.GOV.HK. The Government of the Hong Kong
Special Administrative Region and the relevant organisations own the
intellectual property rights in the data and all copies. Reuse is subject
to the [DATA.GOV.HK terms and conditions](https://data.gov.hk/en/terms-and-conditions),
including attribution, ownership acknowledgement and indemnity provisions.

The [CSV](https://www.hkmpdb.gov.hk/document/HKP_KTCT-stat_csv1%28EN%29.csv)
supplies a total covering Kwai Tsing and the other terminals. The exporter
uses that total, multiplied by 1,000. Each column is rounded independently
to whole thousands of TEU. Terminal groups can therefore sum to 1,000 TEU
above or below a monthly total. Sums of the 12 monthly totals differ from
annual totals by up to 2,000 TEU in this period.

### Finland

Source material from Statistics Finland, [StatFin 12iy, Carriage of
containers by sea by port, monthly](https://pxdata.stat.fi/PxWeb/pxweb/en/StatFin/StatFin__uvliik/12iy.px/),
14 December 2026 release. [Statistics Finland's terms](https://stat.fi/en/about-us/get-to-know-statistics-finland/legislation/terms-of-use)
permit reuse under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
Cybercenter selected Hanko, Kemi, Kokkola and Oulu, reformatted dates and
calculated totals from the reported import and export lanes.

These four monthly series cover [foreign shipping traffic](https://stat.fi/en/documentation/documentation-of-statistics/uvliik)
only. The PxWeb query takes all traffic types, including transit. There
is no full or empty split. The archive flags the 94 months in which the
published whole-TEU total differs by 1 TEU from imports plus exports.
These include 21 at Hanko, 25 at Kemi, 26 at Kokkola and 22 at Oulu.
The viewer uses the direction sum for the total and its change.

### New Zealand

This archive adapts [FIGS Containers](https://mot-analytics.gitlab.io/insights-and-analytics/figs/containers/figs-dashboard/main.html)
from New Zealand's Ministry of Transport. The Ministry licenses its
Crown material for reuse under [Creative Commons Attribution 4.0
International](https://creativecommons.org/licenses/by/4.0/). See the
[Ministry's terms](https://www.transport.govt.nz/footer/disclaimer).
Only numerical aggregates from the dashboard's Download table are used.

For Tauranga, Napier, Wellington (CentrePort), Nelson, Lyttelton,
Port Otago and Bluff (South Port), the exporter sums full TEU and
computes empty TEU as TEU minus full TEU across container types in each
direction. Only movements classified as imports and exports are included.
Auckland's series stops in June 2025, Timaru lacks one month in this
period, and Northport has no data in the table. The exporter requires
both directions for every selected month.

### Chile

The Chilean figures are calculated from [Observatorio Logístico P048,
Contenedores transferidos en terminales estatales mensualizado](https://www.observatoriologistico.cl/datos/contenedores-transferidos-en-terminales-estatales-mensualizado)
([CSV](https://www.observatoriologistico.cl/conecta-api/download/csv/4190)),
Programa de Desarrollo Logístico, Ministerio de Transportes y
Telecomunicaciones (MTT), Chile. The 7 December 2026 edition uses SIELP
reports by state port companies. See the [terminal directory](https://www.observatoriologistico.cl/datos/maestro-de-caracteristicas-de-terminales-de-puertos-estatales-de-chile-con-portcode).

| Selection | Included terminal codes |
| --- | --- |
| Arica | TPA |
| Iquique | EPI, ITI |
| Antofagasta | ATI only |
| Valparaiso | TPS, TPV |
| San Antonio | STI, DPWORLD, PANUL, SITIO9 |
| Talcahuano / San Vicente | TTP, SVTI |
| Punta Arenas | CAT (José Santos Mardones) only |

Each selected terminal has all 16 cells in every month. These combine
direction, status, size and type. The exporter counts one TEU for a 20-foot
box and two for a 40-foot box across dry and refrigerated containers.
Discharge counts as inbound and loading as outbound. These movements may
include domestic voyages. Restows and the separate `Falsos` category are
excluded. Only groups active throughout the seven years are shown.

The portal lists no specific reuse license for P048. This extract contains
newly calculated numerical aggregates. The original compilation is excluded.
See [Chilean Law 17.336, article 3, item 17](https://www.bcn.cl/leychile/navegar?idLey=17336).

### Japan

The City of Yokohama, Port and Harbor Bureau publishes [Yokohama Port
Statistics Open Data](https://www.city.yokohama.lg.jp/city-info/yokohamashi/yokohamako/kkihon/tokei/ypopendata/index.html).
The 2019–2024 figures here adapt the annual container tables under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Using the city's
[codes](https://www.city.yokohama.lg.jp/city-info/yokohamashi/yokohamako/kkihon/tokei/link.files/01_VariousCodes2021-04.pdf),
the exporter selects foreign trade, sums TEU across routes, wharves and
partner ports, then puts loaded and empty imports before exports.

Yokohama's 2025 figures are provisional. The [city's annual
report](https://www.city.yokohama.lg.jp/city-info/yokohamashi/yokohamako/kkihon/tokei/geppou-ichiran.html#nensokuhou)
provides monthly foreign trade figures on sheet P14 of the
[May 2026 workbook](https://www.city.yokohama.lg.jp/city-info/yokohamashi/yokohamako/kkihon/tokei/geppou-ichiran.files/0127_20260501.xlsx).
[Section 3 of the city website policy](https://www.city.yokohama.lg.jp/aboutweb/sitepolicy.html)
permits reuse of numerical data. All 28 annual lane sums for 2019–2025
agree with the workbook. Domestic movements are excluded throughout.

For 50 other ports the source is the [Port Survey](https://www.mlit.go.jp/k-toukei/kouwan.html)
by Japan's Ministry of Land, Infrastructure, Transport and Tourism
(MLIT), [monthly aggregates by port on e-Stat](https://www.e-stat.go.jp/stat-search/files?page=1&layout=datalist&toukei=00600280&tstat=000001135203&cycle=0&tclass1val=0).
The [e-Stat terms](https://www.e-stat.go.jp/en/node/308) permit free
use of numerical data. The exporter translates names and selects ports
with positive foreign trade flows in both directions throughout the
84 months. Yokohama uses the more detailed city tables above.

From each annual workbook the exporter reads the container sheet
(`コンテナ個数`). It checks imports, exports and both domestic directions
against the published total for every port-month. Only international
imports (`輸入`) and exports (`輸出`) enter the archive. Figures are in
whole TEU without a load split. The ministry's [reporting notes](https://www.mlit.go.jp/k-toukei/content/001610323.pdf)
explain that blanks indicate pending reports and aggregates can change
before the monthly bulletin is published.

### Slovenia

The source for Koper is the Statistical Office of the Republic of
Slovenia (SURS), [SiStat table 2219407S](https://pxweb.stat.si/SiStatData/pxweb/en/Data/-/2219407S.px).
[SURS permits adaptation and redistribution with attribution](https://www.stat.si/StatWeb/en/StaticPages/Index/copyright).
Cybercenter calculates TEU from SURS counts of full and empty containers
on arriving and departing vessels across all traffic and goods categories.
These estimates can differ from totals reported by the terminal operator.

The exporter requests counts via a PxWeb JSON query. It checks each load
split against the size subtotal, all sizes against the container count
and requires zero unknown sizes. For cargo codes 31, 32, 33 and 34 it
applies 1, 2, 1.5 and 2.25 TEU per container respectively, following
the [Eurostat Reference Manual on Maritime Transport Statistics, July 2026, section 3.5.3](https://ec.europa.eu/eurostat/documents/d/transport/reference-manual-maritime-july-2026).

## Harbor locations in Places

Each pin gives an approximate harbor reference for the world map. The
statistics retain the source coverage described above, including multiple
terminals or ports where applicable. Coordinates in `port_flow.rs` are
latitude and longitude rounded to three decimal degrees. The source
positions often resolve only to one arcminute. Use these for orientation
only. They do not identify berths or support navigation.

Seventy-six monthly references use the US National Geospatial-Intelligence Agency's
[World Port Index, Pub. 150](https://msi.nga.mil/Publications/WPI).
The [archived 28 October 2026 edition](https://www.spatialworkflow.io/world-port-index-zero-values/)
is available as a [ZIP](https://data.spatialworkflow.io/nga-world-port-index-2026-10-28.zip).
The SHA-256 of `UpdatedPub150.csv` is
`315644f1e77966291633145fd351c2762b37702d115926b9ed074b39e8e21667`.
Only numerical locations and place names are used. The following numbers
identify the selected `World Port Index Number` rows.

| Region | Port selection and World Port Index number |
| --- | --- |
| United States | Los Angeles 16080, Seattle / Tacoma 17730, Houston 9240, Savannah 8530, Port of Virginia 8280, Baltimore 8210 |
| Taiwan | Kaohsiung 57920, Keelung 57890, Taichung 57955 |
| Singapore | Keppel Harbour 50000, a reference point for the port-wide series |
| Hong Kong | Hong Kong 57840 |
| Finland | Hanko 28140, Kemi 27410, Kokkola 27560, Oulu 27520 |
| New Zealand | Tauranga 55080, Napier 55130, Wellington 55150, Nelson 55290, Lyttelton 55320, Port Otago 55370, Bluff 55400 |
| Chile | Arica 14800, Iquique 14760, Antofagasta ATI 14660, Valparaiso 14500, San Antonio 14470, Talcahuano / San Vicente 14415 |
| Japan | Yokohama 61390, Tokyo 61380, Nagoya 61480, Osaka 61550, Kobe 61560, Hakata 62430, Kitakyushu 62140, Shimizu 61460, Tomakomai 61165, Yokkaichi 61490 |
| Japan | Hiroshima 61650, Niigata 61875, Sendai-Shiogama 61350, Mizushima 61595, Kawasaki 61385, Shibushi 62224, Mishima-Kawanoe 62085, Fukuyama 61605, Fushiki-Toyama 61850 |
| Japan | Kanazawa 61822, Imari 62400, Akita 61910, Chiba 61375, Shimonoseki 61700, Takamatsu 61940, Matsuyama 62030, Oita 62160, Hachinohe 61280, Tsuruga 61810 |
| Japan | Iwakuni 61662, Naoetsu 61865, Sakai-Senboku 61547, Sakai 61750, Imabari 62070, Kushiro 61160, Onahama 61355, Yatsushiro 62255, Hososhima 62190 |
| Japan | Mikawa 61465, Sakata 61900, Maizuru 61800, Tokushima-Komatsushima 61960, Otaru 61230, Kochi 61970, Nagasaki 62360, Hamada 61730, Kamaishi 61310 |
| Slovenia | Koper 40860 |

The Seattle / Tacoma selection uses Seattle. Port of Virginia uses Norfolk
and Talcahuano / San Vicente uses San Vicente Bay. Port Otago uses Otago
Harbour. In Japan, Kitakyushu uses Moji, Niigata uses the [East Port
container district](https://niigata-port.com/wp/wp-content/uploads/2011/04/doc-niigata-english2014.pdf),
Akita uses the Akita-Funakawa entry and Tokushima-Komatsushima uses
Komatsushima. Sakai in Tottori and Sakai-Senboku in Osaka are separate
harbors. The index has single entries for Sendai-Shiogama in Miyagi,
Mishima-Kawanoe, Fushiki-Toyama, Sakai-Senboku and Mikawa.

For six selections Cybercenter converted published degree, minute and
second measurements to decimal degrees. The four Japanese references
use Japan Coast Guard records accessed 21 December 2026. See the
[Coast Guard terms](https://www.kaiho.mlit.go.jp/questions/post-1.html)
and [Hydrographic and Oceanographic Department terms](https://www1.kaiho.mlit.go.jp/copyright.html).

| Selection | Reference point and source |
| --- | --- |
| Taipei | [Taiwan International Ports Corporation, Taipei Port center](https://kl.twport.com.tw/en/port/Articles?a=1212), using the north value as latitude and east value as longitude. |
| Punta Arenas CAT | [Empresa Portuaria Austral, Plan Maestro 2021, table 7](https://www.epaustral.cl/wp-content/uploads/2024/08/EP-Austral-Plan-Maestro-2021.pdf#page=27), José de los Santos Mardones terminal at Bahía Catalina. |
| Ibaraki | The [Hitachinaka district](https://www.pref.ibaraki.jp/doboku/kowan/documents/11-12_portsofibaraki2026.pdf) has the international container terminal. The pin uses its [breakwater light, notice 220](https://www1.kaiho.mlit.go.jp/KAN3/tuho/2021/pdffile/202108.pdf#page=3). The series covers the combined port. |
| Sendai | [West breakwater south light](https://www.kaiho.mlit.go.jp/10kanku/kushikino/lh/l28.htm) in Kagoshima Prefecture. |
| Mitajiri-Nakanoseki | [Nakanoseki lighthouse, notice 188](https://www1.kaiho.mlit.go.jp/KAN6/tuho/bkn/2024/2418.pdf#page=6). |
| Kumamoto | [Kumamoto harbor breakwater, notice 170, point 1](https://www1.kaiho.mlit.go.jp/KAN10/koukai/PDF/2213.pdf#page=2). The World Port Index entry for Misumi refers to a separate port. |

## Reproducing the additional ports

From the repository root with Python 3.10+, curl and Poppler's
`pdftotext` available, run

```sh
python3 tools/make_port_archive.py target/port-sources src/providers/fixtures/port_flow/ports.csv
```

This downloads missing source files into the first directory. The tool
also works offline from that cache. Some publishers update tables in
place and may revise earlier figures. The 21 December 2026 extracts
had the following SHA-256 hashes.

```text
e85bb5c3e9ee4820a77dbd31c978c37c8764c76f74949e07060cf32e68e43866  nws.xlsx
4b6b9b7041288e96463781d8337d475fb31644d04a899314020c52569e5b4aa0  houston.pdf
dd63a80fda3ea6204870ac2ad2b31025ce7f47480149756f5b1fe221907c3378  savannah.pdf
d64e7343a7ee9797b62fdccad068f118d06d6f1bff3252c69913e87c9b6d734e  va.xlsx
330a3bc1762ff536256108775bbe9ddd313a5084559257c6237eebaf17b2bb68  maryland.csv
2abdf7bb921fcfa038902d43c08d5a264289992b97c043f9192d4fc98bb33607  tw.csv
11f5cf1aea2b058a32a13aa142be0021b34a28d5dbed5c497e66c600d849f642  nz.html
0dffb9c2693536102abc287d05fd5e89991ed93fdb527f4e7c4a0fabe1e7857e  chile.csv
0b2595a91fc60718e40ceb3c3e37607c95cba8efccd5d14e33fa85da1748b5ea  yok2019.zip
afe38c6b011b0a32d12fe08f98885f89564c74444c4e9735e001a78e53641b7d  yok2020.zip
c13e5f805d62cfa9233f9041184c4e02b5f9468fefe69e384fd293d1da83eca0  yok2021.zip
1288457fd5aac6ac344d5c8a793697491a001eb382f934a2cba666d843830375  yok2022.zip
3a6223a590031366992cf86bf8292a4cb65a61e720c2c88d716b045757d32b6c  yok2023.zip
95f6da2408c7b5277f07f0362d0816349688a1cf21cbc46fa2acb004482fe34c  yok2024.zip
67b271f363068f13e6853404bfa6c4b20a40ef7bc659c7a1ce76911a396190d6  yok25.xlsx
c9b52effc6939080290f9cd2d1eaad894769d5a0af8f5c268bd18dce5218bebf  j2019.xlsx
9ee04b6f968fa475f004c7e397cb74303d6bd3498972ef040c12f3414b1fbe46  j2020.xlsx
de510a1510a178a9dc3d3d0dce9ed5ea8da165929ccb0d381458f2005571dd68  j2021.xlsx
f5e1402c0fba0afa2b8a74f8e463638c9dc6ef141ed9c08355f39125b6fa61c4  j2022.xlsx
4670b2ac230cae5b2bdc6a50ae03c72001137ca24b9c023a6f90e28e77156d04  j2023.xlsx
830c2173b19f9ea106596e043730bd93616dafe93ef0c6a385d633335cef0200  j2024.xlsx
b0b9407854a32e4ec2dd84b2aec70b66d9b5c244d8b0685047d43ce491041067  j2025.xlsx
6a588f9ebed10d7fc873016d933e1dd466a1f523d62039862dc6cb80ee1e5b73  koper.json
960a1efbf2edca251e5fee5ea0e2ff8ecc72dcc61b0253668d2fbcb1e3ead6ed  sg.json
1b75e6caef6606eafe08020b0b9ce5e656efa53b3b480fea2f4578a2aae4a015  hk.csv
c61eb6877a1baa9e770f0eb0dbb3455f9c66df89d48262112a2342e08e312b24  fi.json
aa4e2efcd3e8b7593e6127a32586acf26dbb7b51dadc0c9d8b0268d52c964af3  ports.csv
```
