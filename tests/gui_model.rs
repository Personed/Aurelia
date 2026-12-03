use aurelia::gui::{GameSummary, cli_binary_for, filter_games};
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
