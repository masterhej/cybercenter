//! Forward WorldData asset, fixture, and compressed pack directories from
//! `worlddata-assets` so CyberCenter embeds zero duplicate datasets.
fn main() {
    for (dep, var) in [
        ("DEP_WORLDDATA_ASSETS_ASSETS", "WORLDDATA_ASSETS_DIR"),
        ("DEP_WORLDDATA_ASSETS_FIXTURES", "WORLDDATA_FIXTURES_DIR"),
        (
            "DEP_WORLDDATA_ASSETS_COMPRESSED",
            "WORLDDATA_COMPRESSED_DIR",
        ),
    ] {
        let value =
            std::env::var(dep).unwrap_or_else(|_| panic!("missing {dep} from worlddata-assets"));
        println!("cargo:rustc-env={var}={value}");
        println!("cargo:rerun-if-env-changed={dep}");
    }
}
