//! Channel metadata is declared once here. A collection may have multiple
//! parents, and an instrument may be a member of several collections.
//! Never use a view path or a display title as a persistent identity.

mod search;
pub use search::{Match, search, search_channels};
pub use worlddata_catalog as worlddata;

macro_rules! topics {
    ($($name:ident => $label:literal,)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Topic { $($name,)+ }
        impl Topic {
            pub const ALL: &'static [Self] = &[$(Self::$name,)+];
            pub const fn rust_ident(self) -> &'static str {
                match self { $(Self::$name => stringify!($name),)+ }
            }
            pub const fn label(self) -> &'static str {
                match self { $(Self::$name => $label,)+ }
            }
        }
    }
}

topics! {
    Weather => "Weather & Climate",
    Ocean => "Ocean",
    Waterways => "Rivers, Lakes & Coasts",
    Earth => "Earth & Physics",
    Space => "Space",
    Logistics => "Logistics",
    Energy => "Energy & Markets",
    Society => "World & Society",
    Daily => "Cities & Daily Life",
    Network => "Network & Security",
    Systems => "Systems & Ops",
    Signals => "Audio & Radio",
    Visuals => "Visuals & Terminal",
    Planet => "Planet Records",
    Transition => "Transition & People",
}

macro_rules! collections {
    ($($name:ident => $label:literal, [$($parent:ident),+], $lead:ident, $aliases:literal,)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Collection { $($name,)+ }
        impl Collection {
            pub const ALL: &'static [Self] = &[$(Self::$name,)+];
            pub const fn label(self) -> &'static str {
                match self { $(Self::$name => $label,)+ }
            }
            pub const fn parents(self) -> &'static [Topic] {
                match self { $(Self::$name => &[$(Topic::$parent),+],)+ }
            }
            pub const fn lead(self) -> Kind {
                match self { $(Self::$name => Kind::$lead,)+ }
            }
            const fn aliases(self) -> &'static str {
                match self { $(Self::$name => $aliases,)+ }
            }
        }
    }
}

// Directory order, parent topics, overview lead, and shared search terms.
collections! {
    Forecast => "Forecast & storms", [Weather], Weather, "forecast storms hurricane cyclone meteorology",
    Stations => "Weather stations", [Weather], WeatherDiary, "station temperature precipitation wind weather climate",
    RiverSystems => "River networks", [Waterways], RiverGauge, "river gauge discharge water flow stage watershed",
    Melt => "Snow, soil & wells", [Waterways], CanadianSnow, "snow depth runoff soil moisture snowpack",
    GreatLakes => "Lakes & channels", [Waterways], ErieReplay, "great lakes ice lake monitoring waterway levels",
    CoastHistory => "Coastal records", [Waterways], CoastalHistory, "datums water level shore coastline coastal tides sea level",
    LandMotion => "Crust & field", [Earth], PacificMagnetics, "geomagnetic deformation motion field fault gps",
    Farming => "Agriculture", [Society, Energy], CropHarvest, "farming growing crop land food harvest agriculture",
    MarineSensors => "Ocean instruments", [Waterways], OceanSections, "marine oceanography seabed section profile sea observatory",
    Waves => "Wave observations", [Waterways], WaveCompass, "ocean waves direction sea tsunamis surface swell tide",
    Generation => "Grid operations", [Energy], GridWeek, "power generation electric grid electricity regional mix energy storage",
    AirQuality => "Air quality", [Weather], AirQuality, "air airborne aerosols",
    WaterIce => "Water & ice", [Weather], RiverGauge, "snowpack water hydrology cryosphere",
    Climate => "Climate records", [Weather], CarbonHelix, "climate records atmosphere history",
    LongRecords => "Heat & sea level", [Weather, Planet], TemperatureRecord, "climate history warming sea level temperature records",
    Shipping => "Shipping", [Ocean, Logistics], OceanCargo, "ship ships vessel vessels cargo boat boats tanker port maritime nautical ais freight sea transport",
    Ports => "Ports & canals", [Ocean, Logistics], GatunReplay, "nautical port container canal maritime cargo port traffic trade",
    Tides => "Tides & waves", [Ocean], Coastal, "tide wave surf swell buoy coastal",
    Currents => "Currents & ice", [Ocean], OceanDrifters, "current drift ice oceanography",
    OceanClimate => "Ocean climate & life", [Ocean], CoralThermalMemory, "reefs ocean heat coral climate fish water warming sst sea surface temperature",
    Seafloor => "Seafloor & hazards", [Ocean], CanyonRelief, "subsea tsunami ocean floor",
    Geohazards => "Geohazards", [Earth], Seismology, "earthquake quakes tectonics volcano volcanic",
    EarthObservation => "Earth observation", [Earth], EarthContactSheet, "geophysics planet earth earth science",
    Terrain => "Terrain & water", [Earth], RiverGauge, "land geology bathymetry",
    Hydrology => "Rivers & basins", [Earth], Gravis, "water river rivers lake lakes reservoirs hydrology storage basin soil",
    Particles => "Particles & radiation", [Earth], Collision, "particles detector radiation physics laboratory",
    Orbit => "Orbit & missions", [Space], Satellites, "satellite satellites mission spacecraft spaceflight",
    Sun => "Sun & eclipses", [Space], Solar, "solar sun eclipse eclipses",
    SpaceWeather => "Space weather", [Space], AuroralOval, "solar wind magnetosphere aurora",
    SolarSystem => "Solar system", [Space], Moon, "planet planets moons asteroid meteor bolide lunar",
    Exoplanets => "Exoplanets", [Space], ExoplanetAtlas, "exoplanet extrasolar planetary transit",
    DeepSpace => "Deep space", [Space], Supernova, "stars galaxy astronomy astrophysics black hole",
    Aviation => "Aviation", [Logistics], Flights, "plane planes flight flights aircraft air traffic transport passengers carried aviation scheduled non-scheduled",
    Land => "Land & rail", [Logistics], RailReplay, "rail road train transport crossings",
    Supply => "Freight & supply", [Logistics], PortFlow, "freight cargo supply goods fuel",
    Trade => "Trade & traffic", [Society, Logistics], PortPartners, "trade container freight commerce transport international import export",
    Power => "Power grid", [Energy], GridPulse, "power electricity generation grid",
    Output => "Production & GDP", [Energy], RealGdpExpenditure, "economic activity economy output production GDP energy fuels",
    Markets => "Markets", [Energy], Stocks, "market finance financial bonds investing",
    People => "People & services", [Society], PopulationAtlas, "country international world indicators population living conditions",
    Resources => "Land & resources", [Society], LandUse, "country resources sustainability agriculture water energy",
    Learning => "Work & education", [Society], Employment, "jobs work labor workforce schools learning research universities",
    Commerce => "Economy & transport", [Society], NationalAccounts, "country national economy indicators trade transportation",
    Materials => "Materials & fuel", [Energy], EnergyBalance, "commodity mineral fuel resource inputs supply raw materials recycle",
    DaySky => "Sky & daylight", [Daily], Daylight, "today local sky forecast outdoors twilight",
    Cities => "Cities & growth", [Daily], CityGrowth, "places residents demographics development urban growth digital",
    Homes => "Homes & utilities", [Daily], HomeHeating, "home utilities public services sanitation household access",
    Livelihoods => "Income & banking", [Daily], IncomeShares, "household income economy jobs bank money",
    Food => "Food & health", [Daily], Nutrition, "food diet health harvest nutrition",
    Journeys => "Travel & stays", [Daily], GuestNights, "mobility travel accommodation visits tourism holiday",
    LocalNetwork => "Local networks", [Network], LanReef, "lan sockets subnet local network",
    Internet => "Internet infrastructure", [Network], BgpStorm, "internet backbone routes routing ntp",
    Domains => "Domains & trust", [Network], Whodis, "domains certificates certificate dns",
    Threats => "Threats", [Network], Threats, "security threat attacks",
    Host => "Host", [Systems], System, "computer hardware machine operating system",
    Fleet => "Fleet & containers", [Systems], FleetRack, "servers containers docker fleet",
    Logs => "Logs & tracing", [Systems], Logs, "log logs traces tracing",
    Services => "Services & releases", [Systems], StatusDeck, "services status release software versions",
    Probes => "Probes & alerts", [Systems], PulseLog, "monitoring probe alerts time",
    Audio => "Audio", [Signals], Scope, "audio sound spectrum frequency",
    Radio => "Radio", [Signals], RfFoundry, "radio rf frequencies antenna",
    Visualizers => "Visualizers", [Visuals], Starfield, "visualizers visual effects animation",
    Streams => "Code & streams", [Visuals], Code, "code bytes streams hacker",
    TextArt => "Text art", [Visuals], Randomart, "ascii text typography art",
    Terminal => "Terminal tools", [Visuals], Manuals, "terminal tools console",
    HeatBudget => "Ocean heat & ice", [Planet], OceanHeat, "ocean heat salinity glacier mass balance snow cover sea ice cryosphere",
    DeepTime => "Deep time", [Planet], CommonEra, "paleoclimate common era pages2k deep time cenozoic benthic sea level ice core",
    PlanetaryPulse => "Planetary benchmarks", [Planet], TempBenchmarks, "global temperature hadcrut gistemp noaa globaltemp greenhouse radiative forcing aggi sea ice nsidc ocean ph acidification aloha methane nitrous oxide ch4 n2o mole fraction",
    CleanTransition => "Energy & circularity", [Transition], RenewableShares, "renewables clean energy solar wind waste recycling circular green economy eurostat retail electricity gas household prices",
    HumanPulse => "Health, firms & R&D", [Transition], HealthSpending, "health spending out of pocket dependency ratio aging demography fertility r&d innovation startups business dynamics gender parity women parliament labor schooling",
}

/// Capabilities, independent of the status of a particular observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Feed,
    Archive,
    Hybrid,
    Local,
    Visual,
    Reference,
}

impl Source {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Feed => "FEED",
            Self::Archive => "ARCHIVE",
            Self::Hybrid => "FEED + ARCHIVE",
            Self::Local => "LOCAL",
            Self::Visual => "VISUAL",
            Self::Reference => "REFERENCE",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct InstrumentSize {
    pub compact: (u16, u16),
    pub graphics: Option<(u16, u16)>,
}

const COMPACT: InstrumentSize = InstrumentSize {
    compact: (24, 8),
    graphics: None,
};
const TEXT: InstrumentSize = InstrumentSize {
    compact: (18, 6),
    graphics: None,
};
const fn graphic(width: u16, height: u16) -> InstrumentSize {
    InstrumentSize {
        compact: (24, 7),
        graphics: Some((width, height)),
    }
}

#[derive(Debug)]
pub struct Channel {
    pub key: &'static str,
    pub title: &'static str,
    pub short: &'static str,
    pub description: &'static str,
    pub collections: &'static [Collection],
    pub aliases: &'static str,
    pub source: Source,
    pub size: InstrumentSize,
}

// Shared instruments keep their source notes alongside their data. A new
// group inherits its family's documentation in the Places export.
macro_rules! archive_notes {
    (records::$group:ident) => {
        "observations"
    };
    (world::CROPS) => {
        "observations"
    };
    (world::TOURISM) => {
        "observations"
    };
    (world::PRICES) => {
        "observations"
    };
    (world::HEALTH_SPENDING) => {
        "observations"
    };
    (world::AGE_DEPENDENCY) => {
        "observations"
    };
    (world::GENDER_PARITY) => {
        "observations"
    };
    (world::$group:ident) => {
        "atlas"
    };
    (calendar::$group:ident) => {
        "atlas"
    };
    (spectra::$group:ident) => {
        "atlas"
    };
    (sections::$group:ident) => {
        "atlas"
    };
}

macro_rules! channels {
    ($($kind:ident $(($module:ident $(, $sites:ident)? $(=> $family:ident::$group:ident)?))? => $key:literal, $title:literal, $short:literal,
        [$($collection:ident),+], $source:ident, $size:expr, $aliases:literal, $description:literal;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        pub enum Kind {
            $(#[serde(rename = $key)] $kind,)+
        }
        // Each optional module binds a typed controller, hit test, renderer,
        // sources and keys without a second list of archive names.
        macro_rules! each_observatory {
            ($visit:ident) => { $visit! { $($( $kind => $module $([$sites])? $(=> $family::$group)?, )?)+ } };
        }
        pub(crate) use each_observatory;
        pub const PANELS: &[Kind] = &[$(Kind::$kind,)+];
        static CHANNELS: &[Channel] = &[$(Channel {
            key: $key, title: $title, short: $short,
            collections: &[$(Collection::$collection),+], source: Source::$source,
            size: $size, aliases: $aliases, description: $description,
        },)+];
        impl Kind {
            pub fn shared_archive_directory(self) -> Option<&'static str> {
                match self {
                    $($( $( Kind::$kind => Some(archive_notes!($family::$group)), )? )? )+
                    _ => None,
                }
            }
            pub fn info(self) -> &'static Channel { &CHANNELS[self as usize] }
            pub fn config_key(self) -> &'static str { self.info().key }
            pub fn title(self) -> &'static str { self.info().title }
            pub fn description(self) -> &'static str { self.info().description }
            pub fn short(self) -> &'static str { self.info().short }
        }
    }
}

channels! {
    Stocks => "stocks", "MARKET TAPE", "MARKETS",
        [Markets], Feed, COMPACT, "stocks tickers equities prices shares",
        "Quotes and price history";
    Weather => "weather", "WEATHER", "WEATHER",
        [Forecast, DaySky], Feed, COMPACT, "hourly precipitation uv index gusts current temperature rain wind forecast",
        "Current conditions, 48 hourly forecasts and the seven-day outlook";
    WeatherRadar => "weather_radar", "WEATHER RADAR", "RADAR",
        [Forecast], Feed, COMPACT, "doppler radar hurricane rain storm cyclone",
        "Live Doppler weather radar and tropical cyclone PIP tracker";
    Solar => "solar", "SOLAR ACTIVITY", "SOLAR",
        [Sun, SpaceWeather], Feed, COMPACT, "sun solar flares sunspots",
        "Solar disc and space weather";
    Scope => "scope", "AUDIO ANALYZER", "AUDIO",
        [Audio], Local, COMPACT, "scope oscilloscope microphone music fft waterfall vu",
        "Audio deck: wave, FFT, XY, waterfall, radial, VU, 3D";
    Wireframe => "wireframe", "WIREFRAME", "WIREFRAME",
        [Visualizers], Visual, TEXT, "mesh geometry polyhedron",
        "Parametric mesh";
    Satellites => "satellites", "ORBITAL OBJECTS", "ORBITALS",
        [Orbit], Feed, COMPACT, "satellite iss norad orbital tle",
        "Earth and orbital paths";
    Flights => "flights", "AIR TRAFFIC", "FLIGHTS",
        [Aviation], Feed, COMPACT, "aviation planes jets adsb",
        "World airspace and flight details";
    Threats => "threats", "NETWORK THREATS", "THREATS",
        [Threats], Feed, COMPACT, "cyber network reports",
        "Source reports and NetAPI vectors";
    GlobalThreats => "global_threats", "GLOBAL THREATS", "GLOBAL NET",
        [Threats], Feed, COMPACT, "cyber map world threats",
        "World threat grid, country map, IP stream";
    Seismology => "seismology", "SEISMOLOGY", "QUAKES",
        [Seafloor, Geohazards], Feed, COMPACT, "quake earthquakes seismic tectonic plate fault",
        "Earthquakes, active & subsea volcanoes, tectonic plate shifts";
    System => "system", "SYSTEM TELEMETRY", "SYSTEM",
        [Host], Local, COMPACT, "cpu ram memory disk io usage host processes",
        "CPU, memory, processes and I/O";
    Matrix => "matrix", "MATRIX", "MATRIX",
        [Visualizers], Visual, TEXT, "digital rain glyphs",
        "Falling glyphs";
    Starfield => "starfield", "STARFIELD", "STARFIELD",
        [Visualizers], Visual, TEXT, "stars warp",
        "Depth projection";
    Plasma => "plasma", "PLASMA", "PLASMA",
        [Visualizers], Visual, TEXT, "waves interference",
        "Interference field";
    Opsec => "opsec", "OPSEC MAINFRAME", "OPSEC",
        [Visualizers], Visual, TEXT, "pipes maze mainframe",
        "Mainframe breach: 3D maze, 4D pipes, glitch term, 0-day, onion";
    Coastal => "coastal", "COASTAL SIGNAL", "TIDES",
        [Tides], Feed, COMPACT, "tides forecast sea level coastal gauge noaa norway kartverket queensland australia",
        "Observed and predicted coastal water levels relative to each station's own datum";
    GridPulse => "grid_pulse", "GRID PULSE", "GRID PULSE",
        [Power, Generation], Feed, COMPACT, "gb uk carbon emissions power electricity forecast england scotland wales neso denmark energinet",
        "Great Britain generation mix and regional carbon intensity forecasts in Britain and Denmark";
    WaveWatch => "wave_watch", "WAVE WATCH", "WAVE WATCH",
        [Tides], Feed, COMPACT, "buoy sea swell height",
        "NOAA buoy wave height, dominant period, and direction";
    RiverGauge => "river_gauge", "RIVER GAUGES & LAKES", "RIVER GAUGE",
        [WaterIce, Terrain, Hydrology, RiverSystems], Feed, COMPACT, "rivers water level stream floods lakes gauge runoff gage usgs wsv eccc hubeau discharge france germany canada england australia queensland sweden ireland czechia new zealand switzerland liechtenstein foen netherlands rijkswaterstaat",
        "River flow, stage or lake elevation at selected gauges in the Americas, Europe and Oceania";
    YieldCurve => "yield_curve", "YIELD CURVE", "YIELD CURVE",
        [Markets], Feed, COMPACT, "bonds interest rates treasury maturity",
        "U.S. Treasury daily par yields by maturity";
    AirQuality => "air_quality", "AIR QUALITY", "AIR QUALITY",
        [AirQuality, DaySky], Feed, COMPACT, "air quality smog aqi particles pm25",
        "Modeled air pollution: US AQI and particles";
    StatusDeck => "status_deck", "STATUS DECK", "STATUS DECK",
        [Services], Feed, COMPACT, "outages uptime incidents",
        "Official GitHub, Cloudflare, and npm service status";
    ReleaseRadar => "release_radar", "RELEASE RADAR", "RELEASES",
        [Services], Feed, COMPACT, "npm pypi github tags",
        "Public GitHub stable releases, npm latest tags and recent PyPI uploads";
    Whodis => "whodis", "WHODIS DOMAIN INTEL", "WHODIS",
        [Domains], Feed, COMPACT, "whois dns domain names",
        "Whodis v2 domain investigation: 3D attribution citadel, 6-axis diagnostics radar, DNS/stack & pivot graph";
    AuroralOval => "auroral_oval", "AURORAL OVAL", "AURORA",
        [SpaceWeather], Feed, COMPACT, "northern lights aurora borealis ovation",
        "NOAA OVATION aurora forecast: North & South polar maps + meridian profile";
    EarthContactSheet => "earth_contact_sheet", "EARTH L1 EPIC", "EARTH EPIC",
        [EarthObservation, Orbit], Feed, COMPACT, "nasa satellite earth photos epic",
        "NASA DSCOVR EPIC full-disk sunlit Earth photography, contact sheet & timelapse";
    RadioAbsorption => "radio_absorption", "HF ABSORPTION", "HF RADIO",
        [SpaceWeather, Radio], Feed, COMPACT, "drap shortwave ionosphere",
        "NOAA SWPC D-RAP global HF radio absorption 3D globe, 2D terminator map & band rail";
    FireballArchive => "fireball_archive", "CNEOS BOLIDES", "BOLIDES",
        [SolarSystem], Feed, COMPACT, "meteors fireballs bolides",
        "NASA/JPL CNEOS bolide archive: 3D airburst globe, UTC timeline & atmospheric profile";
    ExoplanetAtlas => "exoplanet_atlas", "EXOPLANET ATLAS", "EXOPLANETS",
        [Exoplanets], Feed, COMPACT, "stars habitable zone",
        "NASA Exoplanet Archive nearby systems (<=15 pc): 2.5D HZ orbits, 3D star map & comparator";
    FlybyDesk => "flyby_desk", "ASTEROID FLYBY", "FLYBY",
        [SolarSystem], Feed, COMPACT, "near earth objects neo asteroids",
        "NASA/JPL CAD close approaches: 3D Earth-Moon NEO corridor, TDB range & hazard matrix";
    Magnetometer => "magnetometer", "MAGNETOMETERS", "MAGNETIC",
        [SpaceWeather, EarthObservation], Feed, COMPACT, "geomagnetic storms magnetic fields",
        "One-minute USGS magnetic field observations in groups of three, with vector paths and changes in nT/min";
    EarthRotation => "earth_rotation", "EARTH ROTATION", "EARTH SPIN",
        [EarthObservation], Feed, COMPACT, "wobble time ut1 pole",
        "USNO/IERS Bulletin A polar wobble gimbal, 3D Chandler helix, UT1-UTC & day length";
    DartTsunami => "dart_tsunami", "DART TSUNAMI", "TSUNAMI",
        [Seafloor, Geohazards, Waves], Hybrid, COMPACT, "tsunami ocean buoys",
        "NOAA NDBC/NCEI DART deep-ocean tsunami buoys, 3D abyssal risers & Tohoku 2011 ref";
    SoundingDesk => "sounding_desk", "RADIOSONDE", "SOUNDING",
        [Forecast, Stations], Feed, COMPACT, "weather balloon upper atmosphere wind",
        "North American and Caribbean 00Z/12Z radiosonde profiles, wind hodograph and 3D wind spiral";
    MarsRelief => "mars_relief", "MARS MOLA 3D", "MARS MOLA",
        [SolarSystem], Archive, COMPACT, "mars terrain olympus mons",
        "NASA MGS MOLA 16-ppd Mars 3D terrain relief (Olympus Mons & Hebes Chasma) + transects";
    EclipseShadow => "eclipse_shadow", "SOLAR ECLIPSE", "ECLIPSE",
        [Sun, DaySky], Archive, COMPACT, "umbra sun corona",
        "NASA/GSFC 3D solar eclipse umbra globe, corona/ring optics & 2027/2024 ground tracks";
    OceanDrifters => "ocean_drifters", "OCEAN DRIFTERS", "DRIFTERS",
        [Currents], Feed, COMPACT, "floats buoys currents gps",
        "NOAA Global Drifter Program regional tracks, a 3D ocean globe and velocity roses";
    SolarButterfly => "solar_butterfly", "SOLAR BUTTERFLY", "BUTTERFLY",
        [Sun], Archive, COMPACT, "sunspot history cycles",
        "NASA Marshall 140-year sunspot butterfly spectrogram, 3D solar magnetic dynamo & cycle lab";
    SaturnOccultation => "saturn_occultation", "SATURN RINGS", "SATURN",
        [SolarSystem], Archive, COMPACT, "cassini rings",
        "Cassini UVIS 3D Saturn ring system optical depth, EUV occultation laser & gap optics";
    SubsurfaceLab => "subsurface_lab", "SUBSURFACE LAB", "SUBSURFACE",
        [SolarSystem], Archive, COMPACT, "mars moon apollo ground radar",
        "Perseverance RIMFAX Jezero 3D GPR trench & Apollo 15/17 lunar borehole thermal lab";
    SocketMatrix => "socket_matrix", "SOCKET MATRIX", "SOCKETS",
        [LocalNetwork], Local, COMPACT, "ports connections pid tcp",
        "2.5D MDF socket patch-bay with NetAPI threat join, PID FD spine & radial port matrix";
    PathPrism => "path_prism", "PATH PRISM", "PATH PRISM",
        [Internet, Domains], Feed, COMPACT, "latency ping jitter dns rdap tls",
        "Drag-orbit 3D path-jitter optical tunnel, split-horizon DNS prism & TLS/RDAP chamber";
    PodForge => "pod_forge", "POD FORGE", "POD FORGE",
        [Fleet], Local, COMPACT, "docker containers cgroups",
        "Concentric hex-cell container honeycomb, Linux cgroup v2 PSI scope & port topology";
    LanReef => "lan_reef", "LAN REEF", "LAN REEF",
        [LocalNetwork], Local, COMPACT, "devices subnet arp",
        "Drag-orbit 3D hexagonal ARP/NDP subnet floor, OUI vendor ledger & new-MAC sonar";
    TraceLab => "trace_lab", "TRACE LAB", "TRACE LAB",
        [Logs], Local, COMPACT, "telemetry spans otlp",
        "OTLP critical-path span engine, interactive latency wind tunnel & kernel lockbreaker";
    LogRadar => "log_radar", "LOG RADAR", "LOG RADAR",
        [Logs], Local, COMPACT, "anomaly logs redaction",
        "Split-horizon 4-lane log burst spectrogram, EWMA+MAD Z-score radar & redacted stream";
    BgpStorm => "bgp_storm", "BGP STORM", "BGP STORM",
        [Internet], Feed, COMPACT, "routes outages routing",
        "RIPEstat BGP/RPKI & IODA v2: 16x16 /8 Hilbert churn matrix & Jacquard AS-path loom";
    PatchGravity => "patch_gravity", "PATCH GRAVITY", "PATCHES",
        [Threats], Feed, COMPACT, "cisa vulnerabilities kev",
        "CISA KEV + FIRST EPSS: 3D stepped exploitation gravity well & munitions cartridge rack";
    TorMesh => "tor_mesh", "TOR MESH", "TOR MESH",
        [Internet], Feed, COMPACT, "relays onion",
        "Tor Project Onionoo: 3D Guard/Middle/Exit torus, circuit chords & Nakamoto ASN gauge";
    CtFrontier => "ct_frontier", "CT FRONTIER", "CT FRONTIER",
        [Domains], Feed, COMPACT, "certificates transparency",
        "Certificate Transparency RFC 6962: 3D binary Merkle pyramid, CA press & xn-- watch";
    MempoolQuarry => "mempool_quarry", "MEMPOOL QUARRY", "MEMPOOL",
        [Markets], Feed, COMPACT, "bitcoin blockchain btc fees",
        "Mempool.space: 3D isometric hydraulic fee-strata block press & confirmation quarry";
    OoniPressure => "ooni_pressure", "OONI PRESSURE", "OONI PRESSURE",
        [Internet], Feed, COMPACT, "censorship connectivity",
        "OONI Explorer: 3D geological censorship fault-plane core samples & test matrix";
    ClockOrrery => "clock_orrery", "CLOCK ORRERY", "CLOCKS",
        [Internet, Probes], Feed, COMPACT, "clock ntp time synchronization",
        "RFC 5905 UDP/123 SNTP chronometer escapement dial, Allan stability & 13-root hex";
    FleetRack => "fleet_rack", "FLEET 42U RACK", "FLEET",
        [Fleet], Local, COMPACT, "machines datacenter servers",
        "Agentless 42U datacenter 3D chassis elevation, NDJSON fleet forge & ToR fabric";
    EhtArray => "eht_array", "EHT VLBI ARRAY", "VLBI",
        [DeepSpace, Radio], Archive, COMPACT, "black hole radio telescope m87",
        "Event Horizon Telescope 2017 M87* (u,v) aperture, live PSF synthesis & 3D baselines";
    CosmicImpact => "cosmic_impact", "COSMIC IMPACT", "COSMIC",
        [DeepSpace, Particles], Hybrid, COMPACT, "cosmic rays neutrons",
        "NMDB neutron monitors & 3D Pierre Auger 25ns Cherenkov air-shower tank cascade";
    HarborClockwork => "harbor_clockwork", "HARBOR BASIN", "HARBOR",
        [Shipping], Feed, COMPACT, "harbour port finland baltic shipping basin marina norway saimaa",
        "Harbor traffic in Finland and Norway from Fintraffic and Kystverket AIS reports";
    GridHum => "grid_hum", "GRID HUM ENF", "GRID HUM",
        [Power, Audio], Local, COMPACT, "mains frequency power hum",
        "Zero-network pure-Rust Goertzel 50/60 Hz ENF phasor synchroscope & deviation spiral";
    GammaLab => "gamma_lab", "GAMMA LAB", "GAMMA LAB",
        [EarthObservation, Particles], Feed, COMPACT, "radiation dosimetry gamma germany bundesland environment bfs odl hko hong kong china",
        "Hourly ambient gamma from German BfS stations and states or the Hong Kong Observatory network";
    RfFoundry => "rf_foundry", "RF FOUNDRY", "RF FOUNDRY",
        [Radio], Local, COMPACT, "sdr tuner rf spectrum",
        "SDR rtl_tcp / wideband I/Q 3D resonant-cavity RF mesa, I/Q constellation & waterfall";
    DsnNow => "dsn_now", "NASA DSN NOW", "NASA DSN NOW",
        [Orbit, Radio], Feed, COMPACT, "nasa deep space network dish antennas",
        "NASA JPL Deep Space Network 3D parabolic Cassegrain dish gantries & -170dBm rack";
    PolarIce => "polar_ice", "POLAR ICE", "POLAR ICE",
        [WaterIce, Currents, HeatBudget], Archive, graphic(76, 27), "sea ice arctic antarctic extent",
        "NOAA/NSIDC paired polar ice concentration, seasonal extent and historical comparison";
    OceanCargo => "ocean_cargo", "OCEAN CARGO RADAR", "CARGO RADAR",
        [Shipping], Hybrid, graphic(91, 27), "cargo shipping routes vessels ships norway maritime sea traffic",
        "Live commercial AIS in Norway and Finland, plus recorded US coastal and Great Lakes vessel traffic";
    CanyonRelief => "canyon_relief", "SEAFLOOR CANYON ATLAS", "CANYONS",
        [Seafloor, Terrain], Archive, graphic(89, 26), "bathymetry seafloor terrain canyon monterey hudson",
        "NOAA ETOPO 2022 relief and linked transects across submarine canyons around the world";
    TransitLab => "transit_lab", "KEPLER TRANSIT LAB", "KEPLER",
        [Exoplanets], Archive, graphic(90, 26), "kepler photometry light curve",
        "NASA Kepler Q2 photometry, per-passage waterfall and phase-folded transit light curves";
    Ridgecrest => "ridgecrest", "EARTHQUAKE RUPTURE REPLAY", "RUPTURES",
        [Geohazards, LandMotion], Archive, graphic(90, 25), "quake earthquake fault ridgecrest aftershocks",
        "USGS finite-fault models and first-week earthquake catalogs from around the world";
    SolarRadio => "solar_radio", "SOLAR RADIO REPLAY", "SOLAR RF",
        [SpaceWeather, Radio], Archive, graphic(88, 25), "sun radio bursts",
        "NASA Wind/WAVES RAD2 3D volumetric RF spectrogram terrain, spectrum & channel history";
    AerosolPrism => "aerosol_prism", "AEROSOL PRISM", "AEROSOL",
        [AirQuality], Archive, graphic(88, 25), "aerosols atmosphere dust",
        "NASA AERONET 3D dispersive optical crystal prism, 5-band AOD pillars & UTC observations";
    GridEclipse => "grid_eclipse", "ECLIPSE GRID REPLAY", "GRID ECL.",
        [Sun, Power], Archive, graphic(88, 25), "electricity energy production",
        "EIA 2024 solar eclipse 3D generation-mix prism bank, signed storage wells & hourly curves";
    WaveSpectrum => "wave_spectrum", "WAVE SPECTRUM REPLAY", "WAVE FFT",
        [Tides, Waves], Archive, graphic(88, 25), "buoy swell sea spectra",
        "Recorded NOAA buoy spectra, frequency slices and swell partitions at multiple wave stations";
    KilaueaPressure => "kilauea_pressure", "VOLCANO INFRASOUND", "INFRASOUND",
        [Geohazards, Audio], Archive, graphic(88, 25), "volcano hawaii alaska eruption infrasound kilauea pressure shishaldin great sitkin",
        "Paired pressure spectra and ten-second amplitude measurements from Hawaii and Alaska";
    CascadiaGps => "cascadia_gps", "GPS DISPLACEMENT REPLAY", "GPS MOTION",
        [LandMotion], Archive, graphic(88, 25), "tectonic displacement slow slip cascadia geodetic gnss",
        "Daily east, north and vertical GPS station displacements across North America in 1999";
    SierraSnow => "sierra_snow", "SNOWPACK REPLAY", "SNOWPACK",
        [WaterIce, Terrain, Melt], Archive, graphic(88, 25), "snow snowpack drought reservoir sierra nevada snotel cascades rocky mountains",
        "Western US terrain and SNOTEL measurements of snow depth and water content for water years 2022 and 2023";
    Wasp39 => "wasp39", "WASP-39B TRANSMISSION", "WASP-39B",
        [Exoplanets], Archive, graphic(88, 25), "transmission spectroscopy exoplanet atmosphere",
        "JWST NIRISS & Hubble WFC3 3D WASP-39b native transmission rails, error crosses & magnifier";
    Supernova => "supernova", "SUPERNOVA COLOR REPLAY", "SUPERNOVA",
        [DeepSpace], Archive, graphic(88, 25), "stars exploding stellar light curve",
        "ZTF Type Ia DR1 3D signed g/r/i supernova photometry chamber, negative baselines & S/N";
    PulseLog => "pulse_log", "WORLD PULSE", "WORLD PULSE",
        [Probes], Local, COMPACT, "pulse log events alerts",
        "Cross-feed alerts and signal bus";
    Moon => "moon", "LUNAR PHASE", "LUNAR PHASE",
        [SolarSystem, DaySky], Feed, COMPACT, "moon lunar phases",
        "Phase and illumination";
    Globe => "globe", "GLOBAL TRACKING", "TRACKING",
        [Orbit, Aviation], Feed, COMPACT, "globe world map earth tracking planet",
        "Orbital, air and network overlays";
    Code => "code", "CODE RAIN", "CODE RAIN",
        [Streams], Visual, TEXT, "program source",
        "Source listing";
    Hex => "hex", "HEX DUMP", "HEX DUMP",
        [Streams], Visual, TEXT, "hexadecimal bytes",
        "Hexadecimal byte stream";
    Logs => "logs", "EVENT STREAM", "EVENTS",
        [Logs, Terminal], Local, TEXT, "events live logs journal",
        "Generated event log";
    Passwords => "passwords", "CIPHER STREAM", "CIPHER",
        [Streams], Visual, TEXT, "passwords generated characters",
        "Character stream";
    Randomart => "randomart", "RANDOMART", "RANDOMART",
        [TextArt], Visual, TEXT, "fingerprint",
        "Fingerprint pattern";
    Banners => "banners", "BANNERS", "BANNERS",
        [TextArt], Visual, TEXT, "letters font",
        "Block lettering";
    Trees => "trees", "PROCESS TREE", "PROCESSES",
        [Host, Terminal], Local, TEXT, "trees tasks top pid processes",
        "Process hierarchy";
    Manuals => "manuals", "MANUAL", "MANUAL",
        [Terminal], Reference, TEXT, "manuals keys keyboard help",
        "Keyboard reference";
    Files => "files", "FILE INDEX", "FILE INDEX",
        [Host, Terminal], Local, TEXT, "directory folders filesystem",
        "File listing";
    Transfers => "transfers", "TRANSFERS", "TRANSFERS",
        [LocalNetwork, Host], Local, TEXT, "throughput bandwidth io upload download",
        "Transfer meters";
    Ascii => "ascii", "ASCII ART", "ASCII ART",
        [TextArt], Visual, TEXT, "spacecraft art",
        "Animated spacecraft";
    Probe => "probe", "CUSTOM PROBE", "PROBE",
        [Probes], Feed, COMPACT, "json http endpoint monitor",
        "Declarative HTTP/JSON metric";
    GatunReplay(gatun_replay, PLACES) => "gatun_replay", "CANALS & LOCKS REPLAY", "CANALS",
        [Ports], Archive, graphic(92, 26), "gatun lake elevation panama canal water transits shipping ship beam drought locks traffic welland saint lawrence seaway montreal illinois ohio mississippi arkansas grain barge lock brittany bretagne france boats",
        "Water levels and monthly vessel counts or grain tonnage in Panama, North America and Brittany";
    PortFlow(port_flow, PLACES) => "port_flow", "PORT CONTAINER FLOW", "CONTAINERS",
        [Ports, Supply], Archive, graphic(88, 25), "los angeles la california freight cargo shipping ship port ports containers imports exports empty teu chile taiwan new zealand japan slovenia singapore hong kong europe quarterly eurostat finland",
        "Monthly or quarterly container volumes in TEU, with direction and load status where reported";
    RailReplay(rail_replay, PLACES) => "rail_replay", "PASSENGER RAIL REPLAY", "RAIL",
        [Land], Archive, graphic(88, 25), "trains train railway railroad finland ic 945 helsinki turku delay digitraffic gps stops",
        "Fintraffic GPS, speeds and scheduled vs recorded station times on ten passenger services";
    BorderReplay(border_replay, PLACES) => "border_replay", "BORDER CROSSINGS", "BORDERS",
        [Land, Supply], Archive, graphic(90, 25), "us customs crossing traffic freight truck rail bts mexico canada border entry trade",
        "BTS inbound crossings at US ports of entry on both land borders in 2019, 2020 and 2025";
    PacificHarbor(pacific_harbor, PLACES) => "pacific_harbor", "PACIFIC HARBOR REPLAY", "PACIFIC",
        [Seafloor, Tides, Waves], Archive, graphic(86, 24), "hawaii kamchatka tsunami tide water level harbor harbour hilo kahului honolulu",
        "One-minute NOAA tide gauge records and relief around Pacific harbors during the July 2025 tsunami";
    ErieReplay(erie_replay, PLACES) => "erie_replay", "GREAT LAKES STORM REPLAY", "LAKE STORM",
        [Tides, WaterIce, GreatLakes], Archive, graphic(88, 25), "great lakes lake erie superior michigan huron ontario seiche storm surge water level toledo buffalo wind gauges",
        "December 2022 storm on all five Great Lakes, with four water gauges per lake and local wind observations";
    TortugasCutaway(tortugas_cutaway, PLACES) => "tortugas_cutaway", "COASTAL LIDAR CUTAWAY", "LIDAR",
        [Seafloor, Terrain], Archive, graphic(92, 26), "garden key dry tortugas florida lidar topobathymetry seafloor reef bathymetry point cloud fort jefferson",
        "NOAA lidar returns and linked sections through coastal terrain, beaches, reefs and shallow water";
    SuperiorIce(superior_ice, PLACES) => "superior_ice", "GREAT LAKES ICE", "LAKE ICE",
        [WaterIce, Currents, GreatLakes], Archive, graphic(88, 27), "great lakes lake superior michigan huron erie ontario st clair winter freshwater glerl freeze ice chart concentration",
        "NOAA ice concentration maps and lakewide totals for the Great Lakes and Lake St. Clair in February 2014 and 2024";
    EnsoReplay(enso_replay) => "enso_replay", "EL NINO THERMAL REPLAY", "EL NINO",
        [Climate, Currents], Archive, graphic(89, 27), "enso el nino niño pacific sst sea surface temperature anomaly",
        "NOAA tropical Pacific sea temperatures and anomalies across three warm seasons";
    CarbonHelix(carbon_helix, PLACES) => "carbon_helix", "CARBON HELIX", "CO2 HELIX",
        [Climate, AirQuality], Archive, graphic(92, 26), "carbon dioxide co2 flask atmosphere mauna loa south pole seasonal",
        "Monthly NOAA flask CO2 observations with four reference stations, 1976-2025 where available";
    IceCore(ice_core, PLACES) => "ice_core", "POLAR ICE CORES", "ICE CORE",
        [Climate, DeepTime], Archive, graphic(88, 25), "epica antarctica dome c greenland vostok deuterium ice age air temperature paleoclimate proxy isotope",
        "Antarctic and Greenland ice cores with separate ice and air ages and site-specific climate indicators";
    PolarSoundings(polar_soundings, PLACES) => "polar_soundings", "OZONE SOUNDINGS", "OZONE",
        [Climate, Stations], Archive, graphic(92, 26), "antarctic ozone hole polar ozonesonde south pole balloon profiles stratosphere ozone watch",
        "Paired NOAA balloon profiles with ozone, temperature and partial columns at eight launch sites";
    Gravis(gravis, PLACES) => "gravis", "GRAVITY WATER ATLAS", "GRAVIS",
        [Hydrology], Archive, graphic(89, 27), "grace gfz gravis water storage river basin drought amazon mississippi murray",
        "GRACE and GRACE-FO water storage anomalies for 100 basins with uncertainty and mission gaps";
    SoilPulse(soil_pulse, PLACES) => "soil_pulse", "SOIL PULSE", "SOIL",
        [Hydrology, Forecast, Melt], Archive, graphic(92, 26), "moisture precipitation rain temperature ground soil uscrn durham tucson drought",
        "Compare storms at paired NOAA stations using hourly rain, soil moisture and temperature at five depths";
    Merced(merced, PLACES) => "merced", "RIVER VALLEY REPLAY", "RIVER REPLAY",
        [Terrain, Hydrology, RiverSystems], Archive, graphic(88, 25), "usgs merced yosemite well water river runoff happy isles pohono streamflow discharge",
        "USGS terrain and paired discharge measurements along US rivers and streams, April-July 2022 and 2023";
    HungaLightning(hunga_lightning) => "hunga_lightning", "HUNGA LIGHTNING REPLAY", "HUNGA",
        [Geohazards, Forecast], Archive, graphic(90, 25), "tonga underwater volcanic eruption umbrella lightning flashes goes glm radio",
        "Radio and GOES-17 optical flash detections during the January 2022 Hunga eruption";
    MigrationRadar(migration_radar, PLACES) => "migration_radar", "NIGHT MIGRATION RADAR", "MIGRATION",
        [EarthObservation], Archive, graphic(92, 26), "bird wildlife migration europe weather radar altitude biological density movement ecology",
        "Aloft bird migration profiles from European weather radars on two nights in October 2016";
    MarsImpact(mars_impact) => "mars_impact", "MARS IMPACT REPLAY", "MARS IMPACT",
        [Orbit], Archive, graphic(86, 24), "mars insight mro hirise impact crater seismic earthquake marsquake planetary seismology",
        "HiRISE crater terrain and three InSight seismic components from the December 2021 Mars impact";
    MarsWeather(mars_weather) => "mars_weather", "JEZERO WEATHER", "JEZERO",
        [Orbit], Archive, graphic(88, 25), "mars weather meda perseverance temperature pressure atmospheric jezero rover planet sols",
        "Perseverance MEDA pressure and air temperatures by local solar time on four Mars sols";
    BatteryClock(battery_clock, PLACES) => "battery_clock", "REGIONAL BATTERY CLOCK", "BATTERIES",
        [Power, Generation], Archive, graphic(87, 26), "ercot texas batteries storage demand solar electricity charging discharge generation energy",
        "EIA hourly battery output, solar generation and demand for 12 US grid regions over two weeks in 2025";
    Collision(collision) => "collision", "COLLISION SPECTRUM", "COLLISIONS",
        [Particles], Archive, graphic(90, 25), "cern lhc cms muon dimuon mass pair particle collider physics j psi upsilon boson",
        "CERN CMS invariant mass spectra and measured muon pair examples from Run2010B";
    SwotWater(lake_heights, PLACES) => "swot_water", "SWOT WATER LEVELS", "SWOT WATER",
        [Hydrology, EarthObservation, GreatLakes], Archive, graphic(88, 25), "lakes lake water level reservoirs rivers reaches hydrocron nasa cnes satellite elevation swot altimetry height surface titicaca victoria",
        "Water surface heights and uncertainty from individual SWOT satellite passes over rivers and lakes";
    CoralThermalMemory(coral_thermal_memory, PLACES) => "coral_thermal_memory", "CORAL THERMAL MEMORY", "CORAL",
        [OceanClimate, Climate], Archive, graphic(64, 18), "noaa coral reef watch puerto rico bleaching degree heating weeks dhw sea surface temperature sst",
        "Two 12-week calendars and an annual overlay of coral heat or sea temperature in 214 reef regions";
    EthanolFlowStock(ethanol_flow_stock, PLACES) => "ethanol_flow_stock", "ETHANOL FLOW AND STOCK", "ETHANOL",
        [Output, Supply], Archive, graphic(64, 18), "eia fuel ethanol production inventory stocks padd energy barrels supply districts",
        "Weekly fuel ethanol output and ending stocks for the US and five supply districts, 2024 and 2025";
    RealGdpExpenditure(real_gdp_expenditure) => "real_gdp_expenditure", "REAL GDP EXPENDITURE", "REAL GDP",
        [Output, Markets], Archive, graphic(64, 19), "bea gross domestic product expenditure demand growth trade exports investment consumption imports government economy",
        "US real GDP growth and contributions from consumption, investment, trade and government over 16 quarters";
    PopulationAtlas(population_atlas, PLACES => world::PEOPLE) => "population_atlas", "POPULATION ATLAS", "POPULATION",
        [People, Cities], Archive, graphic(64, 18), "world bank wdi demography people urban growth population density age pyramid dependency fertility",
        "Compare population, density, urbanization, age groups and fertility across economies since 1990";
    BasicServices(basic_services, PLACES => world::ACCESS) => "basic_services", "BASIC SERVICES", "ACCESS",
        [People, Homes], Archive, graphic(64, 18), "world bank wdi mobile cellular subscriptions sanitation basic drinking water electricity cooking internet broadband access",
        "See how drinking water, sanitation, electricity, clean cooking and internet access have spread";
    HealthAtlas(health_atlas, PLACES => world::HEALTH) => "health_atlas", "HEALTH ATLAS", "HEALTH",
        [People, Food], Archive, graphic(64, 18), "world bank wdi life expectancy health spending gdp infant child mortality doctors nurses midwives hospital beds immunization",
        "Track life expectancy at birth, infant and child mortality and health spending by economy";
    NationalAccounts(national_accounts, PLACES => world::ECONOMY) => "national_accounts", "NATIONAL ACCOUNTS", "ECONOMY",
        [Commerce, Output], Archive, graphic(64, 18), "world bank wdi gdp inflation trade export import industry services agriculture economy growth",
        "Compare GDP growth, inflation, trade and the contributions of agriculture, industry and services";
    EnergyMix(energy_mix, PLACES => world::ENERGY) => "energy_mix", "ENERGY MIX", "ENERGY",
        [Resources, Power], Archive, graphic(64, 18), "world bank wdi power coal renewables hydro nuclear electricity fossil production energy use intensity",
        "Compare renewable energy use, sources of electricity and consumption per person";
    LandUse(land_use, PLACES => world::LAND) => "land_use", "LAND AND FOOD", "LAND USE",
        [Resources, Farming], Archive, graphic(64, 18), "world bank wdi forest arable agriculture farm cereal crops yields food protected areas land use",
        "Follow forest cover, farmland, cereal yields, food and crop production and protected areas";
    WaterUse(water_use, PLACES => world::WATER) => "water_use", "FRESHWATER USE", "WATER USE",
        [Resources, Hydrology], Archive, graphic(64, 18), "world bank wdi water stress scarcity freshwater withdrawal irrigation productivity industry agriculture",
        "Examine water stress, internal freshwater, productivity and withdrawals by sector";
    TransportAtlas(transport_atlas, PLACES => world::TRANSIT) => "transport_atlas", "TRANSPORT ATLAS", "TRANSPORT",
        [Commerce, Aviation, Land, Supply, Ports, Journeys], Archive, graphic(64, 18), "world bank wdi logistics rail freight passenger air port container teu carrier departures",
        "Compare air travel, port container volumes, rail networks and freight by economy";
    Employment(employment, PLACES => world::WORK) => "employment", "EMPLOYMENT", "JOBS",
        [Learning, Commerce, Livelihoods], Archive, graphic(64, 18), "world bank wdi ilo labour labor workforce unemployment jobless youth jobs workers participation industry agriculture services",
        "Compare employment, labor participation and modeled unemployment across economies";
    Education(education, PLACES => world::SCHOOL) => "education", "EDUCATION", "SCHOOLS",
        [Learning, People], Archive, graphic(64, 18), "world bank wdi unesco literacy classroom enrollment enrolment school attainment completion tertiary primary secondary spending teachers",
        "Follow school completion, gross enrollment, pupil ratios and adult literacy";
    Research(research, PLACES => world::SCIENCE) => "research", "RESEARCH & INNOVATION", "RESEARCH",
        [Learning, Output], Archive, graphic(64, 18), "world bank wdi science research and development spending innovation technology patent journals papers exports researchers",
        "Track R&D spending, researchers, articles, patents and high-tech exports";
    Fisheries(fisheries, PLACES => world::FISH) => "fisheries", "FISHERIES", "FISHERIES",
        [OceanClimate, Resources], Archive, graphic(64, 18), "world bank wdi fao fishstat capture fisheries aquaculture farmed fish catch harvest tonnes marine protection waters ocean",
        "Compare capture and farmed fisheries production and marine protection by economy";
    Emissions(emissions, PLACES => world::GASES) => "emissions", "EMISSIONS ATLAS", "EMISSIONS",
        [Resources, AirQuality, Power], Archive, graphic(64, 18), "world bank wdi climate emissions greenhouse gases carbon dioxide co2 methane ch4 nitrous oxide n2o pm2.5 exposure air pollution",
        "Greenhouse gas emissions excluding land use and forestry, plus annual PM2.5 exposure";
    CapitalFlows(capital_flows, PLACES => world::CAPITAL) => "capital_flows", "TRADE & INVESTMENT", "CAPITAL",
        [Commerce, Output], Archive, graphic(64, 18), "world bank wdi economy trade investment balance current account fdi inflow export import deficit surplus consumption savings capital",
        "Compare international balances, direct investment, consumption and savings as shares of GDP";
    TemperatureRecord(temperature_record, PLACES => calendar::TEMPERATURE) => "temperature_record", "TEMPERATURE RECORD", "TEMP HISTORY",
        [LongRecords], Archive, graphic(64, 18), "hadcrut5 hadsst4 crutem5 met office global warming climate change land sea surface temperature anomaly hemisphere",
        "Read global or hemispheric temperature anomalies and uncertainty by year and month from 1850";
    SeaLevelRecord(sea_level_record, PLACES => calendar::SEA) => "sea_level_record", "SEA LEVEL RECORD", "SEA LEVEL",
        [LongRecords, Tides, CoastHistory], Archive, graphic(64, 18), "noaa co-ops relative mean sea level tides coastal gauges monthly high low water",
        "Explore monthly mean sea level, high water and low water relative to each local tide gauge datum";
    CountryClimate(country_climate, PLACES => calendar::COUNTRY) => "country_climate", "COUNTRY CLIMATE", "CLIMATE",
        [LongRecords, Resources], Archive, graphic(64, 18), "cru cy 1901 2025 country territory rain precipitation monthly normals wet days temperature hot cold frost anomalies climate land",
        "Compare a region's monthly climate with 1991-2020 means and trace changes since 1901";
    OceanSections(ocean_sections, PLACES => sections::HYDROGRAPHY) => "ocean_sections", "OCEAN SECTIONS", "SECTIONS",
        [Currents, MarineSensors], Archive, graphic(66, 19), "go ship hydrography ocean sections water mass transect profile salinity oxygen temperature pressure Pacific Atlantic Indian Southern Arctic woce",
        "Inspect GO-SHIP repeat surveys from the surface to 6500 dbar across five oceans";
    StellarSpectra(stellar_spectra, PLACES => spectra::SASS) => "stellar_spectra", "STELLAR SPECTRA", "SPECTRA",
        [DeepSpace], Archive, graphic(64, 18), "spitzer stellar spectra stars infrared spectrum irsa ips sass spectroscopy flux wavelength wolf rayet brown dwarfs",
        "Inspect Spitzer infrared spectra, measured flux and uncertainty for 159 stellar targets";
    ClimateAssessment(climate_assessment, PLACES => records::ASSESSMENT) => "climate_assessment", "CLIMATE ASSESSMENT", "IPCC AR6",
        [LongRecords], Archive, graphic(64, 18), "ipcc ar6 assessment 1850 temperature warming land surface hadcrut5 noaa berkeley kadow",
        "Compare four published temperature analyses and their shared preindustrial reference";
    ArgoProfiles(argo_profiles, PLACES => records::FLOATS) => "argo_profiles", "ARGO PROFILES", "ARGO",
        [Currents, MarineSensors], Archive, graphic(64, 18), "argo floats ocean water profile temperature salinity seawater pressure diving hydrography",
        "Dive through delayed-mode float profiles in the Pacific, Atlantic and Indian oceans";
    StellarStandards(stellar_standards, PLACES => records::STANDARDS) => "stellar_standards", "STELLAR STANDARDS", "CALSPEC",
        [DeepSpace, Particles], Archive, graphic(64, 18), "spectra flux optical infrared vega sirius sun stars calspec calibration wavelength spectrum stis hubble",
        "Read CALSPEC reference spectra and uncertainties on their original wavelength grids";
    WeatherDiary(weather_diary, PLACES => records::DAILY) => "weather_diary", "WEATHER DIARY", "DAILY WX",
        [Stations], Archive, graphic(64, 18), "ghcn daily station weather temperature rain precipitation snow depth usa ncei",
        "Scrub five years of daily highs, lows, precipitation and snow at US stations";
    PotomacGauges(potomac_gauges, PLACES => records::POTOMAC) => "potomac_gauges", "POTOMAC GAUGES", "POTOMAC",
        [RiverSystems], Archive, graphic(64, 18), "river water stage network potomac dc usgs nwps little falls flood flow discharge",
        "Follow nine gauges from Williamsport through Washington into the tidal Potomac";
    WaterwayLevels(waterway_levels, PLACES => records::STRAITS) => "waterway_levels", "WATERWAY LEVELS", "WATERWAYS",
        [GreatLakes, CoastHistory], Archive, graphic(64, 18), "tides sea level harbor surge great lakes connecting channels igld 1985 anchorage cape hatteras detroit",
        "Trace the December 2022 storm through the Great Lakes waterways and compare tidal ranges";
    CanadianSnow(canadian_snow, PLACES => records::SNOW) => "canadian_snow", "CANADIAN SNOW", "CANSWE",
        [Melt], Archive, graphic(64, 18), "canada canadian snow depth pillow canswe snowpack melt water equivalent blackwall",
        "Compare measured snow depth and stored water over two snow seasons in Canada";
    CoastalHistory(coastal_history, PLACES => records::RELATIVE) => "coastal_history", "COASTAL HISTORY", "PSMSL",
        [CoastHistory, LongRecords], Archive, graphic(64, 18), "tide gauge rlr mean sea level coastal anomaly datum land motion uplift subsidence local GPS psmsl",
        "Explore monthly relative sea level against each gauge’s own 1991–2020 reference";
    IslandSoil(island_soil, PLACES => records::ISLANDS) => "island_soil", "ISLAND SOIL", "SCAN SOIL",
        [Melt, Farming], Archive, graphic(64, 18), "tropical moisture Hawaii Puerto Rico SCAN USDA soil sensor hydrology water depth",
        "Compare island soil moisture at measured depths from two to forty inches";
    RiverSeasons(river_seasons, PLACES => records::SEASONS) => "river_seasons", "RIVER SEASONS", "SEASONS",
        [RiverSystems], Archive, graphic(64, 18), "river flow surge snow melt discharge water canada england british columbia fraser hope thames kingston new zealand hutt taita gorge birchville",
        "Compare discharge across matched seasons on the Fraser, Thames and Hutt rivers";
    PacificMagnetics(pacific_magnetics, PLACES => records::FIELDS) => "pacific_magnetics", "PACIFIC MAGNETICS", "PACIFIC MAG",
        [LandMotion], Archive, graphic(64, 18), "geomagnetic storm usgs magnetometers guam hawaii honolulu november G4 quiet solar horizontal field",
        "Compare simultaneous magnetic disturbances at Honolulu and Guam with a quiet day";
    BargePassages(barge_passages, PLACES => records::BARGES) => "barge_passages", "BARGE PASSAGES", "BARGES",
        [Ports, Supply, RiverSystems], Archive, graphic(64, 18), "mississippi arkansas ohio locks inland shipping grain empty loaded barge passage canal cargo usda",
        "Compare loaded and empty barge movements upstream and downstream at three US locks";
    BorderCalendar(border_calendar, PLACES => records::ENTRIES) => "border_calendar", "BORDER CALENDAR", "ENTRY LOG",
        [Land, Trade], Archive, graphic(64, 18), "seasonal availability border port monthly entry bts trucks trains pedestrians crossing traffic canada mexico",
        "Check seven full years of monthly inbound traffic and reporting gaps by border port";
    RailRecovery(rail_recovery, PLACES => records::STOPS) => "rail_recovery", "RAIL RECOVERY", "RECOVERY",
        [Land], Archive, graphic(64, 18), "rail Finland train 106 arrivals departures transit railway recovery delay station digitraffic",
        "Check minutes lost and regained during each stop on seven runs of train 106";
    StateOutput(state_output, PLACES => records::PRODUCTION) => "state_output", "STATE OUTPUT", "STATE GDP",
        [Output, Commerce], Archive, graphic(64, 18), "economic economy GDP by state regional US production BEA industry real manufacturing",
        "Compare real state GDP and five industry series across the US and DC";
    FinnishPorts(finnish_ports, PLACES => records::FINNISH) => "finnish_ports", "FINNISH PORTS", "FIN PORTS",
        [Ports, Trade], Archive, graphic(64, 18), "Finland maritime foreign ports shipping logistics TEU vessels helsinki export import sea container trade",
        "Compare seven years of monthly foreign container traffic at nine Finnish ports";
    PortPartners(port_partners, PLACES => records::PARTNERS) => "port_partners", "PORT PARTNERS", "PARTNERS",
        [Ports, Trade], Archive, graphic(64, 18), "container port maritime partner routes eurostat sea traffic TEU Rotterdam Antwerp Hamburg Barcelona shipping",
        "Follow container flows between reporting ports and trading partner areas by quarter";
    PacificWavefront(pacific_wavefront, PLACES => records::WAVEFRONT) => "pacific_wavefront", "PACIFIC WAVEFRONT", "WAVEFRONT",
        [Waves, Seafloor], Archive, graphic(64, 18), "tsunami 2025 Kamchatka July Hawaii deep pressure buoy DART harbors Pacific residual",
        "Follow the July 2025 tsunami across 25 offshore buoys and 60 coastal gauges on a common UTC axis";
    WaveCompass(wave_compass, PLACES => records::COMPASS) => "wave_compass", "WAVE COMPASS", "BEARING",
        [Waves, MarineSensors], Archive, graphic(64, 18), "NDBC Bering Sea directional spectrum waves compass direction energy density 46035 R1 R2",
        "Read wave density, mean and principal directions across measured frequency bins";
    ByronSpectra(byron_spectra, PLACES => records::BYRON) => "byron_spectra", "BYRON SPECTRA", "BYRON",
        [Waves], Archive, graphic(64, 18), "Australia NSW Byron Bay buoy wave frequency spectrum harmonics Fourier",
        "Inspect the changing relative spectral shape across three Australian buoy deployments";
    CanyonCurrent(canyon_current, PLACES => records::MOORING) => "canyon_current", "CANYON CURRENT", "MOORINGS",
        [MarineSensors, Terrain], Archive, graphic(64, 18), "Monterey canyon current deep mooring velocity sediment 2015 2016 turbidity ocean",
        "Study turbidity, temperature and current speed at a Monterey Canyon mooring";
    ReefHeat(reef_heat, PLACES => records::REEFS) => "reef_heat", "REEF HEAT", "REEFS",
        [MarineSensors, OceanClimate], Archive, graphic(64, 18), "coral heat great barrier reef bleaching warning hot spot degree heating week DHW SST Hawaii Puerto Rico",
        "Read observed heat stress and alert codes for six Pacific, Caribbean and Atlantic reef regions";
    LakeSeasons(lake_seasons, PLACES => records::WINTERS) => "lake_seasons", "LAKE SEASONS", "LAKE ICE",
        [GreatLakes], Archive, graphic(64, 18), "great lakes peak annual ice maximum winter Canada concentration water surface temperature GLSEA basin",
        "Read basin peak weeks and compare daily temperatures and ice across six lakes";
    PavlofArray(pavlof_array, PLACES => records::ARRAY) => "pavlof_array", "PAVLOF ARRAY", "PAVLOF",
        [Geohazards], Archive, graphic(64, 18), "pavlof alaska pressure volcano eruption acoustic infrasound array AVO",
        "Compare the pressure pulse at six microphones around Alaska’s Pavlof volcano";
    FaultGeometry(fault_geometry, PLACES => records::PLANES) => "fault_geometry", "FAULT GEOMETRY", "PLANES",
        [LandMotion], Archive, graphic(64, 18), "earthquake rupture geometry planes FSP slip fault Myanmar New Zealand Turkey Kuril subduction",
        "Rotate four multi-plane rupture models and inspect slip, rake and timing at the modeled centers";
    RadarDisplacement(radar_displacement, PLACES => records::NOTO) => "radar_displacement", "RADAR DISPLACEMENT", "INSAR",
        [LandMotion], Archive, graphic(64, 18), "Japan Noto peninsula SAR InSAR radar surface displacement earthquake fault deformation",
        "Compare modeled motion against two satellite lines of sight on the Noto Peninsula";
    StationMotion(station_motion, PLACES => records::GPS) => "station_motion", "STATION MOTION", "GPS",
        [LandMotion], Archive, graphic(64, 18), "gps geodesy motion JPLM California rapid IGS20 station east north vertical sigma",
        "Scrub five-minute position offsets and their uncertainties at JPLM";
    ZenithDelay(zenith_delay, PLACES => records::TROP) => "zenith_delay", "ZENITH DELAY", "DELAY",
        [Stations], Archive, graphic(64, 18), "atmosphere troposphere delay water vapor gps weather JPLM",
        "Inspect five-minute atmospheric delays, integrated water vapor and temperature";
    GridWeek(grid_week, PLACES => records::ENERGY) => "grid_week", "GRID WEEK", "GRID WEEK",
        [Generation], Archive, graphic(64, 18), "energy grid electricity solar wind germany britain france regional storage battery carbon generation gas",
        "Trace the same week of output and storage in Britain, Germany and twelve French regions";
    MigrationSeasons(migration_seasons, PLACES => records::MIGRATION) => "migration_seasons", "MIGRATION SEASONS", "FLYWAYS",
        [Stations], Archive, graphic(64, 18), "bird migration radar ecology VPTS aloft seasonal air wildlife Europe altitude spring autumn",
        "Compare two days of bird density and radar coverage at five European stations";
    UpperWinds(upper_winds, PLACES => records::WINDS) => "upper_winds", "UPPER WINDS", "WINDS",
        [Stations], Archive, graphic(64, 18), "wind sounding jet stream balloon IGRA weather Hilo Resolute Sapporo",
        "Follow the seasonal shift of upper winds at three pressure levels";
    PolarChronology(polar_chronology, PLACES => records::CORES) => "polar_chronology", "POLAR CHRONOLOGY", "SPICECORE",
        [LongRecords, DeepTime], Archive, graphic(64, 18), "SPICEcore Antarctica ice core climate accumulation age gas nitrate south pole age model",
        "Trace the different ages of ice and trapped gas down a South Pole ice core";
    AtlanticCarbon(atlantic_carbon, PLACES => records::FLASKS) => "atlantic_carbon", "ATLANTIC CARBON", "CO2",
        [AirQuality], Archive, graphic(64, 18), "CO2 flasks carbon dioxide atmosphere Atlantic Azores Terceira Ascension",
        "Check monthly surface CO2 and year-on-year change at two Atlantic islands";
    SmokeSpectra(smoke_spectra, PLACES => records::SMOKE) => "smoke_spectra", "SMOKE SPECTRA", "SMOKE",
        [AirQuality], Archive, graphic(64, 18), "Indonesian smoke palangkaraya 2015 extreme optical depth aerosol haze AERONET wavelength",
        "Inspect high optical depths during September 2015 at Palangkaraya";
    CropHarvest(crop_harvest, PLACES => world::CROPS) => "crop_harvest", "CROP HARVEST", "HARVEST",
        [Farming, Food], Archive, graphic(64, 18), "faostat fao grain cereals agriculture harvest crops production maize wheat sugar cane rice avocado coffee soybean potato yield food",
        "Compare yield, tonnes and harvested area for eight crops by reporting economy";
    InternationalTourism(international_tourism, PLACES => world::TOURISM) => "international_tourism", "INTERNATIONAL TOURISM", "TOURISM",
        [Trade, Aviation, Journeys], Archive, graphic(64, 18), "world bank wdi travel tourism visitors historical arrivals departures receipts traveler",
        "Compare historical UN Tourism visits and spending through 2020";
    SunspotCycle(sunspot_cycle, PLACES => calendar::SUN) => "sunspot_cycle", "SUNSPOT CYCLE", "SUNSPOTS",
        [Sun, SpaceWeather], Archive, graphic(64, 18), "noaa swpc sunspot number solar activity monthly cycle smoothed",
        "Compare monthly and smoothed NOAA sunspot numbers through successive solar cycles since 1997";
    Daylight(daylight, SITES) => "daylight", "DAYLIGHT", "DAYLIGHT",
        [DaySky, Forecast, Sun], Local, graphic(64, 18), "sunrise sunset dusk dawn twilight golden hour nautical civil daylight night sky city local solar altitude sun path timezone",
        "See the Sun's path, daylight hours and twilight for your city and around the world";
    MergerWaves(merger_waves, PLACES => records::CHIRPS) => "merger_waves", "MERGER WAVES", "MERGERS",
        [DeepSpace, Particles], Archive, graphic(64, 18), "LIGO Virgo gravity wave gravitational waves strain chirp black holes binary merger gwosc spacetime spectrogram GW150914 hanford livingston",
        "Compare the frequency sweep in two detectors during ten binary black hole mergers";
    AtomicLines(atomic_lines, PLACES => records::ELEMENTS) => "atomic_lines", "ATOMIC LINES", "ELEMENTS",
        [Particles], Archive, graphic(64, 18), "nist emission spectral chemistry physics hydrogen helium neon strong lines light wavelength photon atomic spectrum ion laboratory",
        "Resolve visible emission lines by wavelength for neutral atoms and singly ionized species";
    PacificBands(pacific_bands, PLACES => records::BASINS) => "pacific_bands", "PACIFIC BANDS", "NINO",
        [OceanClimate, Climate], Archive, graphic(64, 18), "pacific sea surface temperature nino el niño anomaly enso la nina climate monthly oceantemperature ersst",
        "Compare monthly sea temperature and departures from normal across four tropical Pacific regions";
    GlacierBalance(glacier_balance, PLACES => records::GLACIERS) => "glacier_balance", "GLACIER BALANCE", "GLACIERS",
        [Melt, WaterIce], Archive, graphic(64, 18), "wgms cryosphere hydrology water snow mass balance melt ice alps andes worldwide net glaciers",
        "Follow winter gains, summer losses and reported net change through hydrological years";
    Groundwater(groundwater, PLACES => records::WELLS) => "groundwater", "GROUNDWATER", "WELLS",
        [Melt], Archive, graphic(64, 18), "aquifer groundwater water table depth observation wells hydrology USGS US subsurface drought",
        "Explore approved daily depths sampled on the first day of each month at US wells";
    OceanProduction(ocean_production, PLACES => records::BATS) => "ocean_production", "OCEAN PRODUCTION", "PLANKTON",
        [OceanClimate, MarineSensors], Archive, graphic(64, 18), "primary production sargasso plankton carbon photosynthesis productivity bermuda atlantic bats ecology water marine depth",
        "Trace primary production, temperature and salinity through the water column on Bermuda cruises";
    ParticleFlux(particle_flux, PLACES => records::TRAPS) => "particle_flux", "SINKING PARTICLES", "TRAPS",
        [OceanClimate], Archive, graphic(64, 18), "hawaii aloha hot sediment traps flux ocean carbon nitrogen phosphorus biological pump chemistry sinking material",
        "Compare sinking material caught at four depths at Station ALOHA in the North Pacific";
    CommodityPrices(commodity_prices, PLACES => records::BENCHMARKS) => "commodity_prices", "COMMODITY PRICES", "PRICES",
        [Markets, Materials, Farming], Archive, graphic(64, 18), "world bank pink sheet crude brent wti gas coffee gold sugar metal grain copper rice food fertilizer monthly price markets",
        "Compare monthly nominal prices in matching units across eleven international commodity markets";
    GuestNights(guest_nights, PLACES => records::NIGHTS) => "guest_nights", "GUEST NIGHTS", "STAYS",
        [Journeys, Trade], Archive, graphic(64, 18), "eurostat travel stay tourism hotel camping nights resorts european region accommodation leisure visitor holiday resident",
        "Find seasonal peaks in reported overnight stays by country or region";
    RailVolumes(rail_volumes, PLACES => records::PASSENGERS) => "rail_volumes", "RAIL VOLUMES", "RIDERS",
        [Land, Journeys], Archive, graphic(64, 18), "eurostat europe train rail passengers traffic ridership quarterly railway distance",
        "Compare railway passenger counts with passenger distance across European countries";
    TravelModes(travel_modes, PLACES => records::TRAVEL) => "travel_modes", "TRAVEL MODES", "MODES",
        [Journeys], Archive, graphic(64, 18), "eurostat inland modal split passenger km road cars trains buses public transit mobility coach europe transportation",
        "See how much inland passenger distance is covered by car, rail and bus";
    FreightModes(freight_modes, PLACES => records::FREIGHT) => "freight_modes", "FREIGHT MODES", "FREIGHT",
        [Supply, Shipping], Archive, graphic(64, 18), "eurostat freight ship shipping barge waterways inland tonne kilometre ton truck logistics rail cargo europe",
        "Compare the shares of inland freight distance moved by road, rail and water";
    HomeHeating(home_heating, PLACES => records::HEATING) => "home_heating", "HOME HEATING", "HEATING",
        [Homes], Archive, graphic(64, 18), "eurostat warmth energy poverty household european affordability income winter heating survey adequate warm",
        "Compare the shares of people unable to heat their homes adequately by income group";
    MaterialCycles(material_cycles, PLACES => records::REUSE) => "material_cycles", "MATERIAL CYCLES", "REUSE",
        [Materials, Homes, CleanTransition], Archive, graphic(64, 18), "eurostat material reuse waste circular recovery recycling environment municipal resources europe",
        "Trace circular material use alongside municipal recycling with each denominator kept separate";
    PopulationFlows(population_flows, PLACES => world::DEMOGRAPHY) => "population_flows", "POPULATION FLOWS", "FLOWS",
        [Cities, People], Archive, graphic(64, 18), "world bank wdi birth death migration remittances rates migrants population flows",
        "Compare crude birth and death rates, net migration and remittances by economy";
    CityGrowth(city_growth, PLACES => world::CITIES) => "city_growth", "CITY GROWTH", "CITIES",
        [Cities, People], Archive, graphic(64, 18), "world bank wdi urbanization largest city metropolitan megacity million population rural urban agglomerations",
        "Track urban and rural growth and the share living in million-person agglomerations";
    SafeWater(safe_water, PLACES => world::SANITATION) => "safe_water", "SAFE WATER", "HYGIENE",
        [Homes, Food], Archive, graphic(64, 18), "world bank wdi drinking water access sanitation hygiene handwashing urban rural safely managed households services JMP",
        "Compare safely managed water and sanitation in urban and rural communities";
    Nutrition(nutrition, PLACES => world::NUTRITION) => "nutrition", "NUTRITION", "DIET",
        [Food], Archive, graphic(64, 18), "world bank wdi food security malnutrition hunger stunting child underweight undernourishment FAO nutrition",
        "Compare food insecurity and nutrition indicators using their published population groups";
    IncomeShares(income_shares, PLACES => world::INCOMES) => "income_shares", "INCOME SHARES", "INEQUALITY",
        [Livelihoods], Archive, graphic(64, 18), "world bank wdi income distribution inequality gini poverty quintile survey household consumption",
        "Explore survey income shares by fifth, the Gini index and the international poverty line";
    BankAccess(bank_access, PLACES => world::BANKING) => "bank_access", "BANK ACCESS", "BANKING",
        [Livelihoods, Homes], Archive, graphic(64, 18), "world bank wdi ATM bank mobile account inclusion ownership gender income access findex branch money",
        "Follow bank branch and ATM availability alongside survey measures of account ownership";
    PublicFinance(public_finance, PLACES => world::FISCAL) => "public_finance", "PUBLIC FINANCE", "BUDGET",
        [Commerce], Archive, graphic(64, 18), "world bank wdi government budget spending debt expense revenue tax fiscal deficit surplus net lending",
        "Read central government finances as shares of output or revenue";
    IncomeFinance(income_finance, PLACES => world::FUNDING) => "income_finance", "INCOME & RESERVES", "RESERVES",
        [Livelihoods, Markets], Archive, graphic(64, 18), "world bank wdi national income GNI reserve imports gold official development assistance aid external debt service",
        "Compare national income, reserve cover, external debt service and development assistance";
    GoodsTrade(goods_trade, PLACES => world::GOODS) => "goods_trade", "GOODS TRADE", "GOODS",
        [Trade, Materials], Archive, graphic(64, 18), "world bank wdi trade imports exports manufactured merchandise comtrade food metals fuel goods",
        "Explore the composition of merchandise exports and imports by product group";
    EnergyBalance(energy_balance, PLACES => world::DEPENDENCE) => "energy_balance", "ENERGY BALANCE", "ENERGY USE",
        [Materials, Generation], Archive, graphic(64, 18), "world bank wdi energy reliance dependency net imports fossil fuel per capita power grid losses natural gas oil",
        "Track energy dependence, energy use per person and power losses";
    ResourceRents(resource_rents, PLACES => world::RENTS) => "resource_rents", "RESOURCE RENTS", "RENTS",
        [Materials], Archive, graphic(64, 18), "world bank wdi natural resources rents extraction GDP oil mineral mining coal forests gas",
        "Compare the estimated value of natural resources after production costs as shares of GDP";
    FarmInputs(farm_inputs, PLACES => world::FARMS) => "farm_inputs", "FARM INPUTS", "FARMING",
        [Farming, Food], Archive, graphic(64, 18), "world bank wdi agriculture farm inputs cereal fertilizer irrigation cropland water land production livestock",
        "Explore fertilizer use, irrigation, cereal area, harvests and livestock production";
    DigitalAccess(digital_access, PLACES => world::CONNECTED) => "digital_access", "DIGITAL ACCESS", "DIGITAL",
        [Cities, Learning], Archive, graphic(64, 18), "world bank wdi internet use gender mobile subscriptions fixed broadband telephone ICT communications connectivity",
        "Trace changes from fixed phones to mobile and broadband and compare internet use by sex";
    OceanHeat(ocean_heat, PLACES => records::OCEAN_HEAT) => "ocean_heat", "OCEAN HEAT & SALT", "OCEAN HEAT",
        [HeatBudget], Archive, graphic(64, 18), "noaa ncei woa ocean heat content salinity temperature basin atlantic pacific indian world 700m 2000m",
        "Yearly ocean heat content, temperature and salinity anomalies for the world and three basins";
    GlacierRegions(glacier_regions, PLACES => records::GLACIER_REGIONS) => "glacier_regions", "GLOBAL GLACIER MASS", "GLACIER MASS",
        [HeatBudget], Archive, graphic(64, 18), "wgms amce glacier mass balance rgi regions patagonia andes alaska ice loss gt mwe",
        "Annual global and regional glacier mass change and specific balance with uncertainties";
    SnowCover(snow_cover, PLACES => records::SNOW_COVER) => "snow_cover", "SNOW COVER", "SNOW COVER",
        [HeatBudget], Archive, graphic(64, 18), "noaa ncei snow cover extent cdr northern hemisphere eurasia north america greenland monthly",
        "Monthly snow-covered land area across the Northern Hemisphere, Eurasia and North America";
    CommonEra(common_era, PLACES => records::COMMON_ERA) => "common_era", "COMMON ERA CLIMATE", "COMMON ERA",
        [DeepTime], Archive, graphic(64, 18), "pages2k neukom common era paleoclimate proxy reconstruction temperature 1 2000 lmr",
        "Common Era annual proxy temperature reconstructions and percentile bounds by method";
    DeepTimeOceans(deep_time_oceans, PLACES => records::DEEP_TIME) => "deep_time_oceans", "DEEP TIME OCEANS", "DEEP TIME",
        [DeepTime], Archive, graphic(64, 18), "pangaea miller stern lisiecki benthic d18o sea level cenozoic paleoclimate deep ocean ka bp",
        "Cenozoic proxy sea level and regional benthic oxygen isotope stacks against age in ka BP";
    ConsumerPrices(consumer_prices, PLACES => records::CONSUMER_PRICES) => "consumer_prices", "CONSUMER PRICES", "INFLATION",
        [Livelihoods], Archive, graphic(64, 18), "eurostat hicp inflation consumer price index cpi food energy services core monthly europe",
        "Monthly HICP annual inflation rates for headline, food, energy, services and core baskets";
    HousingSpace(housing_space, PLACES => records::HOUSING_SPACE) => "housing_space", "HOUSING SPACE", "HOUSING",
        [Homes], Archive, graphic(64, 18), "eurostat eu silc housing overcrowding space poverty threshold income europe",
        "Overcrowding rates for the total population split at 60% of median equivalised income";
    GreenEconomy(green_economy, PLACES => records::GREEN_ECONOMY) => "green_economy", "GREEN ECONOMY", "GREEN ECON",
        [Materials, CleanTransition], Archive, graphic(64, 18), "eurostat egss cofog gf05 green jobs environmental expenditure fte gdp europe",
        "Environmental goods and services employment alongside government protection spending";
    CulturalWork(cultural_work, PLACES => records::CULTURAL_WORK) => "cultural_work", "CULTURAL WORK", "CULTURE",
        [Learning], Archive, graphic(64, 18), "eurostat culture cultural employment creative jobs workforce share gender female male europe",
        "Cultural employment headcounts and shares of total, female and male employment";
    PriceLevels(price_levels, PLACES => world::PRICES) => "price_levels", "PRICE LEVELS & PPP", "PPP PRICES",
        [Livelihoods], Archive, graphic(64, 18), "world bank wdi ppp purchasing power parity price level index pli gdp gni deflator inflation",
        "Compare PPP price level indices, income per person and GDP deflator inflation by economy";
    TempBenchmarks(temp_benchmarks, PLACES => records::TEMP_BENCHMARKS) => "temp_benchmarks", "TEMP BENCHMARKS", "TEMP BENCH",
        [PlanetaryPulse], Archive, graphic(64, 18), "hadcrut5 noaa globaltemp nasa gistemp global temperature anomaly benchmark hemisphere baseline",
        "Compare HadCRUT5, NOAA GlobalTemp v6.1 and NASA GISTEMP v4 temperature benchmarks on their native baselines";
    GhgForcing(ghg_forcing, PLACES => records::GHG_FORCING) => "ghg_forcing", "GHG RADIATIVE FORCING", "GHG FORCE",
        [PlanetaryPulse], Archive, graphic(64, 18), "noaa gml aggi greenhouse gas radiative forcing co2 ch4 n2o cfcs hcfcs hfcs climate",
        "Annual NOAA AGGI radiative forcing by greenhouse gas and CO2-equivalent summary since 1979";
    SeaIceIndex(sea_ice_index, PLACES => records::SEA_ICE_INDEX) => "sea_ice_index", "SEA ICE EXTENT INDEX", "SEA ICE",
        [PlanetaryPulse, HeatBudget], Archive, graphic(64, 18), "nsidc sea ice extent area arctic antarctic cryosphere monthly satellite g02135",
        "Monthly NSIDC Arctic and Antarctic sea ice extent and area from satellite records since 1979";
    OceanChemistry(ocean_chemistry, PLACES => records::OCEAN_CHEMISTRY) => "ocean_chemistry", "OCEAN CHEMISTRY & PH", "OCEAN PH",
        [PlanetaryPulse, HeatBudget], Archive, graphic(64, 18), "station aloha hot ocean acidification ph pco2 aragonite dic alkalinity seawater carbonate chemistry",
        "Bottle-sampled surface seawater pH, pCO2, aragonite saturation and carbon chemistry at Station ALOHA";
    RenewableShares(renewable_shares, PLACES => records::RENEWABLE_SHARES) => "renewable_shares", "RENEWABLE ENERGY SHARES", "RENEWABLES",
        [CleanTransition, Generation], Archive, graphic(64, 18), "eurostat renewable energy share electricity heating cooling transport red nrg_ind_ren europe",
        "European renewable energy shares overall and across electricity, heating and cooling, and transport";
    MunicipalWaste(municipal_waste, PLACES => records::MUNICIPAL_WASTE) => "municipal_waste", "MUNICIPAL WASTE", "WASTE",
        [CleanTransition], Archive, graphic(64, 18), "eurostat municipal waste recycling composting incineration landfill kg per capita env_wasmun europe",
        "European municipal waste generated and treated by recycling, composting, incineration and landfill";
    RdIntensity(rd_intensity, PLACES => records::RD_INTENSITY) => "rd_intensity", "R&D INTENSITY", "R&D GDP",
        [HumanPulse, Learning], Archive, graphic(64, 18), "eurostat gerd research development intensity gdp business government higher education rd_e_gerdtot europe",
        "European intramural R&D expenditure (GERD) as a share of GDP by performing sector";
    BusinessDynamics(business_dynamics, PLACES => records::BUSINESS_DYNAMICS) => "business_dynamics", "US BUSINESS DYNAMICS", "FIRM DYN",
        [HumanPulse], Archive, graphic(64, 18), "us census bds business dynamics firms establishments job creation destruction turnover reallocation",
        "US private-sector firm and establishment counts, entry and exit rates, and job reallocation since 1978";
    HealthSpending(health_spending, PLACES => world::HEALTH_SPENDING) => "health_spending", "HEALTH SPENDING", "HEALTH $",
        [HumanPulse, Food], Archive, graphic(64, 18), "world bank wdi who health expenditure per capita ppp out of pocket government private share",
        "Compare per-capita health spending in USD and PPP alongside government, private and out-of-pocket shares";
    AgeDependency(age_dependency, PLACES => world::AGE_DEPENDENCY) => "age_dependency", "DEMOGRAPHIC TRANSITION", "AGE DEP",
        [HumanPulse, Cities], Archive, graphic(64, 18), "world bank wdi un wpp age dependency ratio young old survival 65 adolescent fertility demographics",
        "Track young and old-age dependency ratios, survival to age 65 and adolescent fertility by economy";
    EnergyPrices(energy_prices, PLACES => records::ENERGY_PRICES) => "energy_prices", "RETAIL ENERGY PRICES", "NRG PRICE",
        [CleanTransition], Archive, graphic(64, 18), "eurostat retail energy prices household electricity gas non-household taxes levies eur kwh nrg_pc_204 nrg_pc_202 nrg_pc_205",
        "Compare European household and non-household electricity and household gas retail price components";
    AirTransport(air_transport, PLACES => records::AIR_TRANSPORT) => "air_transport", "AIR PASSENGER VOLUME", "AIR PAX",
        [Aviation], Archive, graphic(64, 18), "eurostat air transport passengers carried aviation scheduled non-scheduled quarterly reporting country avia_paoc",
        "Quarterly commercial air passengers carried by reporting European country and service type";
    MethaneNitrous(methane_nitrous, PLACES => records::METHANE_NITROUS) => "methane_nitrous", "METHANE & NITROUS OXIDE", "CH4/N2O",
        [PlanetaryPulse], Archive, graphic(64, 18), "noaa gml methane nitrous oxide ch4 n2o global marine boundary layer mole fraction ppb greenhouse gas atmosphere",
        "Global monthly methane and nitrous oxide dry-air mole fractions from marine boundary layer sampling";
    GenderParity(gender_parity, PLACES => world::GENDER_PARITY) => "gender_parity", "GENDER PARITY ATLAS", "GENDER",
        [HumanPulse], Archive, graphic(64, 18), "world bank wdi gender parity labor force participation female male schooling enrollment gpi women parliament ipu",
        "Compare labor-force, schooling and parliamentary gender parity indicators by economy";
}

/// Stable title ordering shared by All channels and the A-Z tab.
pub fn alphabetical() -> &'static [Kind] {
    static ORDER: std::sync::LazyLock<Vec<Kind>> = std::sync::LazyLock::new(|| {
        let mut kinds = PANELS.to_vec();
        kinds.sort_by_key(|k| k.title());
        kinds
    });
    &ORDER
}

/// Machine-readable logical ordering sourced from WorldData's shared catalog:
/// flagship Live Operations first, followed by logical Domains, tiers, and ranks.
pub fn logical() -> &'static [Kind] {
    static ORDER: std::sync::LazyLock<Vec<Kind>> = std::sync::LazyLock::new(|| {
        ordered(
            worlddata_catalog::SortMode::Logical,
            worlddata_catalog::Facet::All,
        )
    });
    &ORDER
}

/// Ordered channels according to WorldData's multi-axis catalog (`SortMode` + `Facet`).
pub fn ordered(mode: worlddata_catalog::SortMode, facet: worlddata_catalog::Facet) -> Vec<Kind> {
    worlddata_catalog::ordered_channels(mode, facet, false)
        .into_iter()
        .filter_map(|meta| Kind::from_key(meta.key))
        .collect()
}

impl Kind {
    pub fn from_key(key: &str) -> Option<Self> {
        static BY_KEY: std::sync::LazyLock<std::collections::HashMap<&'static str, Kind>> =
            std::sync::LazyLock::new(|| {
                PANELS
                    .iter()
                    .copied()
                    .map(|kind| (kind.config_key(), kind))
                    .collect()
            });
        BY_KEY.get(key).copied()
    }

    pub fn metadata(self) -> Option<&'static worlddata_catalog::ChannelMeta> {
        worlddata_catalog::channel_by_key(self.config_key())
    }

    pub fn provider_meta(self) -> Option<&'static worlddata_catalog::ProviderMeta> {
        worlddata_catalog::provider_for_channel(self.config_key())
    }

    pub fn domain_meta(self) -> Option<&'static worlddata_catalog::DomainMeta> {
        self.metadata()
            .map(worlddata_catalog::ChannelMeta::domain_meta)
    }

    pub fn collections(self) -> &'static [Collection] {
        self.info().collections
    }

    /// Every valid breadcrumb, in editorial order. The first is the default
    /// when opening a channel outside a topic.
    pub fn paths(self) -> impl Iterator<Item = (Topic, Collection)> {
        self.collections()
            .iter()
            .flat_map(|&group| group.parents().iter().map(move |&topic| (topic, group)))
    }
}

impl Collection {
    pub fn members(self) -> &'static [Kind] {
        static MEMBERS: std::sync::LazyLock<Vec<Vec<Kind>>> = std::sync::LazyLock::new(|| {
            Collection::ALL
                .iter()
                .map(|&group| {
                    let mut kinds: Vec<_> = PANELS
                        .iter()
                        .copied()
                        .filter(|kind| kind.collections().contains(&group))
                        .collect();
                    kinds.sort_by_key(|&kind| kind != group.lead());
                    kinds
                })
                .collect()
        });
        &MEMBERS[self as usize]
    }
}

impl Topic {
    pub fn meta(self) -> &'static worlddata_catalog::TopicMeta {
        worlddata_catalog::topic_by_ident(self.rust_ident())
            .expect("topic exists in worlddata-catalog")
    }

    pub fn domain_meta(self) -> &'static worlddata_catalog::DomainMeta {
        &worlddata_catalog::DOMAINS[self.meta().domain_index]
    }

    /// Canonical topic order grouped by `worlddata_catalog` domain editorial order.
    pub fn by_domain() -> &'static [Self] {
        static ORDERED: std::sync::LazyLock<Vec<Topic>> = std::sync::LazyLock::new(|| {
            let mut topics = Topic::ALL.to_vec();
            topics.sort_by_key(|&t| {
                let meta = t.meta();
                (
                    worlddata_catalog::DOMAINS[meta.domain_index].order,
                    meta.order,
                )
            });
            topics
        });
        &ORDERED
    }

    pub fn collections(self) -> impl Iterator<Item = Collection> {
        Collection::ALL
            .iter()
            .copied()
            .filter(move |group| group.parents().contains(&self))
    }

    pub fn members(self) -> &'static [Kind] {
        static MEMBERS: std::sync::LazyLock<Vec<Vec<Kind>>> = std::sync::LazyLock::new(|| {
            Topic::ALL
                .iter()
                .map(|&topic| {
                    let mut kinds = Vec::new();
                    for &kind in topic.collections().flat_map(Collection::members) {
                        if !kinds.contains(&kind) {
                            kinds.push(kind);
                        }
                    }
                    kinds
                })
                .collect()
        });
        &MEMBERS[self as usize]
    }

    pub fn overview(self, available: impl Fn(Kind) -> bool) -> Vec<Kind> {
        let mut leads = Vec::new();
        for group in self.collections() {
            if let Some(&next) = group
                .members()
                .iter()
                .find(|&&k| available(k) && !leads.contains(&k))
            {
                leads.push(next);
            }
        }
        leads
    }
}

impl crate::config::Config {
    pub(crate) fn catalog_search(&self, query: &str) -> Vec<Match> {
        let widgets = self
            .catalog_index()
            .into_iter()
            .flat_map(|i| &self.dashboards[i].widgets);
        search::search_with_titles(query, widgets.map(|w| (w.kind, w.title.as_str())))
    }

    pub(crate) fn logical_channels(&self, facet: worlddata_catalog::Facet) -> Vec<Kind> {
        if facet == worlddata_catalog::Facet::All {
            logical().to_vec()
        } else {
            ordered(worlddata_catalog::SortMode::Logical, facet)
        }
    }

    pub fn domain_channels(&self, facet: worlddata_catalog::Facet) -> Vec<Kind> {
        ordered(worlddata_catalog::SortMode::ByDomain, facet)
    }

    pub(crate) fn ordered_channels(&self) -> std::borrow::Cow<'static, [Kind]> {
        let labels = self.catalog_index().is_some_and(|i| {
            self.dashboards[i]
                .widgets
                .iter()
                .any(|w| !w.title.is_empty())
        });
        if !labels {
            return std::borrow::Cow::Borrowed(alphabetical());
        }
        let mut kinds = alphabetical().to_vec();
        kinds.sort_by_cached_key(|&k| self.channel_label(k).to_lowercase());
        std::borrow::Cow::Owned(kinds)
    }

    pub(crate) fn matching_channels(&self, query: &str) -> Vec<Kind> {
        if query.trim().is_empty() {
            return self.ordered_channels().into_owned();
        }
        search::channels_only(self.catalog_search(query))
    }

    pub(crate) fn channel_label(&self, kind: Kind) -> &str {
        self.catalog_index()
            .map(|i| &self.dashboards[i])
            .and_then(|d| d.index_of(kind).map(|i| d.widgets[i].label()))
            .unwrap_or(kind.title())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_second_placement_never_repeats_a_breadcrumb() {
        for &group in Collection::ALL {
            let parents = group.parents();
            assert_eq!(
                parents.len(),
                parents.iter().collect::<HashSet<_>>().len(),
                "{group:?}"
            );
        }
        for &kind in PANELS {
            assert_eq!(
                kind.paths().count(),
                kind.paths().collect::<HashSet<_>>().len(),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn registry_round_trips_and_every_channel_has_a_route() {
        let mut keys = HashSet::new();
        for &kind in PANELS {
            assert!(keys.insert(kind.config_key()));
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.config_key());
            assert!(kind.paths().next().is_some());
            assert!(!kind.short().is_empty() && !kind.description().is_empty());
            for (topic, group) in kind.paths() {
                assert!(group.members().contains(&kind));
                assert_eq!(topic.members().iter().filter(|&&k| k == kind).count(), 1);
            }
        }
        for &group in Collection::ALL {
            assert_eq!(group.members().first(), Some(&group.lead()));
            assert!(!group.parents().is_empty());
            assert!((2..=6).contains(&group.members().len()), "{group:?}");
        }
        for &topic in Topic::ALL {
            assert!((2..=6).contains(&topic.collections().count()), "{topic:?}");
            assert_eq!(topic.overview(|_| true).len(), topic.collections().count());
        }
    }

    #[test]
    fn both_shipping_paths_use_the_same_channels_and_overview_falls_back() {
        let shipping = Collection::Shipping;
        assert_eq!(shipping.parents(), &[Topic::Ocean, Topic::Logistics]);
        assert_eq!(
            shipping.members(),
            &[Kind::OceanCargo, Kind::HarborClockwork, Kind::FreightModes]
        );
        for topic in shipping.parents() {
            assert_eq!(
                topic.overview(|k| k != Kind::OceanCargo)[0],
                Kind::HarborClockwork
            );
        }
    }

    #[test]
    fn cybercenter_matches_worlddata_catalog_1_to_1() {
        assert_eq!(worlddata_catalog::CHANNELS.len(), PANELS.len());
        for &kind in PANELS {
            let meta = kind
                .metadata()
                .unwrap_or_else(|| panic!("missing worlddata channel for {}", kind.config_key()));
            assert_eq!(meta.title, kind.title());
            assert_eq!(meta.short, kind.short());
            assert_eq!(meta.description, kind.description());
            assert!(kind.provider_meta().is_some());
            assert!(kind.domain_meta().is_some());
        }
        let log = logical();
        assert_eq!(log.len(), PANELS.len());
        assert_eq!(log[0], Kind::Globe);
        assert_eq!(log[1], Kind::WeatherRadar);
        assert_eq!(log[2], Kind::Flights);
        assert_ne!(log[0], Kind::AerosolPrism);

        let grouped = Topic::by_domain();
        assert_eq!(grouped.len(), Topic::ALL.len());
        assert_eq!(grouped[0], Topic::Weather);
        assert_eq!(grouped[1], Topic::Ocean);
        let mut seen_domains = Vec::new();
        for &topic in grouped {
            let dom = topic.domain_meta().id;
            if seen_domains.last() != Some(&dom) {
                assert!(
                    !seen_domains.contains(&dom),
                    "domain {dom} split across non-contiguous topic blocks"
                );
                seen_domains.push(dom);
            }
        }
        assert_eq!(seen_domains.len(), 6);
    }
}
