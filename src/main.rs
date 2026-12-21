#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!("CYBERCENTER supports Linux, macOS and Windows only");

use cybercenter::{
    app,
    config::{Config, Options},
};
use std::io::Write;

fn main() -> std::process::ExitCode {
    match start() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "cybercenter: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
fn start() -> Result<(), String> {
    let options = Options::parse(std::env::args().skip(1))?;
    if options.version {
        println!("cybercenter {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if options.emit_host_json {
        println!("{}", cybercenter::providers::fleet::emit_local_host_json());
        return Ok(());
    }
    if options.help {
        let config_hint = if cfg!(windows) {
            "%APPDATA%\\cybercenter\\config.toml (or $XDG_CONFIG_HOME)"
        } else {
            "$XDG_CONFIG_HOME/cybercenter/config.toml (default ~/.config)"
        };
        print!(
            "CYBERCENTER — Linux, macOS & Windows terminal control wall

Usage: cybercenter [--demo | --live] [--config PATH] [--fps 1..60] [--seed N] [--ascii] [--theme NAME] [--layout NAME]
       cybercenter --version | -V

/              Channel library   Type to search   Left/Right switch tabs   Enter open
p              Places   Tab switch scope   F2 nearby   F3 mark for a desk   Enter review
               Search by place, topic or station ID   Ctrl+U clear   Esc back
\\              Toggle directory   H Home   * Favorite channel   Backspace previous wall
WASD / Arrows  Move highlight, browse directory or operate engaged widget
E / Enter      Open selection or engage widget   E again fullscreen   Esc back one level
1–6            Select visible pane   Tab / Shift+Tab channel   PgUp / PgDn page
R              Replace a slot on Home or a saved desk, or save a collection as a desk
Shift+Arrows   Reorder Home or saved desk slots   G settings   / filter channels in settings
V layout or widget view   T rotate or tour   F widget action   +/- zoom   Space pause
C theme   X source inspector   Z shortcuts   ~ / ` / Ctrl+K commands and config
[ / ] or F1–F12 dashboard   QQ / Ctrl+Q quit

Themes: phosphor_mint, amber_crt, arctic_radar, crimson_ops, ultraviolet
Layouts: control_desk, command_grid, dual_scope, cinema
Config: {config_hint}
Credentials: Configurations → Finnhub / OpenSky, or CYBERCENTER_FINNHUB_TOKEN / CYBERCENTER_OPENSKY_CLIENT_ID / CYBERCENTER_OPENSKY_CLIENT_SECRET
"
        );
        return Ok(());
    }
    let config = Config::load(options.config.as_ref())?;
    app::run(&config, &options).map_err(|e| e.to_string())
}
