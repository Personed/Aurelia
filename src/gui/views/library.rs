//! Main library screen and Aurelia CLI task coordination.

#[cfg(feature = "desktop-gui")]
use super::game_details::{GameDetailsView, LoginView, OperationView, ProgressView};
#[cfg(feature = "desktop-gui")]
use super::{GameAction, command_for_action};
#[cfg(feature = "desktop-gui")]
use crate::gui::cli::{CliBridge, CliCommand, CliEvent};
#[cfg(feature = "desktop-gui")]
use crate::gui::{GameSummary, filter_games};
#[cfg(feature = "desktop-gui")]
use dioxus::core::Task;
#[cfg(feature = "desktop-gui")]
use dioxus::prelude::*;

#[cfg(feature = "desktop-gui")]
#[component]
pub(crate) fn LibraryView() -> Element {
    let bridge = use_signal(|| CliBridge::discover().map_err(|error| error.to_string()));
    let mut games = use_signal(Vec::<GameSummary>::new);
    let mut loading = use_signal(|| true);
    let mut load_error = use_signal(|| None::<String>);
    let mut library_ready = use_signal(|| false);
    let mut search = use_signal(String::new);
    let mut installed_only = use_signal(|| false);
    let mut selected_id = use_signal(|| None::<u32>);
    let mut refresh = use_signal(|| 0_u64);
    let operation = use_signal(|| None::<OperationView>);
    let active_task = use_signal(|| None::<Task>);

    use_effect(move || {
        let _refresh_generation = refresh();
        loading.set(true);
        load_error.set(None);
        match bridge.read().clone() {
            Ok(bridge) => {
                spawn(async move {
                    match bridge.session_is_authenticated().await {
                        Ok(true) => {
                            library_ready.set(true);
                            match bridge.list_games().await {
                                Ok(result) => {
                                    if selected_id().is_none() {
                                        selected_id.set(result.first().map(|game| game.app_id));
                                    }
                                    games.set(result);
                                }
                                Err(error) => load_error.set(Some(error.to_string())),
                            }
                        }
                        Ok(false) => {
                            library_ready.set(false);
                            selected_id.set(None);
                            games.set(Vec::new());
                        }
                        Err(error) => load_error.set(Some(error.to_string())),
                    }
                    loading.set(false);
                });
            }
            Err(error) => {
                load_error.set(Some(error));
                loading.set(false);
            }
        }
    });

    let game_list = games.read().clone();
    let search_text = search.read().clone();
    let filtered_games = filter_games(&game_list, &search_text, installed_only());
    let selected = selected_id();
    let selected_game = filtered_games
        .iter()
        .find(|game| Some(game.app_id) == selected)
        .cloned()
        .or_else(|| filtered_games.first().cloned());
    let busy = active_task.read().is_some();
    let operation_view = operation.read().clone();
    let current_error = load_error.read().clone();
    let visible_count = filtered_games.len();
    let total_count = game_list.len();
    let version = env!("CARGO_PKG_VERSION");

    if !library_ready() {
        return rsx! {
            LoginView {
                loading: loading(),
                bridge_error: current_error,
                operation: operation_view,
                busy,
                on_login: move |_| start_qr_login(bridge, operation, active_task, refresh, library_ready),
                on_cancel_login: move |_| cancel_qr_login(operation, active_task),
            }
        };
    }

    rsx! {
        main { class: "aurelia-library",
            header { class: "aurelia-topbar",
                div { class: "brand-lockup",
                    div { class: "brand-mark", "A" }
                    div {
                        strong { "AURELIA" }
                        span { "SPACE THEME FOR STEAM" }
                    }
                }
                div { class: "topbar-actions",
                    span { class: "connection-label", "STEAM LIBRARY" }
                    button {
                        class: "aurelia-button primary sign-in-button",
                        disabled: busy,
                        onclick: move |_| start_qr_login(bridge, operation, active_task, refresh, library_ready),
                        "Switch Steam account"
                    }
                    button {
                        class: "icon-button refresh-button",
                        title: "Refresh library",
                        onclick: move |_| refresh += 1,
                        "↻"
                    }
                }
            }
            div { class: "library-layout",
                aside { class: "library-sidebar",
                    div { class: "sidebar-heading",
                        div {
                            span { class: "eyebrow", "YOUR COLLECTION" }
                            h2 { "Library" }
                        }
                        span { class: "game-count", "{total_count}" }
                    }
                    label { class: "search-field",
                        span { class: "search-icon", "⌕" }
                        input {
                            r#type: "search",
                            placeholder: "Search your games",
                            value: "{search_text}",
                            oninput: move |event| search.set(event.value()),
                        }
                    }
                    button {
                        class: if installed_only() { "filter-toggle active" } else { "filter-toggle" },
                        onclick: move |_| installed_only.toggle(),
                        span { class: "filter-dot" }
                        "Installed"
                        span { class: "filter-count", "{game_list.iter().filter(|game| game.is_installed).count()}" }
                    }
                    div { class: "game-list-heading",
                        span { "ALL GAMES" }
                        span { "{visible_count}" }
                    }
                    div { class: "game-list",
                        if loading() && game_list.is_empty() {
                            div { class: "library-state loading-state",
                                div { class: "st-radial-loader" }
                                span { "Loading your library…" }
                            }
                        } else if let Some(error) = current_error.as_deref() {
                            div { class: "library-state error-state",
                                strong { "Couldn't load the library" }
                                p { "{error}" }
                                button {
                                    class: "aurelia-button",
                                    onclick: move |_| refresh += 1,
                                    "Try again"
                                }
                            }
                        } else if filtered_games.is_empty() {
                            div { class: "library-state empty-state",
                                strong { if search_text.is_empty() { "No games yet" } else { "No matches" } }
                                p { if search_text.is_empty() { "This Steam account has no games in its library yet." } else { "Try another search or clear the installed filter." } }
                            }
                        } else {
                            for game in filtered_games.iter() {
                                {
                                    let app_id = game.app_id;
                                    let is_selected = selected_game.as_ref().is_some_and(|current| current.app_id == app_id);
                                    let artwork = game.assets.header.as_ref().or(game.assets.capsule.as_ref());
                                    rsx! {
                                        button {
                                            key: "{app_id}",
                                            class: if is_selected { "game-list-item selected" } else { "game-list-item" },
                                            onclick: move |_| selected_id.set(Some(app_id)),
                                            if let Some(url) = artwork {
                                                img { class: "game-list-art", src: "{url}", alt: "" }
                                            } else {
                                                div { class: "game-list-art placeholder-art", "A" }
                                            }
                                            div { class: "game-list-copy",
                                                strong { "{game.name}" }
                                                span { if game.is_installed { "Installed" } else { "In library" } }
                                            }
                                            if game.update_available {
                                                span { class: "update-indicator", title: "Update available" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    footer { class: "sidebar-footer",
                        span { class: "online-indicator" }
                        span { "Aurelia desktop" }
                        span { class: "footer-version", "{version}" }
                    }
                }
                section { class: "library-main",
                    GameDetailsView {
                        game: selected_game.clone(),
                        operation: operation_view,
                        busy,
                        on_action: move |action| {
                            if let Some(game) = selected_game.clone() {
                                start_game_action(bridge, operation, active_task, refresh, action, game);
                            }
                        },
                        on_login: move |_| start_qr_login(bridge, operation, active_task, refresh, library_ready),
                        on_stop: move |_| request_stop(bridge, operation),
                        on_cancel_login: move |_| cancel_qr_login(operation, active_task),
                    }
                }
            }
        }
    }
}

#[cfg(feature = "desktop-gui")]
fn start_qr_login(
    bridge: Signal<Result<CliBridge, String>>,
    mut operation: Signal<Option<OperationView>>,
    mut active_task: Signal<Option<Task>>,
    mut refresh: Signal<u64>,
    mut library_ready: Signal<bool>,
) {
    let bridge = match bridge.read().clone() {
        Ok(bridge) => bridge,
        Err(error) => {
            operation.set(Some(OperationView::Login {
                message: error,
                qr_svg: None,
                error: true,
            }));
            return;
        }
    };
    operation.set(Some(OperationView::Login {
        message: "Waiting for a secure QR challenge from Steam…".into(),
        qr_svg: None,
        error: false,
    }));

    let task = spawn(async move {
        let mut message = "Waiting for Steam…".to_string();
        let mut qr_svg = None;
        let mut error = false;
        let mut signed_in = false;
        match bridge.start(CliCommand::LoginQr).await {
            Ok(mut process) => {
                while let Some(event) = process.next_event().await {
                    match event {
                        CliEvent::QrChallenge { url } => {
                            qr_svg = make_qr_svg(&url);
                            message = "Scan this QR code with the Steam Mobile app.".into();
                        }
                        CliEvent::QrScanned => {
                            message = "QR scanned. Approve the sign-in in Steam Mobile.".into();
                        }
                        CliEvent::AwaitingConfirmation { message: detail } => {
                            message = detail;
                        }
                        CliEvent::GuardRequired { kind } => {
                            message = format!(
                                "Steam requires {kind} confirmation. Complete it in Steam Mobile, then try again."
                            );
                        }
                        CliEvent::Result {
                            ok,
                            message: detail,
                            ..
                        } => {
                            signed_in = ok;
                            error = !ok;
                            message = detail;
                        }
                        CliEvent::Error { message: detail } => {
                            error = true;
                            message = detail;
                        }
                        CliEvent::Progress { .. } => {}
                    }
                    operation.set(Some(OperationView::Login {
                        message: message.clone(),
                        qr_svg: qr_svg.clone(),
                        error,
                    }));
                }
                match process.wait().await {
                    Ok(status) if status.success() => {
                        signed_in = true;
                        if !error && qr_svg.is_none() {
                            message = "Steam sign-in completed.".into();
                        }
                    }
                    Ok(status) => {
                        if !error {
                            message = format!("Steam sign-in ended with {status}.");
                        }
                        error = true;
                    }
                    Err(wait_error) => {
                        message = wait_error.to_string();
                        error = true;
                    }
                }
            }
            Err(start_error) => {
                message = start_error.to_string();
                error = true;
            }
        }
        operation.set(Some(OperationView::Login {
            message,
            qr_svg,
            error,
        }));
        if signed_in && !error {
            library_ready.set(true);
            refresh += 1;
        }
        active_task.set(None);
    });
    active_task.set(Some(task));
}

#[cfg(feature = "desktop-gui")]
fn start_game_action(
    bridge: Signal<Result<CliBridge, String>>,
    mut operation: Signal<Option<OperationView>>,
    mut active_task: Signal<Option<Task>>,
    mut refresh: Signal<u64>,
    action: GameAction,
    game: GameSummary,
) {
    let bridge = match bridge.read().clone() {
        Ok(bridge) => bridge,
        Err(error) => {
            operation.set(Some(game_operation(action, game.app_id, error, None, true)));
            return;
        }
    };
    let command = command_for_action(action, game.app_id);
    operation.set(Some(game_operation(
        action,
        game.app_id,
        format!("Starting {}…", action.label().to_lowercase()),
        None,
        false,
    )));

    let task = spawn(async move {
        let mut message = format!("Starting {}…", action.label().to_lowercase());
        let mut progress = None;
        let mut error = false;
        let mut process = match bridge.start(command).await {
            Ok(process) => process,
            Err(start_error) => {
                operation.set(Some(game_operation(
                    action,
                    game.app_id,
                    start_error.to_string(),
                    None,
                    true,
                )));
                active_task.set(None);
                return;
            }
        };

        while let Some(event) = process.next_event().await {
            match event {
                CliEvent::Progress {
                    state,
                    bytes_done,
                    total_bytes,
                    percent,
                    file,
                    ..
                } => {
                    message = match state.as_str() {
                        "queued" => "Waiting for the install queue…".into(),
                        "verifying" => "Verifying game files…".into(),
                        "moving" => "Finishing installation…".into(),
                        _ => "Downloading game files…".into(),
                    };
                    let detail = file.unwrap_or_else(|| {
                        format!(
                            "{} / {} bytes",
                            format_bytes(bytes_done),
                            format_bytes(total_bytes)
                        )
                    });
                    progress = Some(ProgressView { percent, detail });
                }
                CliEvent::Result {
                    ok,
                    message: detail,
                    ..
                } => {
                    message = detail;
                    error = !ok;
                }
                CliEvent::Error { message: detail } => {
                    message = detail;
                    error = true;
                }
                _ => {}
            }
            operation.set(Some(game_operation(
                action,
                game.app_id,
                message.clone(),
                progress.clone(),
                error,
            )));
        }

        match process.wait().await {
            Ok(status) if !status.success() => {
                if !error {
                    message = format!("Aurelia CLI exited with {status}.");
                }
                error = true;
            }
            Err(wait_error) => {
                message = wait_error.to_string();
                error = true;
            }
            _ => {
                if !error && progress.is_none() && message.starts_with("Starting ") {
                    message = format!("{} complete.", action.label());
                }
            }
        }
        operation.set(Some(game_operation(
            action,
            game.app_id,
            message,
            progress,
            error,
        )));
        active_task.set(None);
        refresh += 1;
    });
    active_task.set(Some(task));
}

#[cfg(feature = "desktop-gui")]
fn request_stop(
    bridge: Signal<Result<CliBridge, String>>,
    mut operation: Signal<Option<OperationView>>,
) {
    let Some(OperationView::Game {
        action,
        app_id,
        progress,
        ..
    }) = operation.read().clone()
    else {
        return;
    };
    let command = if action == GameAction::Play {
        CliCommand::StopGame { app_id }
    } else {
        CliCommand::StopInstall { app_id }
    };
    let selected = app_id;
    let bridge = match bridge.read().clone() {
        Ok(bridge) => bridge,
        Err(error) => {
            operation.set(Some(game_operation(
                action, selected, error, progress, true,
            )));
            return;
        }
    };
    operation.set(Some(game_operation(
        action,
        selected,
        if action == GameAction::Play {
            "Sending the stop request…".into()
        } else {
            "Stopping the download…".into()
        },
        progress.clone(),
        false,
    )));

    spawn(async move {
        let mut message = "Stop request sent.".to_string();
        let mut error = false;
        match bridge.start(command).await {
            Ok(mut process) => {
                while let Some(event) = process.next_event().await {
                    match event {
                        CliEvent::Error { message: detail } => {
                            message = detail;
                            error = true;
                        }
                        CliEvent::Result {
                            message: detail, ..
                        } => message = detail,
                        _ => {}
                    }
                }
                if let Ok(status) = process.wait().await
                    && !status.success()
                {
                    error = true;
                    if message == "Stop request sent." {
                        message = format!("Aurelia CLI exited with {status}.");
                    }
                }
            }
            Err(start_error) => {
                message = start_error.to_string();
                error = true;
            }
        }
        operation.set(Some(game_operation(
            action, selected, message, progress, error,
        )));
    });
}

#[cfg(feature = "desktop-gui")]
fn cancel_qr_login(
    mut operation: Signal<Option<OperationView>>,
    mut active_task: Signal<Option<Task>>,
) {
    if let Some(task) = active_task.write().take() {
        task.cancel();
    }
    operation.set(Some(OperationView::Login {
        message: "Steam sign-in cancelled.".into(),
        qr_svg: None,
        error: false,
    }));
}

#[cfg(feature = "desktop-gui")]
fn game_operation(
    action: GameAction,
    app_id: u32,
    message: String,
    progress: Option<ProgressView>,
    error: bool,
) -> OperationView {
    OperationView::Game {
        action,
        app_id,
        message,
        progress,
        error,
    }
}

#[cfg(feature = "desktop-gui")]
fn make_qr_svg(url: &str) -> Option<String> {
    qrcode::QrCode::new(url.as_bytes()).ok().map(|code| {
        code.render::<qrcode::render::svg::Color>()
            .quiet_zone(true)
            .build()
    })
}

#[cfg(feature = "desktop-gui")]
fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}
