use super::super::{GameSummary, cli::CliCommand};

#[cfg(feature = "desktop-gui")]
use dioxus::prelude::*;

/// Actions available for a selected game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameAction {
    Install,
    Update,
    Play,
}

impl GameAction {
    /// User-facing label for a game action.
    pub fn label(self) -> &'static str {
        match self {
            Self::Install => "Install",
            Self::Update => "Update",
            Self::Play => "Play",
        }
    }
}

/// Pick the selected game's primary action.
pub fn primary_action(game: &GameSummary) -> GameAction {
    if !game.is_installed {
        GameAction::Install
    } else if game.update_available {
        GameAction::Update
    } else {
        GameAction::Play
    }
}

/// Return each game action the detail panel should offer.
pub fn available_game_actions(game: &GameSummary) -> Vec<GameAction> {
    if !game.is_installed {
        vec![GameAction::Install]
    } else if game.update_available {
        vec![GameAction::Update, GameAction::Play]
    } else {
        vec![GameAction::Play]
    }
}

/// Convert a visible action to the corresponding Aurelia CLI command.
pub fn command_for_action(action: GameAction, app_id: u32) -> CliCommand {
    match action {
        GameAction::Install => CliCommand::Install { app_id },
        GameAction::Update => CliCommand::Update { app_id },
        GameAction::Play => CliCommand::Play { app_id },
    }
}

#[cfg(feature = "desktop-gui")]
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ProgressView {
    pub percent: f64,
    pub detail: String,
}

#[cfg(feature = "desktop-gui")]
#[derive(Clone, Debug, PartialEq)]
pub(super) enum OperationView {
    Login {
        message: String,
        qr_svg: Option<String>,
        error: bool,
    },
    Game {
        action: GameAction,
        app_id: u32,
        message: String,
        progress: Option<ProgressView>,
        error: bool,
    },
}

#[cfg(feature = "desktop-gui")]
#[component]
pub(crate) fn GameDetailsView(
    game: Option<GameSummary>,
    operation: Option<OperationView>,
    busy: bool,
    on_action: EventHandler<GameAction>,
    on_login: EventHandler<()>,
    on_stop: EventHandler<()>,
    on_cancel_login: EventHandler<()>,
) -> Element {
    let Some(game) = game else {
        return rsx! {
            section { class: "game-details-panel empty-selection",
                div { class: "empty-icon", "A" }
                h2 { "Your Steam library" }
                p { "Sign in with Steam to sync your games, or choose a game from the library." }
                button {
                    class: "aurelia-button primary",
                    disabled: busy,
                    onclick: move |_| on_login.call(()),
                    "Sign in with Steam"
                }
                if let Some(OperationView::Login { message, qr_svg, error }) = operation {
                    div { class: if error { "operation-status error login-status" } else { "operation-status login-status" },
                        if let Some(svg) = qr_svg {
                            div { class: "login-qr", dangerous_inner_html: "{svg}" }
                        }
                        div { class: "login-copy",
                            strong { "Steam sign in" }
                            p { "{message}" }
                            button {
                                class: "text-button",
                                onclick: move |_| on_cancel_login.call(()),
                                "Cancel sign in"
                            }
                        }
                    }
                }
            }
        };
    };

    let art = game
        .assets
        .hero
        .as_ref()
        .or(game.assets.header.as_ref())
        .or(game.assets.capsule.as_ref());
    let primary = primary_action(&game);
    let actions = available_game_actions(&game);

    rsx! {
        section { class: "game-details-panel",
            div { class: "game-hero",
                if let Some(url) = art {
                    img { src: "{url}", alt: "", class: "game-hero-image" }
                }
                div { class: "game-hero-shade" }
                div { class: "game-hero-caption",
                    span { class: "eyebrow", "AURELIA LIBRARY" }
                    h1 { "{game.name}" }
                    span { class: "game-app-id", "APP {game.app_id}" }
                }
            }
            div { class: "game-detail-content",
                div { class: "game-status-row",
                    if game.is_installed {
                        span { class: "status-chip installed", "Installed" }
                    } else {
                        span { class: "status-chip available", "In your library" }
                    }
                    if game.update_available {
                        span { class: "status-chip update", "Update available" }
                    }
                    if let Some(platform) = game.platform.as_deref() {
                        span { class: "status-chip platform", "{platform}" }
                    }
                }
                div { class: "game-actions",
                    for action in actions {
                        button {
                            key: "{action.label()}",
                            class: if action == primary { "aurelia-button primary" } else { "aurelia-button" },
                            disabled: busy,
                            onclick: move |_| on_action.call(action),
                            "{action.label()}"
                        }
                    }
                    button {
                        class: "aurelia-button sign-in-action",
                        disabled: busy,
                        onclick: move |_| on_login.call(()),
                        "Steam sign in"
                    }
                }
                if let Some(operation) = operation {
                    match operation {
                        OperationView::Game { action, app_id, message, progress, error } => rsx! {
                            div { class: if error { "operation-status error" } else { "operation-status" },
                                div { class: "operation-heading",
                                    strong { "{action.label()} • {app_id}" }
                                    if busy && matches!(action, GameAction::Install | GameAction::Update) {
                                        button {
                                            class: "text-button",
                                            onclick: move |_| on_stop.call(()),
                                            "Stop download"
                                        }
                                    } else if busy && action == GameAction::Play {
                                        button {
                                            class: "text-button",
                                            onclick: move |_| on_stop.call(()),
                                            "Stop game"
                                        }
                                    }
                                }
                                p { "{message}" }
                                if let Some(progress) = progress {
                                    progress { max: "100", value: "{progress.percent}" }
                                    span { class: "progress-detail", "{progress.detail}" }
                                }
                            }
                        },
                        OperationView::Login { message, qr_svg, error } => rsx! {
                            div { class: if error { "operation-status error login-status" } else { "operation-status login-status" },
                                if let Some(svg) = qr_svg {
                                    div { class: "login-qr", dangerous_inner_html: "{svg}" }
                                }
                                div { class: "login-copy",
                                    strong { "Steam sign in" }
                                    p { "{message}" }
                                    button {
                                        class: "text-button",
                                        onclick: move |_| on_cancel_login.call(()),
                                        "Cancel sign in"
                                    }
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}
