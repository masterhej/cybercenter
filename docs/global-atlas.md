# The global atlas

Press `/` to search the Library. Open **Planet Records** for planetary benchmarks, ocean heat, glacier mass, snow cover, paleoclimate and atmospheric mole fractions, **Transition & People** for energy prices, renewables, circularity, R&D, firm dynamics, health spending, demographics and gender parity, **World & Society** for country comparisons, **Heat & sea level** for monthly records, **Ocean Sections** for repeat ocean surveys or **Stellar Spectra** for infrared measurements. The six presets cover 108 offline instruments plus Weather. The hourly forecast lives in **Weather**. Your Home layout stays the same.

## Explore the Currents desk

The [Atlas Currents preset](../examples/atlas-currents.toml) places all 4 Atlas Wave 5 ("Currents") R1 open-licence additions on one Command Grid desk. Run it from the repository. Press `X` on any instrument to inspect structured WorldData guardrails (`PERIOD`, `EDITION`, `MEASUREMENT`, `ATLAS`) alongside provider and licence metadata.

```sh
cargo run --locked --bin cybercenter -- --demo --config examples/atlas-currents.toml
```

| Desk | What to try |
| --- | --- |
| Currents | Compare tax-inclusive and ex-tax household electricity, household gas and non-household electricity prices in Retail Energy Prices (43 European views, default Germany); follow total, scheduled and non-scheduled quarterly passengers in Air Passenger Volume (37 European views, default Germany); inspect global monthly methane and nitrous oxide dry-air mole fractions in Methane & Nitrous Oxide; and compare labor-force participation, school enrollment gender parity and women in national parliaments across 211 economies in Gender Parity Atlas (default Sweden). |

See [source decisions](source-decisions.md#atlas-wave-5--currents) for scope, open-licence verification and measurement guardrails.

## Explore the two Pulse desks

The [Atlas Pulse preset](../examples/atlas-pulse.toml) places all 10 Atlas Wave 4 ("Planetary Pulse") open-licence additions alongside Ocean Heat & Salt and Global Glacier Mass on two desks. Run it from the repository and press `[` or `]` to switch desks. Press `X` on any instrument to inspect structured WorldData guardrails (`PERIOD`, `EDITION`, `MEASUREMENT`, `ATLAS`) alongside provider and licence metadata.

```sh
cargo run --locked --bin cybercenter -- --demo --config examples/atlas-pulse.toml
```

| Desk | What to try |
| --- | --- |
| Planetary pulse | Compare HadCRUT5, NOAA GlobalTemp v6.1 and NASA GISTEMP v4 on their native baselines with hemisphere-neutral DJF/JJA seasonal tracks in Temp Benchmarks, trace annual NOAA AGGI forcing by greenhouse gas since 1979 in GHG Radiative Forcing, inspect monthly NSIDC Arctic and Antarctic sea ice extent on a seasonal surface in Sea Ice Extent Index, and review Station ALOHA bottle-sampled seawater pH, pCO₂ and carbonate chemistry in Ocean Chemistry & pH alongside Ocean Heat & Salt and Global Glacier Mass. |
| Transition & people | Track European renewable shares across electricity, heating/cooling and transport in Renewable Energy Shares, compare kg-per-capita waste generation and treatment paths in Municipal Waste, inspect European GERD shares of GDP by performing sector in R&D Intensity, follow US private-sector firm/establishment entry, exit and job reallocation since 1978 in US Business Dynamics, and compare 193 economies in Health Spending and 217 economies in Demographic Transition. |

See [source decisions](source-decisions.md#atlas-wave-4--planetary-pulse) for scope, open-licence verification and live-probe exclusions.

## Explore the two Horizon desks

The [Atlas Horizons preset](../examples/atlas-horizons.toml) places all 10 additions from the 24 December 2026 catalogue update alongside Temperature Record and Glacier Balance on two desks. Run it from the repository and press `[` or `]` to switch desks.

```sh
cargo run --locked --bin cybercenter -- --demo --config examples/atlas-horizons.toml
```

| Desk | What to try |
| --- | --- |
| Planet records | Compare yearly 0–700 m and 0–2000 m heat content anomalies in Ocean Heat & Salt, inspect regional ice loss in Global Glacier Mass, step through hemispheric Snow Cover seasons with `W/S`, compare eight reconstructions with shared proxy inputs in Common Era Climate and inspect proxy sea level and benthic δ¹⁸O in Deep Time Oceans alongside Temperature Record. |
| Prices, living & glaciers | Compare monthly year-on-year HICP rates in Consumer Prices and global purchasing-power indices in Price Levels & PPP. Check EU-SILC overcrowding rates among people in private households in Housing Space, green-sector FTE and general-government environmental protection spending in Green Economy, main-job cultural employment shares in Cultural Work and per-glacier series in Glacier Balance. |

See the [Atlas Horizons measurement notes](../src/providers/fixtures/observations/README.md#atlas-horizons) for sampling rules, gap preservation, units and licences.

## Explore the five new desks

The [Atlas Explorer preset](../examples/atlas-explorer.toml) puts all 28 additions and two familiar comparisons on five desks. Run it from the repository and press `[` or `]` to switch desks. In demo mode Daylight follows the demo clock. Omit `--demo` for today.

```sh
cargo run --locked --bin cybercenter -- --demo --config examples/atlas-explorer.toml
```

![Daylight, a gravitational wave, neon lines, overnight stays, Pacific temperatures and city growth](shot-atlas-explorer.png)

| Desk | What to try |
| --- | --- |
| Across the atlas | Switch Daylight to the calendar, compare detectors on Merger Waves, or look for the strongest visible hydrogen line. Guest Nights and Pacific Bands share a seasonal plot. City Growth opens the country comparison. |
| Water and ice | Compare accumulation and loss on Glacier Balance. Follow one well in Groundwater, a section of the Pacific in Ocean Sections and bottle profiles in Ocean Production. Sinking Particles separates traps by depth. Safe Water compares reported access. |
| Life in cities | Use Rail Volumes for quarterly journeys and passenger distance. Use Travel Modes and Freight Modes for annual shares of inland traffic. Population Flows, Digital Access and Home Heating give more context. |
| Food and livelihoods | Compare benchmarks in Commodity Prices. Read Farm Inputs and Nutrition alongside Income Shares, Bank Access and Employment. |
| Trade and resources | Contrast recycling measures in Material Cycles. Explore Goods Trade, Resource Rents, Public Finance, Income & Reserves and Energy Balance on the same map layout. |

**Daylight** uses the first configured city. Press `p` to choose among 1,521 cities. An unmatched custom location uses UTC. Use `A/D` for a day, `+/-` for a week, `W/S` for sunrise or the three twilight thresholds, and `V` to switch between the sky dome and a year of light. Click a time on the lower curve or a date and time in the calendar. `F` returns to now. The horizontal scale follows elapsed time, so a clock change can shorten or lengthen a day. The horizon estimate excludes weather and terrain.

**Recorded observations** share an overview strip and a detail trace. Use `A/D` to follow samples, `+/-` to zoom, `W/S` for the field, `V` for separate tracks and `F` for the peak. In Groundwater and Atomic Lines, `W/S` browses wells and species. `p` saves a selection. Gaps remain visible. The seasonal surface runs January to December with the selected year traced in white. Merger Waves shows one detector’s frequency content above the synchronized traces. Atomic Lines keeps the measured wavelengths separate.

| Fullscreen example | What to look for |
| --- | --- |
| [San Francisco daylight calendar](shot-daylight-year.png) | The green band widens as days get longer. The steps in March and November mark changes to local clock time. Click a day to see the Sun's altitude below. |
| [Merger Waves, GW150914](shot-merger-waves.png) | Follow the rising ridge toward the peak in the detector traces. Switch between Hanford and Livingston with `W/S` to see how the same event appears at each site. |

The [measurement notes](../src/providers/fixtures/observations/README.md#atlas-explorer) cover sampling, units, quality flags and attribution. The **ARCHIVE** badge identifies a historical record, even when another tile is live.

## Original atlas desks

![Temperature, GDP growth, water use, sea level, energy and transport in Command Grid](shot-global-atlas.png)

To try all four [example desks](../examples/global-atlas.toml) from a checkout, run the following command and use `[` or `]` to change desks. Demo mode simulates Weather. The historical values come from the embedded archives.

```sh
cybercenter --demo --config examples/global-atlas.toml
```

![Six tiles showing the infrared spectrum of WR 2, a Pacific section, US climate, Sky forecast, Japan’s current account and Indonesian education](shot-atlas-observations.png)

## Field records

Open the [field desks](../examples/field-records.toml) to compare observations, dated model outputs and published statistics. Each panel keeps its own date, reference and units. Choosing a place with `p` and Enter saves it to the active configuration. Use a copy of the preset to keep the example unchanged.

```sh
cybercenter --demo --config examples/field-records.toml
```

![A six-panel instrument desk with a compass, rupture planes, radar observations, turbidity, electricity generation and a tsunami record](shot-field-records.png)

| Desk | Try this |
| --- | --- |
| Field instruments | Select **Wave Compass**. The inner rays locate the mean and principal directions at the selected frequency. Turn **Fault Geometry** to see how the modeled planes meet. Its lower chart breaks at segment boundaries. |
| Lakes and rivers | In **Potomac Gauges**, choose Little Falls by `01646500` and switch downstream. The clock follows you, but each gauge has its own zero. **River Seasons** aligns the same calendar dates from two years. Search for Birchville for five-minute flow. |
| Oceans and life | Open **Argo Profiles** to compare temperature and salinity against measured pressure. Try **Coastal History** for Newlyn, Halifax or Wellington. A change of station preserves the selected month where possible. |
| Weather and climate | Switch **Upper Winds** to aligned tracks to compare wind components at three pressure levels. In **Smoke Spectra**, empty stretches reflect gaps in direct sunlight observations. **Climate Assessment** has a different reference period from Temperature Record. |
| Transport and travel | In **Port Partners**, select Rotterdam and China. Compare direction and empty TEU. Country and coastal partner areas can overlap. **Rail Recovery** measures how much delay a train gained or lost at a stop. |
| Geophysics and production | In **Pavlof Array**, compare the six pressure records before and during the event. In **Crop Harvest**, switch from yield to tonnes or hectares and check how FAO classified the selected number. |

Press Enter to engage a panel. For the 34 instrument channels, `A/D` steps through samples, `W/S` selects a field, `F` finds its maximum and `+/-` zooms around the cursor. Click the overview strip to jump across the full series. `V` exchanges the upper graphic for aligned tracks. `T` starts or stops a tour. A recording can contain irregular intervals, so step counts do not measure elapsed time. `p` selects another station, event or target. `X` identifies the source. Crop Harvest and International Tourism use the country controls below.

See [field data and processing](../src/providers/fixtures/observations/README.md) and [all source decisions](source-decisions.md).

## Compare economies

Thirty-three instruments use the same globe, map and charts. Together they cover 238 measures across 217 economies. The table counts each economy with at least one published series for the instrument.

Search for `population_atlas` with `/` and press Enter. Press Enter to engage the instrument. Use `p` to select a country or economy. Click a year on the graph and then select another country on the map. The year stays fixed for that comparison. Press `F` to return to the latest report for the selected measure.

| Library collection | Instrument | What you can examine | Economies |
| --- | --- | --- | ---: |
| People & services | Population Atlas | Population, growth, density, age structure, fertility and urbanization | 217 |
| People & services | Basic Services | Water, sanitation, electricity, clean cooking, internet, fixed broadband and mobile subscriptions | 217 |
| People & services | Health Atlas | Life expectancy, infant and child mortality, health spending, medical staff, hospital beds and childhood vaccination | 217 |
| Work & education | Employment | Labor force, participation, unemployment, youth unemployment and employment by sector | 187 |
| Work & education | Education | Completion, gross enrollment, literacy, children out of school, class staffing and spending | 210 |
| Work & education | Research & Innovation | R&D, researchers, journal articles, resident patent applications and high-tech exports | 209 |
| Land & resources | Land and Food | Forest, farmland, protected areas, cereal yield and production indices | 216 |
| Land & resources | Freshwater Use | Water stress, internal freshwater, sector withdrawals and productivity | 186 |
| Land & resources | Energy Mix | Renewable consumption, electricity generation by source, use per person and energy intensity | 214 |
| Land & resources | Fisheries | Capture, aquaculture, total fisheries production and marine protected areas | 216 |
| Land & resources | Emissions Atlas | Greenhouse gases, carbon dioxide, methane, nitrous oxide and annual PM2.5 exposure | 210 |
| Economy & transport | National Accounts | GDP, growth, inflation, trade and sector contributions | 214 |
| Economy & transport | Trade & Investment | Current account and trade balances, net FDI inflows, gross savings, investment and household consumption | 210 |
| Agriculture | Crop Harvest | FAO production, harvest area and yield for wheat, rice, maize, potato, soybean, sugar cane, coffee and avocado | 190 |
| Trade & traffic | International Tourism | Arrival and departure counts, receipts and spending, and their shares of exports and imports | 208 |
| Economy & transport | Transport Atlas | Carrier traffic, container throughput, rail networks, freight and passengers | 208 |
| Cities & growth | Population Flows | Birth and death rates, net migration and remittances | 217 |
| Cities & growth | City Growth | Urban and rural growth, largest cities and million-person agglomerations | 217 |
| Homes & utilities | Safe Water | Safely managed water, sanitation and handwashing facilities | 200 |
| Food & health | Nutrition | Undernourishment, food insecurity and child growth indicators | 192 |
| Income & banking | Income Shares | Gini index, survey fifths and the international poverty line | 171 |
| Income & banking | Bank Access | Branches, ATMs and surveyed account ownership | 194 |
| Economy & transport | Public Finance | Net lending, central government debt, revenue, expense and interest | 161 |
| Income & banking | Income & Reserves | Income per person, import cover, reserves, debt service and aid | 207 |
| Trade & traffic | Goods Trade | Export and import shares for manufactures, fuels, food, ores and metals | 195 |
| Materials & fuel | Energy Balance | Net imports, fuel use, electricity losses and generation shares | 209 |
| Materials & fuel | Resource Rents | Economic rents from oil, gas, coal, minerals and forests | 214 |
| Agriculture | Farm Inputs | Fertilizer, irrigation, land, cereal output and livestock | 211 |
| Cities & growth | Digital Access | Subscription counts, fixed-line density and internet use by sex | 214 |
| Income & banking | Price Levels & PPP | GDP and household price level indices, constant-PPP GDP and GNI per person and GDP deflator inflation | 213 |
| Health, firms & R&D | Health Spending | Per-capita health expenditure in USD and PPP alongside domestic government, private and out-of-pocket shares | 193 |
| Health, firms & R&D | Demographic Transition | Young and old-age dependency ratios, female and male survival to age 65 and adolescent fertility | 217 |
| Health, firms & R&D | Gender Parity Atlas | Female and male labor-force participation, their ratio, school enrollment gender parity and women in national parliaments | 211 |

`A/D` changes the measure. `W/S` steps through 1990–2025. `+/-` changes economy and `T` plays the years. Drag the globe to rotate it. Click a small chart to choose that measure. `V` switches to a world map with neighboring ranks. When there is room, the map lists the number of reporting economies above it and the lowest and highest values below it, each with its economy code. A second press returns to the globe.

- Color shows rank among economies reporting that measure in the selected year. Ties share a rank. A larger value can mean higher water stress or mortality. Color carries no judgment about performance.
- The large graph covers the selected economy. Growth, inflation and signed balance bars extend from zero. Related charts each use their own scale. On the map the horizontal comparison bars share a zero and one scale for the visible economies.
- **World** shows the published aggregate for the selected measure and year. If absent, **Median** gives equal weight to each reporting economy. Missing reports have no rank. With no reporting economies and no aggregate, the viewer shows **No reports**.
- In **Price Levels & PPP**, both price level indices (US = 100) use Median throughout 1990–2025. GNI per person uses Median in 1990 and 2025. GDP per person and the GDP deflator have World values every year. GDP and GNI per person use constant 2021 international dollars.
- In **Gender Parity Atlas**, female and male labor-force participation and their ratio are modeled ILO estimates. School enrollment uses the UNESCO Gender Parity Index (`GPI = 1` at parity), while women in national parliaments is an IPU legislative seat share rather than executive or local representation.
- **Fisheries** production series share FAO inputs. Total production includes capture and aquaculture. WDI aquaculture covers harvest for consumption, including aquatic plants and excluding ornamentals.
- A place appears when it has data for at least one measure. A gap stays blank even if another economy or nearby year has data. The same-year comparison can therefore be empty. See the [104 original WDI definitions](atlas-indicators.md), the [30 additional FAO and UN Tourism measures](../src/providers/fixtures/observations/README.md#production-transport-and-energy), the [84 Atlas Explorer WDI measures](../src/providers/fixtures/observations/world-series.md), the [5 Atlas Horizons WDI measures](../src/providers/fixtures/observations/horizon-series.md) and the [5 Atlas Wave 5 WDI measures](source-decisions.md#atlas-wave-5--currents).

Read the units with each measure. ILO youth unemployment covers ages 15–24 and uses the youth labor force as its denominator. Gross enrollment can exceed 100% because pupils outside the official age range count. Gross savings covers the whole economy. Energy intensity uses megajoules per 2021 purchasing-power-adjusted dollar of GDP. The greenhouse gas series exclude land use, land-use change and forestry. Annual PM2.5 exposure and the current US AQI in Air Quality use different units and periods.

**Land & resources** also appears in Earth & Physics. Freshwater Use appears under Rivers & basins, Energy Mix under Power grid and National Accounts under Production & GDP. Find Transport Atlas through Aviation, Land & rail, Freight & supply or Ports & canals. Employment also appears under Economy & transport, Education under People & services, and Research & Innovation and Trade & Investment under Production & GDP. Fisheries shares Ocean climate & life with Ocean Sections. Each route opens the same widget.

## Read a monthly record

| Instrument | Where to find it | Measurements |
| --- | --- | --- |
| Temperature Record | Heat & sea level and Ocean climate & life | Global and hemispheric anomalies for land and ocean together, land air or sea surface, 1850–2025 |
| Country Climate | Heat & sea level and Land & resources | Temperature, precipitation, wet days, ground frost and mean daily lows and highs for 291 named areas plus All land, 1901–2025 |
| Sea Level Record | Heat & sea level and Tides & waves | Monthly mean sea level, mean high water or mean low water at 30 gauges with records within 1900–2025 |
| Sunspot Cycle | Sun & eclipses and Space weather | Monthly SWPC sunspot number and its smoothed series, beginning in 1997 |

Each ridge runs from January to December. The highlighted profile is the selected year. The lower chart shows the chosen month over the full record and marks the span visible above. Click that chart to jump to a year. Drag the ridges to rotate them or press `V` for a calendar. Click a calendar cell for its exact month and year.

`A/D` selects a series, `W/S` changes year and `+/-` changes month. Temperature Record and Country Climate also offer the publisher’s annual series. `p` selects a hemisphere, area or station. `T` plays the record and `F` returns to the most recent published reading.

In **Country Climate**, press `V` to spot months that stand out for the selected area. Each calendar cell compares a month with its own 1991–2020 mean. The lower chart keeps the original values with a gold reference line. Annual values come directly from [CRU-CY](country-climate.md). Rainfall, wet days and ground frost use annual totals.

**Temperature Record** uses a 1961–90 reference period. The uncertainty ribbon uses published 95% bounds for the blended and land series and total uncertainty for sea surface temperatures. Ensemble spread alone misses uncertainty components shared across members.

Water levels use each gauge’s local mean sea level. Compare changes within a gauge. Two ports do not share a common vertical origin.

**Sunspot Cycle** shows SWPC’s centered 13-month smoother derived from monthly observations. It requires six months on either side, so it ends earlier. The smoother is neither an independent observation nor a model prediction. [Source notes and rebuild instructions](../src/providers/fixtures/atlas/README.md)

## Explore ocean sections and stellar spectra

### Ocean Sections

Open **Currents & ice** or **Ocean climate & life**, choose Ocean Sections and press `p` to search 47 survey lines. The [GO-SHIP Easy Ocean archive](https://zenodo.org/records/16991635) covers 208 occupations across five oceans. Try **P16** in the Pacific. Pick a column, then press `F` to revisit the same section on the next survey.

- Use `A/D` for temperature (°C, ITS-90), practical salinity (PSS-78) or dissolved oxygen (µmol/kg). Changing fields skips unavailable measurements. Changing surveys skips visits missing the active field. Colors use the same range across visits for a given line and field.
- Move across the section with `+/-` and down or up in pressure with `W/S`. Pressure increases downward in decibars. The profile on the right follows the selected column. `V` switches between the top 1,000 dbar and the full 6,500 dbar range.
- Click a cell, the profile or a survey tab. `T` sweeps across the line. The survey month is the median reported time. The globe shows the nominal section. The section uses sampled points from the gridded product, so the line can differ from the ship's route. Blank cells have no usable value.

### Stellar Spectra

Search **Deep space** for Stellar Spectra. Press `p` to choose among 159 targets in the [Spitzer Atlas of Stellar Spectra](https://irsa.ipac.caltech.edu/data/SPITZER/SASS/overview.html). Try **WR 2**. The lower curve shows measured flux density and its uncertainty in janskys. Wavelength is in micrometres. Color encodes infrared wavelength for display.

- Step through bins with `A/D`. Change stars with `W/S` to keep the nearest available wavelength. `F` finds peak flux, `+/-` zooms up to 16× and `T` scans the spectrum.
- The upper ridges show five entries in catalog order. Each uses its own flux range to reveal shape. Compare measured flux in the lower chart. Press `V` to expand it. Click a ridge to change stars, the chart to inspect a sample or the strip to jump across the full range.
- For a side-by-side view, mark two stars with `F3` in Places and press Enter to review the new desk.

## Follow the next 48 hours

Engage **Weather** and press `V`. Move the time cursor with `A/D` or click the chart. `F` returns to the first forecast hour. Use `W/S` to compare configured cities, `T` to lock or resume city rotation, and `V` to return to the daily cards.

All tracks share the city's local time. The first set shows temperature, precipitation probability, wind with a gust trace, and UV index. The selected hour includes precipitation in millimetres.

Use `+/-` to switch to **Sky** at the same hour. Read total cloud cover alongside low, middle and high layers. These overlap, so their percentages do not add up to total cover. Check relative humidity at two metres, visibility in kilometres, dew point against air temperature in °C, and surface pressure in hPa. Compact tiles prioritize the first tracks.

[Open-Meteo](https://open-meteo.com/en/docs) provides both sets in the existing request for current conditions and daily forecasts. Older cache entries may be missing the new fields until the next refresh.

## How the atlas was screened

The **26 December 2026** QA update retains all 10,513 research identifiers from 24 December. It adds a 40-section measurement guide and reconciles the catalogue with v1.18.0. Its authority directory, overlap audits, readiness reviews and later corrections inform selection without adding to that count. For example, the ocean viewer uses the corrected 2025 release, Sea Level Record keeps the local reference for each gauge, and Deep Time Oceans retains proxy archives without model simulations. Some entries describe a variable, others an agency, a regional edition, a paper or an entire data portal. A feed is a good fit when it adds a distinct comparison, has a usable time or geographic axis and has traceable definitions, units, rights and gaps. A new variable or station can often use an existing view.

| Atlas section | Entries | Decision |
| --- | ---: | --- |
| Water and oceans | 1,588 | Ocean Heat & Salt and Deep Time Oceans join groundwater, bottle profiles, sinking flux, gauges, reefs, buoys and sections. Operational tides stay in the live viewer. |
| Atmosphere and space | 1,872 | Common Era Climate, Snow Cover and global Methane & Nitrous Oxide join hourly weather, stations, upper air, Pacific Bands and climate records. |
| Earth and biosphere | 1,999 | Global Glacier Mass complements individual Glacier Balance histories. Farm Inputs, Material Cycles and Resource Rents keep flows distinct from economic value. |
| Society and economics | 1,857 | Country charts use the same controls across 238 measures including Price Levels & PPP, Health Spending, Demographic Transition and Gender Parity Atlas. Consumer Prices, Housing Space, Green Economy, Municipal Waste, R&D Intensity, US Business Dynamics, Retail Energy Prices, Air Passenger Volume and commodity benchmarks retain their own periods, denominators and units. |
| Civic places and mobility | 1,540 | Cultural Work joins rail volumes, travel and freight modes, NUTS 2 Guest Nights and Daylight. |
| Specialist science | 1,644 | Daylight uses published sunrise definitions. Spitzer spectra and CALSPEC stars retain their own wavelength coverage and uncertainty fields. |
| Supplemental sources | 13 | Atomic Lines and Merger Waves use separate views of the same measured-series engine. Digital Access expands the internet and telephone indicators in Basic Services. |

The second pass added 44 matched entries and identified the Kepler light curves already in Transit Lab. The third pass (24 December) added 9 newly matched identifiers and updated `SOC-15` and `SOC-18` to cross-reference Price Levels & PPP and Consumer Prices, while keeping compatibility with the 22 December edition. `SCI-04` supplies the atomic spectroscopy use case. The viewer uses the NIST Handbook’s Strong Lines subset. `SCI3-36` supplies the rise and twilight definitions. Daylight calculates the times locally. The public finance, nutrition and travel entries identify measurements, so their periods and units can differ from the atlas proposals. Bank Access draws on Findex and WDI. Home Heating, Housing Space, Green Economy and Resource Rents are adjacent measurements from the reviewed Eurostat and WDI releases. Monthly stays let you inspect seasonality, but the viewer does not compute the separate `126` concentration statistic.

The [indexer](../tools/triage_atlas.py) finds chapters by heading, compares every section with the document’s summary table and checks that each source ID is unique. Run it from a checkout to regenerate the full list locally. The report retains the source line, an excerpt, links, exact matches in the [source index](feed-survey.csv) and suggested destinations.

| Decision | Entries | How to use it |
| --- | ---: | --- |
| Selected family | 128 | Products or measurements feeding the implemented views. An original agency and a WDI series can cover the same measurement. |
| Existing coverage | 18 | A specific product or measurement already appears in an existing channel. See scope below. |
| Topic overlap | 5,691 | Topic matches alone give insufficient evidence of a distinct compatible series. |
| Discovery only | 1,154 | Catalogs, gazetteers and portals aid discovery. |
| No clear fit | 3,522 | The description does not establish a clear fit. |

The last three decisions use text matching. They do not represent individual tests of every endpoint. For example, `DIG-02` and the ITU internet-use measurement both lead to Basic Services. The `ATM-130` gridded HadCRUT entry overlaps the series behind Temperature Record. The [source decisions](source-decisions.md) document the results for the atlas and regional candidates, including the Blackwall Peak measurements, the separation of wave spectra from bulk observations and the seven Horizon candidates excluded after live verification.

### Selected families

<details>
<summary>Find a channel by atlas identifier across all 128 selected entries</summary>

Each row points to the channel or channels that use the measurement. For coverage dates, units and the exact provider, open a channel and press `X`.

| Channel | Atlas identifiers |
| --- | --- |
| Argo Profiles | WAT-41 |
| Atomic Lines | SCI-04 |
| Bank Access | CS-Z13 |
| Basic Services | DIG-01, DIG-02, SOC-69, SOC-70 |
| Basic Services / Digital Access | SOC-95, SOC-96, SOC-97 |
| Basic Services / Safe Water | SOC-81, SOC-82 |
| City Growth | CIV-07 |
| Climate Assessment | ATM-CAN004 |
| Coastal History | WAT-51 |
| Commodity Prices | SOC-52, SOC-53, SOC-54, SOC-55, SOC-56, SOC-57 |
| Common Era Climate | ATM-CAI006 |
| Consumer Prices | SOC-19 |
| Coral Thermal Memory / Reef Heat | WAT-60 |
| Country Climate | ATM-CAL031 |
| Cultural Work | CIV-51 |
| Daylight | CIV-02, CIV-03, SCI3-36 |
| Deep Time Oceans | CW-AGGARCH55-01, CW-AGGARCH56-02 |
| Education | SOC-84, SOC-85, SOC-86, SOC-87, SOC-88, SOC-89 |
| Emissions Atlas | E120 |
| Employment | SOC-26, SOC-27, SOC-28, SOC-29, SOC-32 |
| Energy Balance | SOC-64 |
| Energy Mix | SOC-67, SOC-68, SOC-71 |
| Energy Mix / Energy Balance | SOC-65 |
| Fisheries | WAT-62 |
| Freight Modes | CIV-40 |
| Freshwater Use | WAT-37 |
| Glacier Balance | E30 |
| Global Glacier Mass | E31 |
| Goods Trade | SOC-49, SOC-50 |
| Green Economy | CW-AT-004 |
| Groundwater | WAT-03 |
| Guest Nights | 125, CIV-III-43 |
| Health Atlas | SOC-08, SOC-73, SOC-75, SOC-78, SOC-79 |
| Income & Reserves | SOC-108, SOC-16, SOC-46 |
| Income Shares | SOC-102, SOC-103 |
| International Tourism | 121, 122 |
| Lake Seasons | W3-063 |
| Lake Seasons / Great Lakes Ice | W3-064 |
| Land and Food / Crop Harvest / Farm Inputs | E62 |
| Material Cycles | 176, 178, CW-AS-001 |
| Merger Waves | SCI-06 |
| National Accounts | SOC-13, SOC-14, SOC-17 |
| National Accounts / Consumer Prices | SOC-18 |
| National Accounts / Price Levels & PPP | SOC-15 |
| Nutrition | CS-Z35, SOC-76 |
| Ocean Heat & Salt | CW-DEPTHAGGREGATE1-001 |
| Ocean Production | W4-033 |
| Ocean Sections | W4-030 |
| Pacific Bands | ATM-46 |
| Population Atlas | SOC-01, SOC-02, SOC-03, SOC-05, SOC-10 |
| Population Atlas / City Growth | SOC-09 |
| Population Flows | SOC-06, SOC-07 |
| Price Levels & PPP | CS-Z01 |
| Public Finance | SOC-42, SOC-43, SOC-44, SOC-45 |
| Rail Volumes / Freight Modes | CIV-16 |
| Research & Innovation | SOC-91, SOC-92 |
| River Seasons | WAT-05 |
| Safe Water | SOC-83 |
| Sea Level Record / Waterway Levels | WAT-49 |
| Sinking Particles | W4-032 |
| Smoke Spectra | ATM-199 |
| Stellar Spectra | SCI-C-A26 |
| Sunspot Cycle | SPC-01 |
| Temperature Record | ATM-CAN008, ATM-CAN030, ATM-CAN031 |
| Trade & Investment | SOC-24, SOC-47, SOC-48, SOC-51 |
| Transport Atlas | CIV-35, CIV-39 |
| Travel Modes | CIV-61 |
| Travel Modes / Freight Modes | CIV-15 |
| Upper Winds | ATM-23, ATM-24 |
| Wave Spectrum Replay / Wave Compass | WAT-46 |
| Weather / hourly | ATM-11 |
| Weather Diary | ATM-14 |

</details>

### Existing coverage

The 18 matches below identify the part of each atlas entry that is already usable. A match does not imply coverage of every variable, date or area the agency publishes.

| Atlas identifiers | Where to look | Covered portion |
| --- | --- | --- |
| SPC-14 | [Transit Lab](../src/providers/fixtures/transit/README.md) | Kepler Q2 photometry of two systems from MAST. |
| WAT-01, WAT-04, WAT-06, WAT-07, W3-017, W3-021 | [River Gauges & Lakes](../src/providers/fixtures/river/README.md) | USGS, Canadian hydrometric stations, England’s Environment Agency, France’s Hub’Eau, Rijkswaterstaat and ČHMÚ. Search by river, station or gauge code. |
| WAT-02 | [River Valley Replay](../src/providers/fixtures/merced/README.md) | Approved USGS daily mean flows for matching four-month windows. The peak shortcut finds the largest daily mean. |
| WAT-26 | [SWOT Water Levels](../src/providers/fixtures/lake_heights/RIVERS.md) | RiverSP heights and widths for 128 reaches. |
| WAT-45 | [Wave Watch](../src/providers/fixtures/coastal/README.md) | NDBC standard meteorological observations. Select Wave Compass for direction by frequency. |
| WAT-53 | Polar Ice | NOAA/NSIDC Sea Ice Index v4 concentration and extent. |
| ATM-15 | [Soil Pulse](../src/providers/fixtures/soil_pulse/README.md) | USCRN Hourly02 station reports. |
| ATM-130 | [Temperature Record](../src/providers/fixtures/atlas/README.md#temperature) | Regional HadCRUT5 aggregates, with uncertainty. The full raw grid is outside this view. |
| E80 | [River Valley Replay](../src/providers/fixtures/merced/README.md) and [Snowpack Replay](../src/providers/fixtures/sierra_snow/README.md) | USGS 3DEP terrain behind the instrument data. |
| SPC-02, SPC-06, SPC-04 | Solar Activity and Auroral Oval | Observed and forecast Kp, propagated solar wind and SWPC OVATION probability. |
| SCI-02 | [Collision Spectrum](../src/providers/fixtures/collision/README.md) | CERN CMS Run2010B dimuon event sample and mass bins. |

The row export gives separate identifiers to civic lists that restart their numbering. A matching URL can point to a shared portal. Check the specific product before treating it as a duplicate.

```sh
python3 tools/triage_atlas.py ~/Downloads/cybercenter-global-data-atlas.md
mkdir -p target
python3 tools/triage_atlas.py ~/Downloads/cybercenter-global-data-atlas.md --rows > target/atlas.tsv
```
