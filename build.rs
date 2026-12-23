use flate2::{Compression, write::ZlibEncoder};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const INPUTS: &[&str] = &[
    "src/providers/fixtures/magnetometer/regional.json",
    "src/providers/fixtures/ocean_ais/ocean-lanes.bin",
    "src/providers/fixtures/ocean_ais/coasts.txt",
    "src/providers/fixtures/ocean_ais/harbor-coast.txt",
    "src/providers/fixtures/ocean_ais/kystverket-cargo.json",
    "src/providers/fixtures/ocean_ais/baltic-capture.json",
    "src/providers/fixtures/solar_butterfly/solar-butterfly.cbf",
    "src/providers/fixtures/ridgecrest/catalog.csv",
    "src/providers/fixtures/ridgecrest/grid.csv",
    "src/providers/fixtures/ridgecrest/moment.csv",
    "src/providers/fixtures/eclipse/paths.json",
    "src/providers/fixtures/polar_ice/paired-extent.csv",
    "src/providers/fixtures/mola/olympus.mola",
    "src/providers/fixtures/mola/hebes.mola",
    "src/providers/fixtures/canyon_relief/etopo.bin",
    "src/providers/fixtures/saturn_uvis/2008-111-ingress.cuv",
    "src/providers/fixtures/drifters/north-atlantic-2012.csv",
    "src/providers/fixtures/dart/window.json",
    "src/providers/fixtures/earth_rotation/finals2000A.daily",
    "src/providers/fixtures/magnetometer/CMO.json",
    "src/providers/fixtures/magnetometer/BOU.json",
    "src/providers/fixtures/magnetometer/TUC.json",
    "src/providers/fixtures/igra/2021-06-24T12.igra",
    "src/providers/fixtures/igra/2021-06-28T12.igra",
    "src/providers/fixtures/solar_radio/rad2-20240511.bin",
    "src/providers/fixtures/solar_radio/rad2-20240515.bin",
    "src/providers/fixtures/aerosol_prism/direct-sun.csv",
    "src/providers/fixtures/grid_eclipse/reported.csv",
    "src/providers/fixtures/wave_spectrum/bins.csv",
    "src/providers/fixtures/wave_spectrum/wind.csv",
    "src/providers/fixtures/wave_spectrum/swell.csv",
    "src/providers/fixtures/kilauea_pressure/pressure-db10.i16le",
    "src/providers/fixtures/kilauea_pressure/rms.csv",
    "src/providers/fixtures/wasp39/wasp39-native-bins.csv",
    "src/providers/fixtures/cascadia_gps/daily.csv",
    "src/providers/fixtures/cascadia_gps/cascadia-coasts.txt",
    "src/providers/fixtures/supernova/ztf-dr1.csv",
    "src/providers/fixtures/sierra_snow/sierra-3dep-96.i16le",
    "src/providers/fixtures/sierra_snow/sierra-snotel-daily.csv",
    "assets/borders.txt",
    "assets/coastlines.txt",
    "assets/plates.txt",
];

// Keep the relative path of each new archive. Independent providers
// often choose the same name for their exports (e.g. reported.csv).
const OBSERVATIONS: &[&str] = &[
    "ocean_ais/noaa-20250115.json",
    "ocean_ais/noaa-20250715.json",
    "ocean_ais/harbor-capture.json",
    "battery_clock/reported.csv",
    "border_replay/monthly.csv",
    "carbon_helix/months.bin",
    "collision/bins.csv",
    "enso_replay/1997.bin",
    "enso_replay/2015.bin",
    "enso_replay/2023.bin",
    "enso_replay/climatology.bin",
    "erie/observations.csv",
    "erie/shore.csv",
    "erie/stations.csv",
    "erie/superior/observations.csv",
    "erie/superior/shore.csv",
    "erie/superior/stations.csv",
    "erie/michigan/observations.csv",
    "erie/michigan/shore.csv",
    "erie/michigan/stations.csv",
    "erie/huron/observations.csv",
    "erie/huron/shore.csv",
    "erie/huron/stations.csv",
    "erie/ontario/observations.csv",
    "erie/ontario/shore.csv",
    "erie/ontario/stations.csv",
    "gatun_replay/levels.bin",
    "gatun_replay/transits.csv",
    "hunga_lightning/counts.csv",
    "hunga_lightning/land.csv",
    "hunga_lightning/outlines.csv",
    "ice_core/samples.csv",
    "mars_impact/crater-3m.i16le",
    "mars_impact/elyse-counts-1s.i16le",
    "meda/meda-lmst.csv",
    "merced/merced-3dep-120x60.i16le",
    "merced/merced-daily-2022-2023.csv",
    "polar_soundings/areas.csv",
    "polar_soundings/du.bin",
    "polar_soundings/launches.csv",
    "port_flow/portla-flow.csv",
    "port_flow/ports.csv",
    "rail_replay/fixes.csv",
    "rail_replay/stations.csv",
    "rail_replay/stops.csv",
    "rd6_rebuilt/ethanol_flow_stock.csv",
    "rd6_rebuilt/ethanol_regions.csv",
    "rd6_rebuilt/real_gdp_expenditure.csv",
    "soil_pulse/observations.bin",
    "superior_ice/published.csv",
];

fn main() -> io::Result<()> {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    for input in INPUTS {
        println!("cargo:rerun-if-changed={input}");
        compress_zlib(input, &out_dir)?;
    }
    for relative in OBSERVATIONS {
        let input = format!("src/providers/fixtures/{relative}");
        let dest = out_dir.join(Path::new(relative).parent().expect("archive directory"));
        println!("cargo:rerun-if-changed={input}");
        fs::create_dir_all(&dest)?;
        compress_zlib(&input, &dest)?;
    }
    Ok(())
}

fn compress_zlib(input: &str, out_dir: &Path) -> io::Result<()> {
    let source = fs::read(input)?;
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&source)?;
    let compressed = encoder.finish()?;
    let name = Path::new(input)
        .file_name()
        .expect("fixture file name")
        .to_string_lossy();
    fs::write(out_dir.join(format!("{name}.zlib")), compressed)
}
