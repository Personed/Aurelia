//! Desktop user interface and its Rust-side model.

mod model;

pub use model::{GameAssets, GameSummary, cli_binary_for, filter_games};

#[cfg(feature = "desktop-gui")]
mod app;

#[cfg(feature = "desktop-gui")]
pub fn run() {
    dioxus::launch(app::App);
}

#[cfg(feature = "desktop-gui")]
pub fn smoke_test() -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let cli = find_cli_binary(&executable).ok_or_else(|| {
        format!(
            "the Aurelia CLI was not found beside {}",
            executable.display()
        )
    })?;
    if !cli.is_file() {
        return Err(format!("the Aurelia CLI is missing at {}", cli.display()));
    }

    if SPACE_THEME_ROOT.trim().is_empty() {
        return Err("the SpaceTheme root stylesheet is empty".to_string());
    }

    Ok(())
}

#[cfg(feature = "desktop-gui")]
pub(crate) fn find_cli_binary(gui_executable: &std::path::Path) -> Option<std::path::PathBuf> {
    let sibling = cli_binary_for(gui_executable);
    if sibling.is_file() {
        return Some(sibling);
    }

    if gui_executable
        .parent()
        .and_then(std::path::Path::file_name)
        .is_some_and(|directory| directory == "deps")
    {
        let development_binary = gui_executable.parent()?.parent()?.join(cli_binary_name());
        if development_binary.is_file() {
            return Some(development_binary);
        }
    }

    None
}

#[cfg(feature = "desktop-gui")]
fn cli_binary_name() -> &'static str {
    if cfg!(windows) {
        "aurelia.exe"
    } else {
        "aurelia"
    }
}

#[cfg(feature = "desktop-gui")]
const SPACE_THEME_ROOT: &str = include_str!("../../assets/spacetheme/css/root.css");
