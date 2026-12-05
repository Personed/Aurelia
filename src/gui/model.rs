use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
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
    #[serde(default)]
    pub collections: Vec<String>,
    #[serde(default)]
    pub store_url: Option<String>,
    #[serde(default, rename = "type")]
    pub app_type: Option<String>,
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

/// A named group of games displayed in SpaceTheme's sidebar and collections grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameGroup {
    pub name: String,
    pub games: Vec<GameSummary>,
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

/// Filter games additionally by update availability or collection name.
pub fn filter_games_with_scope(
    games: &[GameSummary],
    search: &str,
    installed_only: bool,
    updates_only: bool,
    collection: Option<&str>,
) -> Vec<GameSummary> {
    let needle = search.trim().to_ascii_lowercase();
    games
        .iter()
        .filter(|game| !installed_only || game.is_installed)
        .filter(|game| !updates_only || game.update_available)
        .filter(|game| {
            collection.is_none_or(|col| {
                if col == "Installed" {
                    game.is_installed
                } else {
                    game.collections.iter().any(|item| item == col)
                }
            })
        })
        .filter(|game| needle.is_empty() || game.name.to_ascii_lowercase().contains(&needle))
        .cloned()
        .collect()
}

/// Group games into SpaceTheme collection blocks for the sidebar.
pub fn group_games_for_sidebar(games: &[GameSummary]) -> Vec<GameGroup> {
    let mut by_collection: BTreeMap<String, Vec<GameSummary>> = BTreeMap::new();
    let mut uncategorized = Vec::new();
    let mut installed = Vec::new();

    for game in games {
        if game.is_installed {
            installed.push(game.clone());
        }
        if game.collections.is_empty() {
            uncategorized.push(game.clone());
        } else {
            for col in &game.collections {
                by_collection
                    .entry(col.clone())
                    .or_default()
                    .push(game.clone());
            }
        }
    }

    let mut groups = Vec::new();
    if !installed.is_empty() && !by_collection.is_empty() {
        groups.push(GameGroup {
            name: "Installed".into(),
            games: installed,
        });
    }
    for (name, items) in by_collection {
        groups.push(GameGroup { name, games: items });
    }
    if !uncategorized.is_empty() {
        let label = if groups.is_empty() {
            "All Games"
        } else {
            "Uncategorized"
        };
        groups.push(GameGroup {
            name: label.into(),
            games: uncategorized,
        });
    }
    groups
}

/// Collect distinct collections plus an `Installed` pseudo-collection when applicable.
pub fn collect_collections(games: &[GameSummary]) -> Vec<GameGroup> {
    let mut by_name: BTreeMap<String, Vec<GameSummary>> = BTreeMap::new();
    let mut seen_names = HashSet::new();
    let mut installed = Vec::new();

    for game in games {
        if game.is_installed {
            installed.push(game.clone());
        }
        for col in &game.collections {
            seen_names.insert(col.clone());
            by_name.entry(col.clone()).or_default().push(game.clone());
        }
    }

    let mut groups = Vec::new();
    if !installed.is_empty() && !seen_names.contains("Installed") {
        groups.push(GameGroup {
            name: "Installed".into(),
            games: installed,
        });
    }
    for (name, items) in by_name {
        groups.push(GameGroup { name, games: items });
    }
    groups
}

/// A candidate library folder or local disk shown in the install dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallDriveOption {
    pub path: String,
    pub label: String,
    pub free_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub is_steam_library: bool,
}

/// Estimated download/disk requirements returned by `aurelia install --dry-run --json`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct InstallPreview {
    pub app_id: u32,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub download_size: u64,
    #[serde(default)]
    pub disk_size: u64,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub default_language: Option<String>,
}

/// Format a byte size in human-readable units.
pub fn format_bytes_human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Enumerate mounted local disks `(mount_point, volume_name, available_bytes, total_bytes)`.
pub fn system_disks() -> Vec<(String, String, u64, u64)> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for disk in disks.iter() {
        let mount = disk.mount_point().to_string_lossy().to_string();
        if mount.is_empty() || !seen.insert(mount.clone()) {
            continue;
        }
        let name = disk.name().to_string_lossy().trim().to_string();
        out.push((mount, name, disk.available_space(), disk.total_space()));
    }
    out
}

/// Merge Steam libraries (`aurelia libraries`) with local disks for the install disk picker.
pub fn merge_install_targets(
    libraries: Vec<(String, Option<u64>)>,
    disks: &[(String, String, u64, u64)],
) -> Vec<InstallDriveOption> {
    let mut options = Vec::new();
    let mut covered_mounts = HashSet::new();

    for (path, free) in libraries {
        let matched_disk = disks
            .iter()
            .filter(|(mount, _, _, _)| {
                path.to_ascii_lowercase()
                    .starts_with(&mount.to_ascii_lowercase())
            })
            .max_by_key(|(mount, _, _, _)| mount.len());
        if let Some((mount, _, _, _)) = matched_disk {
            covered_mounts.insert(mount.to_ascii_lowercase());
        }
        let total_bytes = matched_disk.map(|(_, _, _, total)| *total);
        options.push(InstallDriveOption {
            label: "Steam Library".into(),
            path,
            free_bytes: free.or_else(|| matched_disk.map(|(_, _, avail, _)| *avail)),
            total_bytes,
            is_steam_library: true,
        });
    }

    for (mount, name, avail, total) in disks {
        if covered_mounts.contains(&mount.to_ascii_lowercase()) || *total == 0 {
            continue;
        }
        let proposed = Path::new(mount)
            .join("SteamLibrary")
            .to_string_lossy()
            .to_string();
        let label = if name.is_empty() {
            format!("Drive {mount}")
        } else {
            format!("{name} ({mount})")
        };
        options.push(InstallDriveOption {
            path: proposed,
            label,
            free_bytes: Some(*avail),
            total_bytes: Some(*total),
            is_steam_library: false,
        });
    }

    options
}

/// Store row returned by `aurelia deals`, `search`, and `wishlist`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct StoreAppRow {
    pub app_id: u32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, rename = "type")]
    pub app_type: Option<String>,
    #[serde(default)]
    pub is_free: bool,
    #[serde(default)]
    pub price: Option<String>,
    #[serde(default)]
    pub original_price: Option<String>,
    #[serde(default)]
    pub discount_pct: i32,
    #[serde(default)]
    pub discount_end_date: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub reviews: Option<String>,
    #[serde(default)]
    pub assets: GameAssets,
}

impl StoreAppRow {
    /// Display title with a safe fallback when a wishlist item lacks metadata.
    pub fn display_name(&self) -> String {
        self.name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map_or_else(|| format!("App {}", self.app_id), str::to_owned)
    }

    /// Best header artwork URL, falling back to the flat Steam CDN header.
    pub fn header_url(&self) -> String {
        self.assets
            .header
            .clone()
            .or_else(|| self.assets.hero.clone())
            .or_else(|| self.assets.capsule.clone())
            .unwrap_or_else(|| {
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/header.jpg",
                    self.app_id
                )
            })
    }
}

/// Active store event or sale returned by `aurelia events --json`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct StoreEventItem {
    #[serde(default)]
    pub gid: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub start: u64,
    #[serde(default)]
    pub end: u64,
    #[serde(default)]
    pub associated_id: u32,
    #[serde(default)]
    pub associated_name: String,
}

/// Store tag entry on [`StoreAppDetail`].
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct StoreTagItem {
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub name: Option<String>,
}

/// Purchase option (package or bundle) on [`StoreAppDetail`].
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct StorePurchaseOptionItem {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub price: Option<String>,
    #[serde(default)]
    pub original_price: Option<String>,
    #[serde(default)]
    pub discount_pct: i32,
    #[serde(default)]
    pub bundle_discount_pct: i32,
    #[serde(default)]
    pub included_games: u32,
}

/// DLC summary on [`StoreAppDetail`].
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct StoreDlcItem {
    pub app_id: u32,
    #[serde(default)]
    pub name: Option<String>,
}

/// Full store product page returned by `aurelia info <app_id> --json`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct StoreAppDetail {
    pub app_id: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "type")]
    pub app_type: String,
    #[serde(default)]
    pub is_free: bool,
    #[serde(default)]
    pub early_access: bool,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub full_description: String,
    #[serde(default)]
    pub developers: Vec<String>,
    #[serde(default)]
    pub publishers: Vec<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub coming_soon: bool,
    #[serde(default)]
    pub price: Option<String>,
    #[serde(default)]
    pub original_price: Option<String>,
    #[serde(default)]
    pub discount_pct: i32,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub reviews: Option<String>,
    #[serde(default)]
    pub store_url: Option<String>,
    #[serde(default)]
    pub assets: GameAssets,
    #[serde(default)]
    pub screenshots: Vec<String>,
    #[serde(default)]
    pub tags: Vec<StoreTagItem>,
    #[serde(default)]
    pub purchase_options: Vec<StorePurchaseOptionItem>,
    #[serde(default)]
    pub dlc: Vec<StoreDlcItem>,
}

/// Wishlist summary returned by `aurelia wishlist --json`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct WishlistData {
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub items: Vec<StoreAppRow>,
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
