//! Channel metadata is declared once here. A collection may have multiple
//! parents, and an instrument may be a member of several collections.
//! Never use a view path or a display title as a persistent identity.

mod search;
pub use search::{Match, search, search_channels};

macro_rules! topics {
    ($($name:ident => $label:literal,)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Topic { $($name,)+ }
        impl Topic {
            pub const ALL: &'static [Self] = &[$(Self::$name,)+];
            pub const fn label(self) -> &'static str {
                match self { $(Self::$name => $label,)+ }
            }
        }
    }
}

topics! {
    Weather => "Weather & Climate",
    Ocean => "Ocean",
    Earth => "Earth & Physics",
    Space => "Space",
    Logistics => "Logistics",
    Energy => "Energy & Markets",
    Network => "Network & Security",
    Systems => "Systems & Ops",
    Signals => "Audio & Radio",
    Visuals => "Visuals & Terminal",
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
    AirQuality => "Air quality", [Weather], AirQuality, "air airborne aerosols",
    WaterIce => "Water & ice", [Weather], RiverGauge, "snowpack water hydrology cryosphere",
    Climate => "Climate records", [Weather], CarbonHelix, "climate records atmosphere history",
    Shipping => "Shipping", [Ocean, Logistics], OceanCargo, "ship ships vessel vessels cargo boat boats tanker port maritime nautical ais freight sea transport",
    Ports => "Ports & canals", [Ocean, Logistics], GatunReplay, "nautical port container canal maritime cargo port traffic trade",
    Tides => "Tides & waves", [Ocean], Coastal, "tide wave surf swell buoy coastal",
    Currents => "Currents & ice", [Ocean], OceanDrifters, "current drift ice oceanography",
    OceanClimate => "Reefs & ocean heat", [Ocean], CoralThermalMemory, "reefs coral climate water warming sst sea surface temperature heat",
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
    Aviation => "Aviation", [Logistics], Flights, "plane planes flight flights aircraft air traffic transport",
    Land => "Land & rail", [Logistics], RailReplay, "rail road train transport crossings",
    Supply => "Freight & supply", [Logistics], PortFlow, "freight cargo supply goods fuel",
    Power => "Power grid", [Energy], GridPulse, "power electricity generation grid",
    Output => "Production & GDP", [Energy], RealGdpExpenditure, "economic activity economy output production GDP energy fuels",
    Markets => "Markets", [Energy], Stocks, "market finance financial bonds investing",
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

macro_rules! channels {
    ($($kind:ident $(($module:ident $(, $sites:ident)?))? => $key:literal, $title:literal, $short:literal,
        [$($collection:ident),+], $source:ident, $size:expr, $aliases:literal, $description:literal;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        pub enum Kind {
            $(#[serde(rename = $key)] $kind,)+
        }
        // Each optional module binds a typed controller, hit test, renderer,
        // sources and keys without a second list of archive names.
        macro_rules! each_observatory {
            ($visit:ident) => { $visit! { $($( $kind => $module $([$sites])?, )?)+ } };
        }
        pub(crate) use each_observatory;
        pub const PANELS: &[Kind] = &[$(Kind::$kind,)+];
        static CHANNELS: &[Channel] = &[$(Channel {
            key: $key, title: $title, short: $short,
            collections: &[$(Collection::$collection),+], source: Source::$source,
            size: $size, aliases: $aliases, description: $description,
        },)+];
        impl Kind {
            pub fn info(self) -> &'static Channel { &CHANNELS[self as usize] }
            pub fn config_key(self) -> &'static str { self.info().key }
            pub fn title(self) -> &'static str { self.info().title }
            pub fn description(self) -> &'static str { self.info().description }
            pub fn short(self) -> &'static str { self.info().short }
            pub fn collections(self) -> &'static [Collection] { self.info().collections }
        }
    }
}

channels! {
    Stocks => "stocks", "MARKET TAPE", "MARKETS",
        [Markets], Feed, COMPACT, "stocks tickers equities prices shares",
        "Quotes and price history";
    Weather => "weather", "WEATHER", "WEATHER",
        [Forecast], Feed, COMPACT, "current temperature rain wind forecast",
        "Conditions and seven-day outlook";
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
        [Power], Feed, COMPACT, "gb uk carbon emissions power electricity forecast england scotland wales neso denmark energinet",
        "Great Britain generation mix and regional carbon intensity forecasts in Britain and Denmark";
    WaveWatch => "wave_watch", "WAVE WATCH", "WAVE WATCH",
        [Tides], Feed, COMPACT, "buoy sea swell height",
        "NOAA buoy wave height, dominant period, and direction";
    RiverGauge => "river_gauge", "RIVER GAUGES & LAKES", "RIVER GAUGE",
        [WaterIce, Terrain, Hydrology], Feed, COMPACT, "rivers water level stream floods lakes gauge runoff gage usgs wsv eccc hubeau discharge france germany canada england australia queensland sweden ireland czechia new zealand switzerland liechtenstein foen netherlands rijkswaterstaat",
        "River flow, stage or lake elevation at selected gauges in the Americas, Europe and Oceania";
    YieldCurve => "yield_curve", "YIELD CURVE", "YIELD CURVE",
        [Markets], Feed, COMPACT, "bonds interest rates treasury maturity",
        "U.S. Treasury daily par yields by maturity";
    AirQuality => "air_quality", "AIR QUALITY", "AIR QUALITY",
        [AirQuality], Feed, COMPACT, "air quality smog aqi particles pm25",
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
        [EarthObservation, SpaceWeather], Feed, COMPACT, "geomagnetic storms magnetic fields",
        "One-minute USGS magnetic field observations in groups of three, with vector paths and changes in nT/min";
    EarthRotation => "earth_rotation", "EARTH ROTATION", "EARTH SPIN",
        [EarthObservation], Feed, COMPACT, "wobble time ut1 pole",
        "USNO/IERS Bulletin A polar wobble gimbal, 3D Chandler helix, UT1-UTC & day length";
    DartTsunami => "dart_tsunami", "DART TSUNAMI", "TSUNAMI",
        [Seafloor, Geohazards], Hybrid, COMPACT, "tsunami ocean buoys",
        "NOAA NDBC/NCEI DART deep-ocean tsunami buoys, 3D abyssal risers & Tohoku 2011 ref";
    SoundingDesk => "sounding_desk", "RADIOSONDE", "SOUNDING",
        [Forecast], Feed, COMPACT, "weather balloon upper atmosphere wind",
        "North American and Caribbean 00Z/12Z radiosonde profiles, wind hodograph and 3D wind spiral";
    MarsRelief => "mars_relief", "MARS MOLA 3D", "MARS MOLA",
        [SolarSystem], Archive, COMPACT, "mars terrain olympus mons",
        "NASA MGS MOLA 16-ppd Mars 3D terrain relief (Olympus Mons & Hebes Chasma) + transects";
    EclipseShadow => "eclipse_shadow", "SOLAR ECLIPSE", "ECLIPSE",
        [Sun], Archive, COMPACT, "umbra sun corona",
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
        [EarthObservation, Particles], Feed, COMPACT, "radiation dosimetry gamma germany bundesland environment bfs odl",
        "Hourly BfS ambient gamma measurements at individual stations, across Germany and in each state";
    RfFoundry => "rf_foundry", "RF FOUNDRY", "RF FOUNDRY",
        [Radio], Local, COMPACT, "sdr tuner rf spectrum",
        "SDR rtl_tcp / wideband I/Q 3D resonant-cavity RF mesa, I/Q constellation & waterfall";
    DsnNow => "dsn_now", "NASA DSN NOW", "NASA DSN NOW",
        [Orbit, Radio], Feed, COMPACT, "nasa deep space network dish antennas",
        "NASA JPL Deep Space Network 3D parabolic Cassegrain dish gantries & -170dBm rack";
    PolarIce => "polar_ice", "POLAR ICE", "POLAR ICE",
        [WaterIce, Currents], Archive, graphic(76, 27), "sea ice arctic antarctic extent",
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
        [Geohazards], Archive, graphic(90, 25), "quake earthquake fault ridgecrest aftershocks",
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
        [Tides], Archive, graphic(88, 25), "buoy swell sea spectra",
        "Recorded NOAA buoy spectra, frequency slices and swell partitions at multiple wave stations";
    KilaueaPressure => "kilauea_pressure", "VOLCANO INFRASOUND", "INFRASOUND",
        [Geohazards, Audio], Archive, graphic(88, 25), "volcano hawaii alaska eruption infrasound kilauea pressure shishaldin great sitkin",
        "Paired pressure spectra and ten-second amplitude measurements from Hawaii and Alaska";
    CascadiaGps => "cascadia_gps", "GPS DISPLACEMENT REPLAY", "GPS MOTION",
        [Geohazards], Archive, graphic(88, 25), "tectonic displacement slow slip cascadia geodetic gnss",
        "Daily east, north and vertical GPS station displacements across North America in 1999";
    SierraSnow => "sierra_snow", "SNOWPACK REPLAY", "SNOWPACK",
        [WaterIce, Terrain], Archive, graphic(88, 25), "snow snowpack drought reservoir sierra nevada snotel cascades rocky mountains",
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
        [SolarSystem], Feed, COMPACT, "moon lunar phases",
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
        [Tides, Seafloor], Archive, graphic(86, 24), "hawaii kamchatka tsunami tide water level harbor harbour hilo kahului honolulu",
        "One-minute NOAA tide gauge records and relief around Pacific harbors during the July 2025 tsunami";
    ErieReplay(erie_replay, PLACES) => "erie_replay", "GREAT LAKES STORM REPLAY", "LAKE STORM",
        [WaterIce, Tides], Archive, graphic(88, 25), "great lakes lake erie superior michigan huron ontario seiche storm surge water level toledo buffalo wind gauges",
        "December 2022 storm on all five Great Lakes, with four water gauges per lake and local wind observations";
    TortugasCutaway(tortugas_cutaway, PLACES) => "tortugas_cutaway", "COASTAL LIDAR CUTAWAY", "LIDAR",
        [Seafloor, Terrain], Archive, graphic(92, 26), "garden key dry tortugas florida lidar topobathymetry seafloor reef bathymetry point cloud fort jefferson",
        "NOAA lidar returns and linked sections through coastal terrain, beaches, reefs and shallow water";
    SuperiorIce(superior_ice, PLACES) => "superior_ice", "GREAT LAKES ICE", "LAKE ICE",
        [WaterIce, Currents], Archive, graphic(88, 27), "great lakes lake superior michigan huron erie ontario st clair winter freshwater glerl freeze ice chart concentration",
        "NOAA ice concentration maps and lakewide totals for the Great Lakes and Lake St. Clair in February 2014 and 2024";
    EnsoReplay(enso_replay) => "enso_replay", "EL NINO THERMAL REPLAY", "EL NINO",
        [Climate, Currents, OceanClimate], Archive, graphic(89, 27), "enso el nino niño pacific sst sea surface temperature anomaly",
        "NOAA tropical Pacific sea temperatures and anomalies across three warm seasons";
    CarbonHelix(carbon_helix, PLACES) => "carbon_helix", "CARBON HELIX", "CO2 HELIX",
        [Climate], Archive, graphic(92, 26), "carbon dioxide co2 flask atmosphere mauna loa south pole seasonal",
        "Monthly NOAA flask CO2 observations with four reference stations, 1976-2025 where available";
    IceCore(ice_core, PLACES) => "ice_core", "POLAR ICE CORES", "ICE CORE",
        [Climate], Archive, graphic(88, 25), "epica antarctica dome c greenland vostok deuterium ice age air temperature paleoclimate proxy isotope",
        "Antarctic and Greenland ice cores with separate ice and air ages and site-specific climate indicators";
    PolarSoundings(polar_soundings, PLACES) => "polar_soundings", "OZONE SOUNDINGS", "OZONE",
        [Climate], Archive, graphic(92, 26), "antarctic ozone hole polar ozonesonde south pole balloon profiles stratosphere ozone watch",
        "Paired NOAA balloon profiles with ozone, temperature and partial columns at eight launch sites";
    Gravis(gravis, PLACES) => "gravis", "GRAVITY WATER ATLAS", "GRAVIS",
        [Hydrology, Climate], Archive, graphic(89, 27), "grace gfz gravis water storage river basin drought amazon mississippi murray",
        "GRACE and GRACE-FO water storage anomalies for 100 basins with uncertainty and mission gaps";
    SoilPulse(soil_pulse, PLACES) => "soil_pulse", "SOIL PULSE", "SOIL",
        [Hydrology, Forecast], Archive, graphic(92, 26), "moisture precipitation rain temperature ground soil uscrn durham tucson drought",
        "Compare storms at paired NOAA stations using hourly rain, soil moisture and temperature at five depths";
    Merced(merced, PLACES) => "merced", "RIVER VALLEY REPLAY", "RIVER REPLAY",
        [Hydrology, Terrain], Archive, graphic(88, 25), "merced yosemite well water river runoff happy isles pohono streamflow discharge",
        "USGS terrain and paired discharge measurements along US rivers and streams, April-July 2022 and 2023";
    HungaLightning(hunga_lightning) => "hunga_lightning", "HUNGA LIGHTNING REPLAY", "HUNGA",
        [Geohazards, Forecast], Archive, graphic(90, 25), "tonga underwater volcanic eruption umbrella lightning flashes goes glm radio",
        "Radio and GOES-17 optical flash detections during the January 2022 Hunga eruption";
    MigrationRadar(migration_radar, PLACES) => "migration_radar", "NIGHT MIGRATION RADAR", "MIGRATION",
        [Forecast, EarthObservation], Archive, graphic(92, 26), "bird wildlife migration europe weather radar altitude biological density movement ecology",
        "Aloft bird migration profiles from European weather radars on two nights in October 2016";
    MarsImpact(mars_impact) => "mars_impact", "MARS IMPACT REPLAY", "MARS IMPACT",
        [Orbit], Archive, graphic(86, 24), "mars insight mro hirise impact crater seismic earthquake marsquake planetary seismology",
        "HiRISE crater terrain and three InSight seismic components from the December 2021 Mars impact";
    MarsWeather(mars_weather) => "mars_weather", "JEZERO WEATHER", "JEZERO",
        [Orbit], Archive, graphic(88, 25), "mars weather meda perseverance temperature pressure atmospheric jezero rover planet sols",
        "Perseverance MEDA pressure and air temperatures by local solar time on four Mars sols";
    BatteryClock(battery_clock, PLACES) => "battery_clock", "REGIONAL BATTERY CLOCK", "BATTERIES",
        [Power], Archive, graphic(87, 26), "ercot texas batteries storage demand solar electricity charging discharge generation energy",
        "EIA hourly battery output, solar generation and demand for 12 US grid regions over two weeks in 2025";
    Collision(collision) => "collision", "COLLISION SPECTRUM", "COLLISIONS",
        [Particles], Archive, graphic(90, 25), "cern lhc cms muon dimuon mass pair particle collider physics j psi upsilon boson",
        "CERN CMS invariant mass spectra and measured muon pair examples from Run2010B";
    SwotWater(lake_heights, PLACES) => "swot_water", "SWOT WATER LEVELS", "SWOT WATER",
        [WaterIce, Hydrology, EarthObservation], Archive, graphic(88, 25), "lakes lake water level reservoirs rivers reaches hydrocron nasa cnes satellite elevation swot altimetry height surface titicaca victoria",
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

impl Kind {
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
            &[Kind::OceanCargo, Kind::HarborClockwork]
        );
        for topic in shipping.parents() {
            assert_eq!(
                topic.overview(|k| k != Kind::OceanCargo)[0],
                Kind::HarborClockwork
            );
        }
    }
}
