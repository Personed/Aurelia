use super::super::{GameSummary, cli::CliCommand};

#[cfg(feature = "desktop-gui")]
use super::{
    OperationView, WindowControls, download_arrow_svg, folder_svg, open_external_url,
    open_path_in_file_manager, play_triangle_svg, refresh_svg, spacetheme_brand_mark, store_svg,
};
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

/// SpaceTheme startup login window shown before the Steam library is ready.
#[cfg(feature = "desktop-gui")]
#[component]
pub(crate) fn LoginView(
    loading: bool,
    bridge_error: Option<String>,
    operation: Option<OperationView>,
    busy: bool,
    on_login: EventHandler<()>,
    on_cancel_login: EventHandler<()>,
) -> Element {
    let version = env!("CARGO_PKG_VERSION");
    let login = match operation.as_ref() {
        Some(OperationView::Login {
            message,
            qr_svg,
            error,
        }) => Some((message.as_str(), qr_svg.as_deref(), *error)),
        _ => None,
    };
    let has_error = bridge_error.is_some() || login.is_some_and(|(_, _, error)| error);

    rsx! {
        main { class: "aurelia-auth-shell",
            header {
                class: "auth-topbar",
                onmousedown: move |_| dioxus::desktop::window().drag(),
                ondoubleclick: move |_| {
                    let window = dioxus::desktop::window();
                    window.set_maximized(!window.is_maximized());
                },
                div { class: "auth-window-title",
                    div { class: "st-wordmark",
                        {spacetheme_brand_mark()}
                        span { class: "st-wordmark-text",
                            span { class: "st-wordmark-light", "Aurelia" }
                            span { class: "st-wordmark-bold", "Space" }
                        }
                    }
                    span { class: "auth-window-caption", "Sign in to Steam · v{version}" }
                }
                WindowControls {}
            }
            div { class: "auth-frame",
                section { class: "auth-content",
                    section { class: "auth-card auth-form-card",
                        span { class: "auth-field-label", "SIGN IN WITH STEAM ACCOUNT" }
                        h1 { "Sign in to Steam" }
                        p { class: "auth-card-description",
                            "Aurelia connects to your Steam library using Steam Mobile QR approval without storing your password."
                        }
                        div { class: if has_error { "auth-input-box error" } else { "auth-input-box" },
                            span { class: "auth-input-key", "Method" }
                            span { class: "auth-input-val", "Steam Mobile QR" }
                        }
                        div { class: "auth-input-box",
                            span { class: "auth-input-key", "Session" }
                            span { class: "auth-input-val",
                                if loading {
                                    "Checking saved session…"
                                } else if busy {
                                    "Awaiting confirmation"
                                } else if has_error {
                                    "Attention required"
                                } else {
                                    "Ready to connect"
                                }
                            }
                        }
                        div { class: "auth-remember-row",
                            span { class: "auth-check-pill", "✓" }
                            span { "Encrypted local session managed by Aurelia" }
                        }
                        if let Some(error) = bridge_error {
                            div { class: "auth-error-message", "{error}" }
                        }
                        if busy {
                            button {
                                class: "aurelia-button auth-cancel-btn",
                                onclick: move |_| on_cancel_login.call(()),
                                "Cancel sign in"
                            }
                        } else {
                            button {
                                class: "aurelia-button primary auth-primary",
                                disabled: loading,
                                onclick: move |_| on_login.call(()),
                                if login.is_some() { "Try again" } else { "Sign in with Steam" }
                            }
                        }
                        p { class: "auth-card-footnote",
                            "Keep Steam Mobile open while Aurelia verifies your approval."
                        }
                    }
                    section { class: "auth-card auth-qr-card",
                        span { class: "auth-field-label", "OR SIGN IN WITH QR" }
                        div {
                            class: if login.is_some_and(|(_, _, error)| error) {
                                "auth-qr-well error"
                            } else {
                                "auth-qr-well"
                            },
                            if let Some((message, qr_svg, error)) = login {
                                if let Some(svg) = qr_svg {
                                    div { class: "auth-qr", dangerous_inner_html: "{svg}" }
                                } else if error {
                                    div { class: "auth-login-icon", "!" }
                                } else {
                                    div { class: "st-radial-loader" }
                                }
                                p { class: "auth-status", "{message}" }
                            } else if loading {
                                div { class: "st-radial-loader" }
                                p { class: "auth-status", "Checking your Steam session…" }
                            } else {
                                div { class: "auth-qr-placeholder",
                                    div { class: "auth-qr-badge",
                                        svg {
                                            width: "28",
                                            height: "28",
                                            view_box: "0 0 24 24",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2",
                                            rect { x: "3", y: "3", width: "7", height: "7", rx: "1" }
                                            rect { x: "14", y: "3", width: "7", height: "7", rx: "1" }
                                            rect { x: "3", y: "14", width: "7", height: "7", rx: "1" }
                                            path { d: "M14 14h3v3h-3zM17 17h4v4h-4zM14 20h2" }
                                        }
                                    }
                                    strong { style: "color: #ffffff; font-size: 13px;", "Steam Mobile QR" }
                                    span { "Select \"Sign in with Steam\" to generate a secure login QR code." }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(feature = "desktop-gui")]
#[component]
pub(crate) fn GameDetailsView(
    game: Option<GameSummary>,
    operation: Option<OperationView>,
    busy: bool,
    on_action: EventHandler<GameAction>,
    on_stop: EventHandler<()>,
    on_refresh: EventHandler<()>,
    on_go_home: EventHandler<()>,
) -> Element {
    let Some(game) = game else {
        return rsx! {
            section { class: "game-details-panel empty-selection",
                div { class: "empty-icon", "A" }
                h2 { "Select a game" }
                p { "Choose a title from your sidebar or return to Library Home." }
                button {
                    class: "aurelia-button primary",
                    onclick: move |_| on_go_home.call(()),
                    "Open Library Home"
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
    let mut logo_failed = use_signal(|| false);
    let app_id = game.app_id;
    use_effect(use_reactive!(|app_id| {
        let _ = app_id;
        logo_failed.set(false);
    }));

    let status_label = if !game.is_installed {
        "Not installed"
    } else if game.update_available {
        "Update available"
    } else {
        "Up to date"
    };
    let status_class = if !game.is_installed {
        "st-meta-val"
    } else if game.update_available {
        "st-meta-val warn"
    } else {
        "st-meta-val good"
    };
    let platform_label = game.platform.as_deref().unwrap_or("Steam").to_string();
    let type_label = game.app_type.as_deref().unwrap_or("Game").to_string();

    rsx! {
        section { class: "game-details-panel",
            div { class: "game-hero",
                if let Some(url) = art {
                    img { src: "{url}", alt: "", class: "game-hero-image" }
                }
                div { class: "game-hero-shade" }
                div { class: "st-hero-tags",
                    for col in game.collections.iter().take(4) {
                        span { key: "{col}", class: "st-hero-tag", "{col}" }
                    }
                    if game.is_installed {
                        span { class: "st-hero-tag", "Installed" }
                    }
                    if game.update_available {
                        span { class: "st-hero-tag update", "Update" }
                    }
                }
                div { class: "game-hero-caption",
                    if let Some(logo) = game.assets.logo.as_deref() {
                        if !logo_failed() {
                            img {
                                class: "game-hero-logo",
                                src: "{logo}",
                                alt: "{game.name}",
                                onerror: move |_| logo_failed.set(true),
                            }
                        } else {
                            h1 { "{game.name}" }
                        }
                    } else {
                        h1 { "{game.name}" }
                    }
                }
            }

            div { class: "st-playbar",
                div { class: "st-playbar-left",
                    div { class: "st-playbar-buttons",
                        for action in actions {
                            button {
                                key: "{action.label()}",
                                class: if action == GameAction::Play {
                                    if action == primary {
                                        "aurelia-button play st-play-primary"
                                    } else {
                                        "aurelia-button play st-play-secondary"
                                    }
                                } else if action == primary {
                                    "aurelia-button install st-play-primary"
                                } else {
                                    "aurelia-button install st-play-secondary"
                                },
                                disabled: busy,
                                onclick: move |_| on_action.call(action),
                                if action == GameAction::Play {
                                    {play_triangle_svg()}
                                } else {
                                    {download_arrow_svg()}
                                }
                                span { "{action.label()}" }
                            }
                        }
                    }
                    div { class: "st-playbar-meta",
                        div { class: "st-meta-item",
                            span { class: "{status_class}", "{status_label}" }
                            span { class: "st-meta-label", "Install Status" }
                        }
                        div { class: "st-meta-item",
                            span { class: "st-meta-val", "{platform_label}" }
                            span { class: "st-meta-label", "Platform" }
                        }
                        div { class: "st-meta-item",
                            span { class: "st-meta-val", "{app_id}" }
                            span { class: "st-meta-label", "App ID" }
                        }
                        div { class: "st-meta-item",
                            span { class: "st-meta-val", "{type_label}" }
                            span { class: "st-meta-label", "Type" }
                        }
                    }
                }
                div { class: "st-playbar-tools",
                    if let Some(path) = game.install_path.clone() {
                        button {
                            class: "st-tool-btn",
                            title: "Open install folder",
                            onclick: move |_| open_path_in_file_manager(&path),
                            {folder_svg()}
                        }
                    }
                    if let Some(store_url) = game.store_url.clone() {
                        button {
                            class: "st-tool-btn",
                            title: "Open Store Page",
                            onclick: move |_| open_external_url(&store_url),
                            {store_svg()}
                        }
                    }
                    button {
                        class: "st-tool-btn",
                        title: "Refresh game state",
                        onclick: move |_| on_refresh.call(()),
                        {refresh_svg()}
                    }
                }
            }

            div { class: "st-gamepage-grid",
                div { class: "st-gamepage-col",
                    if let Some(OperationView::Game { action, app_id: op_app_id, message, progress, error }) = operation {
                        if op_app_id == app_id {
                            div { class: if error { "operation-status error" } else { "operation-status" },
                                div { class: "operation-heading",
                                    strong { "{action.label()} • App {op_app_id}" }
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
                        }
                    }
                    div { class: "st-panel-card",
                        div { class: "st-panel-card-header",
                            span { "Installation & Launch" }
                            span { "{status_label}" }
                        }
                        div { class: "st-subcard",
                            div { class: "st-detail-row",
                                span { class: "st-detail-label", "Title" }
                                span { class: "st-detail-value", "{game.name}" }
                            }
                            div { class: "st-detail-row",
                                span { class: "st-detail-label", "Install directory" }
                                span { class: "st-detail-value",
                                    "{game.install_path.as_deref().unwrap_or(\"Not installed locally\")}"
                                }
                            }
                            div { class: "st-detail-row",
                                span { class: "st-detail-label", "Updates" }
                                span { class: "st-detail-value",
                                    if game.update_available { "Update pending" } else { "Current" }
                                }
                            }
                        }
                    }
                }
                div { class: "st-gamepage-col",
                    div { class: "st-panel-card",
                        div { class: "st-panel-card-header",
                            span { "Collections" }
                            span { "{game.collections.len()}" }
                        }
                        div { class: "st-subcard",
                            if game.collections.is_empty() {
                                span { class: "st-detail-label", "No collections assigned" }
                            } else {
                                for col in game.collections.iter() {
                                    div { key: "{col}", class: "st-detail-row",
                                        span { class: "st-detail-value", "{col}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
