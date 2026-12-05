//! Desktop user interface and its Rust-side model.

pub mod cli;
mod model;
pub mod views;

pub use model::{
    GameAssets, GameGroup, GameSummary, InstallDriveOption, InstallPreview, StoreAppDetail,
    StoreAppRow, StoreDlcItem, StoreEventItem, StorePurchaseOptionItem, StoreTagItem, WishlistData,
    cli_binary_for, collect_collections, filter_games, filter_games_with_scope, format_bytes_human,
    group_games_for_sidebar, merge_install_targets, system_disks,
};

#[cfg(feature = "desktop-gui")]
mod app;

#[cfg(all(feature = "desktop-gui", windows))]
mod render_check;

#[cfg(feature = "desktop-gui")]
pub fn run() {
    launch(None);
}

#[cfg(all(feature = "desktop-gui", windows))]
pub fn check_render(output: std::path::PathBuf) {
    launch(Some(output));
}

#[cfg(feature = "desktop-gui")]
fn launch(render_output: Option<std::path::PathBuf>) {
    let window = dioxus::desktop::WindowBuilder::new()
        .with_title("Aurelia")
        .with_decorations(false)
        .with_inner_size(dioxus::desktop::LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(dioxus::desktop::LogicalSize::new(960.0, 620.0));
    let mut config = dioxus::desktop::Config::new()
        .with_window(window)
        .with_menu(None)
        .with_background_color((10, 10, 10, 255));
    if let Some(output) = &render_output {
        config = config.with_data_directory(output.join("webview"));
    }
    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(render_output)
        .launch(app::App);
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

    let executable_dir = executable
        .parent()
        .ok_or_else(|| "the GUI executable has no parent directory".to_string())?;
    let asset_root = if cfg!(target_os = "macos") {
        executable_dir
            .parent()
            .ok_or_else(|| "the GUI executable has no bundle root".to_string())?
            .join("Resources/assets")
    } else {
        executable_dir.join("assets")
    };
    for required in [
        "aurelia-gui.css",
        "spacetheme/css/root.css",
        "spacetheme/css/regular.css",
        "spacetheme/css/startupLogin.custom.css",
        "spacetheme/css/libraryroot.custom.css",
        "spacetheme/css/steam/titlebar.css",
        "spacetheme/css/plugins/hltb.css",
        "spacetheme/icons/logo.svg",
        "spacetheme/icons/play.svg",
    ] {
        let path = asset_root.join(required);
        let stylesheet = std::fs::read_to_string(&path)
            .map_err(|error| format!("GUI asset {} is unavailable: {error}", path.display()))?;
        if stylesheet.trim().is_empty() {
            return Err(format!("GUI asset {} is empty", path.display()));
        }
        if required == "spacetheme/css/root.css" && !stylesheet.contains("--st-accent-1") {
            return Err("the SpaceTheme root stylesheet is missing its accent variables".into());
        }
        if required == "aurelia-gui.css" && !stylesheet.contains(".aurelia-auth-shell") {
            return Err("the Aurelia stylesheet is missing the Steam login screen styles".into());
        }
    }

    let mut visited = std::collections::HashSet::new();
    for entry in [
        "spacetheme/css/regular.css",
        "spacetheme/css/startupLogin.custom.css",
        "spacetheme/css/libraryroot.custom.css",
    ] {
        validate_css_imports(&asset_root.join(entry), &mut visited)?;
    }

    Ok(())
}

#[cfg(feature = "desktop-gui")]
fn validate_css_imports(
    stylesheet_path: &std::path::Path,
    visited: &mut std::collections::HashSet<std::path::PathBuf>,
) -> Result<(), String> {
    if !visited.insert(stylesheet_path.to_path_buf()) {
        return Ok(());
    }

    let contents = std::fs::read_to_string(stylesheet_path).map_err(|error| {
        format!(
            "GUI stylesheet {} is unavailable: {error}",
            stylesheet_path.display()
        )
    })?;
    for line in contents.lines().filter(|line| line.contains("@import")) {
        let Some(url) = line.split_once("url(").map(|(_, url)| url) else {
            continue;
        };
        let Some((url, _)) = url.split_once(')') else {
            return Err(format!(
                "invalid CSS import in {}",
                stylesheet_path.display()
            ));
        };
        let url = url.trim().trim_matches('"').trim_matches('\'');
        if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("data:") {
            continue;
        }

        let imported = stylesheet_path
            .parent()
            .ok_or_else(|| format!("stylesheet {} has no parent", stylesheet_path.display()))?
            .join(url);
        if !imported.is_file() {
            return Err(format!(
                "CSS import {url} from {} is missing",
                stylesheet_path.display()
            ));
        }
        validate_css_imports(&imported, visited)?;
    }
    Ok(())
}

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

fn cli_binary_name() -> &'static str {
    if cfg!(windows) {
        "aurelia.exe"
    } else {
        "aurelia"
    }
}
