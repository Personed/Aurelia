use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Game fields used by the library screen.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct GameSummary {
    pub app_id: u32,
    pub name: String,
    #[serde(default)]
    pub is_installed: bool,
    #[serde(default)]
    pub update_available: bool,
    #[serde(default)]
    pub install_path: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub assets: GameAssets,
}

/// Artwork URLs returned by `aurelia list --json`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct GameAssets {
    #[serde(default)]
    pub header: Option<String>,
    #[serde(default)]
    pub hero: Option<String>,
    #[serde(default)]
    pub capsule: Option<String>,
    #[serde(default)]
    pub logo: Option<String>,
}

/// Filter the CLI's game list for the current search and installed view.
pub fn filter_games(games: &[GameSummary], search: &str, installed_only: bool) -> Vec<GameSummary> {
    let needle = search.trim().to_ascii_lowercase();
    games
        .iter()
        .filter(|game| !installed_only || game.is_installed)
        .filter(|game| needle.is_empty() || game.name.to_ascii_lowercase().contains(&needle))
        .cloned()
        .collect()
}

/// Return the CLI executable name for a GUI executable path.
pub fn cli_binary_for(gui_executable: &Path) -> PathBuf {
    let name = if cfg!(windows) {
        "aurelia.exe"
    } else {
        "aurelia"
    };
    gui_executable.with_file_name(name)
}
