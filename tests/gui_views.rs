use aurelia::gui::GameSummary;
use aurelia::gui::cli::CliCommand;
use aurelia::gui::views::{GameAction, available_game_actions, command_for_action, primary_action};

#[test]
fn install_is_the_primary_action_for_games_not_installed() {
    let game = GameSummary {
        app_id: 570,
        name: "Dota 2".into(),
        is_installed: false,
        update_available: false,
        ..Default::default()
    };

    assert_eq!(primary_action(&game), GameAction::Install);
    assert_eq!(primary_action(&game).label(), "Install");
    assert_eq!(available_game_actions(&game), [GameAction::Install]);
    assert_eq!(
        command_for_action(GameAction::Install, game.app_id),
        CliCommand::Install { app_id: 570 }
    );
}

#[test]
fn updates_are_primary_and_play_remains_available_for_installed_games() {
    let game = GameSummary {
        app_id: 440,
        name: "Team Fortress 2".into(),
        is_installed: true,
        update_available: true,
        ..Default::default()
    };

    assert_eq!(primary_action(&game), GameAction::Update);
    assert_eq!(primary_action(&game).label(), "Update");
    assert_eq!(
        available_game_actions(&game),
        [GameAction::Update, GameAction::Play]
    );
    assert_eq!(
        command_for_action(GameAction::Update, game.app_id),
        CliCommand::Update { app_id: 440 }
    );
    assert_eq!(
        command_for_action(GameAction::Play, game.app_id),
        CliCommand::Play { app_id: 440 }
    );
}

#[test]
fn play_is_primary_for_an_installed_game_without_an_update() {
    let game = GameSummary {
        app_id: 730,
        name: "Counter-Strike 2".into(),
        is_installed: true,
        update_available: false,
        ..Default::default()
    };

    assert_eq!(primary_action(&game), GameAction::Play);
    assert_eq!(primary_action(&game).label(), "Play");
    assert_eq!(available_game_actions(&game), [GameAction::Play]);
    assert_eq!(
        command_for_action(GameAction::Play, game.app_id),
        CliCommand::Play { app_id: 730 }
    );
}
