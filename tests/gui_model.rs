use aurelia::gui::{
    GameSummary, cli_binary_for, collect_collections, filter_games, filter_games_with_scope,
    group_games_for_sidebar, merge_install_targets,
};
use std::path::Path;

fn game(app_id: u32, name: &str, is_installed: bool) -> GameSummary {
    serde_json::from_value(serde_json::json!({
        "app_id": app_id,
        "name": name,
        "is_installed": is_installed,
    }))
    .unwrap()
}

#[test]
fn search_and_installed_filter_use_the_cli_library_fields() {
    let games = vec![
        game(10, "Celeste", true),
        game(20, "Sea of Stars", false),
        game(30, "Stardew Valley", true),
    ];

    let filtered = filter_games(&games, "sTaR", true);

    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].app_id, 30);
}

#[test]
fn cli_binary_is_resolved_beside_the_gui_executable() {
    let directory = Path::new(if cfg!(windows) {
        r"C:\Apps\Aurelia"
    } else {
        "/opt/aurelia"
    });
    let gui_name = if cfg!(windows) {
        "aurelia-gui.exe"
    } else {
        "aurelia-gui"
    };
    let cli_name = if cfg!(windows) {
        "aurelia.exe"
    } else {
        "aurelia"
    };

    assert_eq!(
        cli_binary_for(&directory.join(gui_name)),
        directory.join(cli_name)
    );
}

#[test]
fn groups_and_filters_games_by_collection_and_updates() {
    let games: Vec<GameSummary> = serde_json::from_value(serde_json::json!([
        {
            "app_id": 10,
            "name": "Celeste",
            "is_installed": true,
            "update_available": true,
            "collections": ["Favorites"]
        },
        {
            "app_id": 20,
            "name": "Hades",
            "is_installed": false,
            "update_available": false,
            "collections": ["Favorites"]
        },
        {
            "app_id": 30,
            "name": "Portal 2",
            "is_installed": true,
            "update_available": false,
            "collections": []
        }
    ]))
    .unwrap();

    let groups = group_games_for_sidebar(&games);
    assert_eq!(groups[0].name, "Installed");
    assert_eq!(groups[0].games.len(), 2);
    assert_eq!(groups[1].name, "Favorites");
    assert_eq!(groups[2].name, "Uncategorized");

    let cols = collect_collections(&games);
    assert_eq!(cols.len(), 2);

    let updates = filter_games_with_scope(&games, "", false, true, Some("Favorites"));
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].app_id, 10);
}

#[test]
fn merges_steam_libraries_and_additional_local_disks() {
    let libraries = vec![(r"C:\Steam".to_string(), Some(50_000_000_000))];
    let disks = vec![
        (
            r"C:\".to_string(),
            "System".to_string(),
            50_000_000_000,
            250_000_000_000,
        ),
        (
            r"D:\".to_string(),
            "Games".to_string(),
            400_000_000_000,
            1_000_000_000_000,
        ),
    ];

    let merged = merge_install_targets(libraries, &disks);
    assert_eq!(merged.len(), 2);
    assert!(merged[0].is_steam_library);
    assert_eq!(merged[0].path, r"C:\Steam");
    assert_eq!(merged[0].total_bytes, Some(250_000_000_000));
    assert!(!merged[1].is_steam_library);
    assert!(merged[1].path.contains("SteamLibrary"));
    assert_eq!(merged[1].free_bytes, Some(400_000_000_000));
}
