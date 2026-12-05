//! Main library screen and Aurelia CLI task coordination.

#[cfg(feature = "desktop-gui")]
use super::game_details::{GameDetailsView, LoginView};
#[cfg(feature = "desktop-gui")]
use super::home::{CollectionsView, DownloadsView, LibraryHomeView};
#[cfg(feature = "desktop-gui")]
use super::install_modal::{InstallModal, InstallSelection};
#[cfg(feature = "desktop-gui")]
use super::store::{StoreAppView, StoreHomeView, StoreSearchView, WishlistView};
#[cfg(feature = "desktop-gui")]
use super::{
    GameAction, MainRoute, OperationView, ProgressView, WindowControls, command_for_action,
    download_arrow_svg, home_svg, play_triangle_svg, refresh_svg, search_svg,
    spacetheme_brand_mark, switch_user_svg,
};
#[cfg(feature = "desktop-gui")]
use crate::gui::cli::{CliBridge, CliCommand, CliEvent, SessionInfo};
#[cfg(feature = "desktop-gui")]
use crate::gui::{
    GameSummary, collect_collections, filter_games_with_scope, group_games_for_sidebar,
};
#[cfg(feature = "desktop-gui")]
use dioxus::core::Task;
#[cfg(feature = "desktop-gui")]
use dioxus::prelude::*;
#[cfg(feature = "desktop-gui")]
use std::collections::HashSet;

#[cfg(feature = "desktop-gui")]
#[component]
pub(crate) fn LibraryView() -> Element {
    let bridge = use_signal(|| CliBridge::discover().map_err(|error| error.to_string()));
    let mut session = use_signal(SessionInfo::default);
    let mut games = use_signal(Vec::<GameSummary>::new);
    let mut loading = use_signal(|| true);
    let mut load_error = use_signal(|| None::<String>);
    let mut library_ready = use_signal(|| false);
    let mut search = use_signal(String::new);
    let mut store_search = use_signal(String::new);
    let mut installed_only = use_signal(|| false);
    let mut updates_only = use_signal(|| false);
    let mut active_collection = use_signal(|| None::<String>);
    let mut collapsed_groups = use_signal(HashSet::<String>::new);
    let history = use_signal(|| vec![MainRoute::Store]);
    let mut history_pos = use_signal(|| 0_usize);
    let mut refresh = use_signal(|| 0_u64);
    let operation = use_signal(|| None::<OperationView>);
    let active_task = use_signal(|| None::<Task>);
    let mut pending_install = use_signal(|| None::<GameSummary>);

    use_effect(move || {
        let _refresh_generation = refresh();
        loading.set(true);
        load_error.set(None);
        match bridge.read().clone() {
            Ok(bridge) => {
                spawn(async move {
                    match bridge.session_status().await {
                        Ok(info) if info.logged_in => {
                            session.set(info);
                            library_ready.set(true);
                            match bridge.list_games().await {
                                Ok(result) => {
                                    games.set(result);
                                }
                                Err(error) => load_error.set(Some(error.to_string())),
                            }
                        }
                        Ok(info) => {
                            session.set(info);
                            library_ready.set(false);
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
    let selected_collection = active_collection.read().clone();
    let filtered_games = filter_games_with_scope(
        &game_list,
        &search_text,
        installed_only(),
        updates_only(),
        selected_collection.as_deref(),
    );
    let sidebar_groups = group_games_for_sidebar(&filtered_games);
    let collections = collect_collections(&game_list);

    let current_route = history
        .read()
        .get(history_pos())
        .copied()
        .unwrap_or(MainRoute::Home);
    let can_go_back = history_pos() > 0;
    let can_go_forward = history_pos() + 1 < history.read().len();

    let selected_id = match current_route {
        MainRoute::Game(app_id) => Some(app_id),
        _ => None,
    };
    let selected_game = selected_id.and_then(|id| {
        game_list
            .iter()
            .find(|game| game.app_id == id)
            .cloned()
            .or_else(|| filtered_games.first().cloned())
    });

    let busy = active_task.read().is_some();
    let operation_view = operation.read().clone();
    let current_error = load_error.read().clone();
    let total_count = game_list.len();
    let updates_count = game_list.iter().filter(|g| g.update_available).count();
    let session_info = session.read().clone();
    let account_name = session_info
        .account
        .clone()
        .unwrap_or_else(|| "Steam Account".into());
    let avatar_letter = account_name
        .chars()
        .next()
        .map_or('A', |ch| ch.to_ascii_uppercase());
    let version = env!("CARGO_PKG_VERSION");

    if !library_ready() {
        return rsx! {
            LoginView {
                loading: loading(),
                bridge_error: current_error,
                operation: operation_view,
                busy,
                on_login: move |_| {
                    start_qr_login(bridge, operation, active_task, refresh, library_ready);
                },
                on_cancel_login: move |_| cancel_qr_login(operation, active_task),
            }
        };
    }

    let active_download = match operation_view.as_ref() {
        Some(OperationView::Game {
            action,
            app_id,
            message,
            progress,
            ..
        }) if busy && matches!(action, GameAction::Install | GameAction::Update) => {
            let name = game_list
                .iter()
                .find(|g| g.app_id == *app_id)
                .map_or_else(|| format!("App {app_id}"), |g| g.name.clone());
            let percent = progress.as_ref().map_or(0.0, |p| p.percent);
            Some((name, percent, message.clone()))
        }
        _ => None,
    };

    let all_groups_collapsed = !sidebar_groups.is_empty()
        && sidebar_groups
            .iter()
            .all(|group| collapsed_groups.read().contains(&group.name));

    let collection_names: Vec<String> =
        collections.iter().map(|group| group.name.clone()).collect();
    let runner = CliRunner {
        bridge,
        operation,
        active_task,
        refresh,
    };

    rsx! {
        main { class: "aurelia-library",
            header {
                class: "st-titlebar",
                onmousedown: move |_| dioxus::desktop::window().drag(),
                ondoubleclick: move |_| {
                    let window = dioxus::desktop::window();
                    window.set_maximized(!window.is_maximized());
                },
                div { class: "st-titlebar-left",
                    div { class: "st-wordmark",
                        {spacetheme_brand_mark()}
                        span { class: "st-wordmark-text",
                            span { class: "st-wordmark-light", "Aurelia" }
                            span { class: "st-wordmark-bold", "Space" }
                        }
                    }
                }
                nav {
                    class: "st-titlebar-center",
                    onmousedown: move |event| event.stop_propagation(),
                    div { class: "st-nav-arrows",
                        button {
                            class: "st-nav-arrow",
                            title: "Back",
                            disabled: !can_go_back,
                            onclick: move |_| {
                                let pos = history_pos();
                                if pos > 0 {
                                    history_pos.set(pos - 1);
                                }
                            },
                            "‹"
                        }
                        button {
                            class: "st-nav-arrow",
                            title: "Forward",
                            disabled: !can_go_forward,
                            onclick: move |_| {
                                let pos = history_pos();
                                if pos + 1 < history.read().len() {
                                    history_pos.set(pos + 1);
                                }
                            },
                            "›"
                        }
                    }
                    div { class: "st-nav-tabs",
                        button {
                            class: if matches!(
                                current_route,
                                MainRoute::Store
                                    | MainRoute::StoreSearch
                                    | MainRoute::StoreApp(_)
                                    | MainRoute::Wishlist
                            ) {
                                "st-nav-tab active"
                            } else {
                                "st-nav-tab"
                            },
                            onclick: move |_| navigate_to(history, history_pos, MainRoute::Store),
                            "STORE"
                        }
                        button {
                            class: if matches!(current_route, MainRoute::Home | MainRoute::Game(_)) {
                                "st-nav-tab active"
                            } else {
                                "st-nav-tab"
                            },
                            onclick: move |_| navigate_to(history, history_pos, MainRoute::Home),
                            "LIBRARY"
                        }
                        button {
                            class: if current_route == MainRoute::Collections {
                                "st-nav-tab active"
                            } else {
                                "st-nav-tab"
                            },
                            onclick: move |_| navigate_to(history, history_pos, MainRoute::Collections),
                            "COLLECTIONS"
                        }
                        button {
                            class: if current_route == MainRoute::Downloads {
                                "st-nav-tab active"
                            } else {
                                "st-nav-tab"
                            },
                            onclick: move |_| navigate_to(history, history_pos, MainRoute::Downloads),
                            "DOWNLOADS"
                            if updates_count > 0 || active_download.is_some() {
                                span { class: "st-tab-badge",
                                    if active_download.is_some() { "1" } else { "{updates_count}" }
                                }
                            }
                        }
                    }
                }
                div { class: "st-titlebar-right",
                    WindowControls {}
                }
            }

            div { class: "library-layout",
                aside { class: "library-sidebar",
                    div { class: "st-home-bar",
                        button {
                            class: if current_route == MainRoute::Home {
                                "st-home-btn active"
                            } else {
                                "st-home-btn"
                            },
                            onclick: move |_| {
                                active_collection.set(None);
                                navigate_to(history, history_pos, MainRoute::Home);
                            },
                            span { "HOME" }
                            span { class: "st-home-watermark" }
                        }
                        button {
                            class: if current_route == MainRoute::Collections {
                                "st-collections-btn active"
                            } else {
                                "st-collections-btn"
                            },
                            title: "Collections",
                            onclick: move |_| navigate_to(history, history_pos, MainRoute::Collections),
                            div { class: "st-collections-grid-icon",
                                span {}
                                span {}
                                span {}
                                span {}
                            }
                        }
                    }

                    div { class: "st-sidebar-list-card",
                        div { class: "st-sidebar-filters",
                            div { class: "st-filter-row",
                                select {
                                    class: "st-filter-select",
                                    value: "{selected_collection.clone().unwrap_or_default()}",
                                    onchange: move |event| {
                                        let val = event.value();
                                        active_collection.set((!val.is_empty()).then_some(val));
                                    },
                                    option { value: "", "Games ({total_count})" }
                                    for name in collection_names.iter() {
                                        option { key: "{name}", value: "{name}", "{name}" }
                                    }
                                }
                                button {
                                    class: "st-filter-icon-btn",
                                    title: if all_groups_collapsed {
                                        "Expand all groups"
                                    } else {
                                        "Collapse all groups"
                                    },
                                    onclick: move |_| {
                                        let mut collapsed = collapsed_groups.write();
                                        if all_groups_collapsed {
                                            collapsed.clear();
                                        } else {
                                            for group in &sidebar_groups {
                                                collapsed.insert(group.name.clone());
                                            }
                                        }
                                    },
                                    if all_groups_collapsed { "▾" } else { "▴" }
                                }
                            }
                            div { class: "st-quick-toggles",
                                button {
                                    class: if !installed_only() && !updates_only() {
                                        "st-quick-btn active"
                                    } else {
                                        "st-quick-btn"
                                    },
                                    onclick: move |_| {
                                        installed_only.set(false);
                                        updates_only.set(false);
                                    },
                                    "All"
                                }
                                button {
                                    class: if installed_only() {
                                        "st-quick-btn active"
                                    } else {
                                        "st-quick-btn"
                                    },
                                    title: "Show installed games only",
                                    onclick: move |_| {
                                        installed_only.toggle();
                                        if installed_only() {
                                            updates_only.set(false);
                                        }
                                    },
                                    "Ready"
                                }
                                button {
                                    class: if updates_only() {
                                        "st-quick-btn active"
                                    } else {
                                        "st-quick-btn"
                                    },
                                    title: "Show games with updates",
                                    onclick: move |_| {
                                        updates_only.toggle();
                                        if updates_only() {
                                            installed_only.set(false);
                                        }
                                    },
                                    "Updates"
                                }
                            }
                            div { class: "st-search-wrap",
                                label { class: "search-field",
                                    {search_svg()}
                                    input {
                                        r#type: "search",
                                        placeholder: "Search by name",
                                        value: "{search_text}",
                                        oninput: move |event| search.set(event.value()),
                                    }
                                }
                                div { class: "st-search-divider" }
                            }
                        }

                        div { class: "game-list",
                            if loading() && game_list.is_empty() {
                                div { class: "library-state",
                                    div { class: "st-radial-loader" }
                                    span { "Loading your library…" }
                                }
                            } else if let Some(error) = current_error.as_deref() {
                                div { class: "library-state",
                                    strong { "Couldn't load the library" }
                                    p { "{error}" }
                                    button {
                                        class: "aurelia-button primary",
                                        onclick: move |_| refresh += 1,
                                        "Try again"
                                    }
                                }
                            } else if sidebar_groups.is_empty() {
                                div { class: "library-state",
                                    strong {
                                        if search_text.is_empty() { "No games yet" } else { "No matches" }
                                    }
                                    p {
                                        if search_text.is_empty() {
                                            "This Steam account has no games in its library yet."
                                        } else {
                                            "Try another search or clear filters."
                                        }
                                    }
                                }
                            } else {
                                for group in sidebar_groups.iter() {
                                    {
                                        let group_name = group.name.clone();
                                        let is_collapsed = collapsed_groups.read().contains(&group_name);
                                        let count = group.games.len();
                                        rsx! {
                                            div { key: "{group_name}", class: "st-collection",
                                                button {
                                                    class: "st-collection-header",
                                                    onclick: move |_| {
                                                        let mut set = collapsed_groups.write();
                                                        if !set.remove(&group_name) {
                                                            set.insert(group_name.clone());
                                                        }
                                                    },
                                                    span { class: "st-collection-chevron",
                                                        if is_collapsed { "▸" } else { "▾" }
                                                    }
                                                    span { class: "st-collection-title", "{group.name}" }
                                                    span { class: "st-collection-count", "{count}" }
                                                }
                                                if !is_collapsed {
                                                    div { class: "st-collection-items",
                                                        for game in group.games.iter() {
                                                            {
                                                                let app_id = game.app_id;
                                                                let is_selected = selected_id == Some(app_id);
                                                                let item_class = match (is_selected, game.is_installed) {
                                                                    (true, true) => "game-list-item selected installed",
                                                                    (true, false) => "game-list-item selected",
                                                                    (false, true) => "game-list-item installed",
                                                                    (false, false) => "game-list-item",
                                                                };
                                                                let artwork = game
                                                                    .assets
                                                                    .capsule
                                                                    .as_ref()
                                                                    .or(game.assets.header.as_ref());
                                                                let initial = game
                                                                    .name
                                                                    .chars()
                                                                    .next()
                                                                    .unwrap_or('A');
                                                                rsx! {
                                                                    button {
                                                                        key: "{app_id}",
                                                                        class: "{item_class}",
                                                                        onclick: move |_| navigate_to(history, history_pos, MainRoute::Game(app_id)),
                                                                        if let Some(url) = artwork {
                                                                            img { class: "game-list-art", src: "{url}", alt: "" }
                                                                        } else {
                                                                            div { class: "game-list-art placeholder-art", "{initial}" }
                                                                        }
                                                                        span { class: "game-list-name", "{game.name}" }
                                                                        if game.update_available {
                                                                            span {
                                                                                class: "game-list-badge update",
                                                                                title: "Update available",
                                                                                {download_arrow_svg()}
                                                                            }
                                                                        } else if game.is_installed {
                                                                            span {
                                                                                class: "game-list-badge installed",
                                                                                title: "Installed",
                                                                                {play_triangle_svg()}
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
                                    }
                                }
                            }
                        }
                    }

                    if let Some((dl_name, dl_pct, _dl_msg)) = active_download {
                        button {
                            class: "st-download-bar",
                            onclick: move |_| navigate_to(history, history_pos, MainRoute::Downloads),
                            div { class: "st-download-bar-row",
                                span { class: "game-list-name", "Downloading {dl_name}" }
                                span { class: "st-download-bar-pct", "{dl_pct:.0}%" }
                            }
                            div { class: "st-progress-track",
                                div { class: "st-progress-fill", style: "width: {dl_pct}%;" }
                            }
                        }
                    }

                    footer { class: "st-userpanel",
                        button {
                            class: "st-userpanel-profile",
                            disabled: busy,
                            title: "Switch Steam account",
                            onclick: move |_| {
                                start_qr_login(bridge, operation, active_task, refresh, library_ready);
                            },
                            div { class: "st-user-avatar", "{avatar_letter}" }
                            div { class: "st-user-meta",
                                span { class: "st-user-name", "{account_name}" }
                                span { class: "st-user-status", "Online · v{version}" }
                            }
                        }
                        div { class: "st-userpanel-buttons",
                            button {
                                class: "st-userpanel-btn",
                                title: "Library Home",
                                onclick: move |_| navigate_to(history, history_pos, MainRoute::Home),
                                {home_svg()}
                            }
                            button {
                                class: "st-userpanel-btn",
                                title: "Downloads",
                                onclick: move |_| navigate_to(history, history_pos, MainRoute::Downloads),
                                {download_arrow_svg()}
                            }
                            button {
                                class: "st-userpanel-btn",
                                title: "Switch Steam account",
                                disabled: busy,
                                onclick: move |_| {
                                    start_qr_login(bridge, operation, active_task, refresh, library_ready);
                                },
                                {switch_user_svg()}
                            }
                            button {
                                class: "st-userpanel-btn",
                                title: "Refresh library",
                                disabled: busy,
                                onclick: move |_| refresh += 1,
                                {refresh_svg()}
                            }
                        }
                    }
                }

                section { class: "library-main",
                    match current_route {
                        MainRoute::Store => rsx! {
                            StoreHomeView {
                                bridge: bridge.read().clone(),
                                search_query: store_search,
                                on_open_app: move |id| navigate_to(history, history_pos, MainRoute::StoreApp(id)),
                                on_submit_search: move |term| {
                                    store_search.set(term);
                                    navigate_to(history, history_pos, MainRoute::StoreSearch);
                                },
                                on_open_wishlist: move |_| navigate_to(history, history_pos, MainRoute::Wishlist),
                            }
                        },
                        MainRoute::StoreSearch => rsx! {
                            StoreSearchView {
                                bridge: bridge.read().clone(),
                                term: store_search.read().clone(),
                                on_open_app: move |id| navigate_to(history, history_pos, MainRoute::StoreApp(id)),
                                on_search: move |term| store_search.set(term),
                                on_back_store: move |_| navigate_to(history, history_pos, MainRoute::Store),
                            }
                        },
                        MainRoute::StoreApp(app_id) => {
                            let owned = game_list.iter().find(|g| g.app_id == app_id).cloned();
                            rsx! {
                                StoreAppView {
                                    app_id,
                                    bridge: bridge.read().clone(),
                                    owned_game: owned,
                                    on_back_store: move |_| navigate_to(history, history_pos, MainRoute::Store),
                                    on_open_in_library: move |id| navigate_to(history, history_pos, MainRoute::Game(id)),
                                    on_install_game: move |game: GameSummary| {
                                        pending_install.set(Some(game));
                                    },
                                }
                            }
                        }
                        MainRoute::Wishlist => rsx! {
                            WishlistView {
                                bridge: bridge.read().clone(),
                                on_open_app: move |id| navigate_to(history, history_pos, MainRoute::StoreApp(id)),
                                on_back_store: move |_| navigate_to(history, history_pos, MainRoute::Store),
                            }
                        },
                        MainRoute::Home => rsx! {
                            LibraryHomeView {
                                games: filtered_games,
                                busy,
                                on_select_game: move |id| navigate_to(history, history_pos, MainRoute::Game(id)),
                                on_quick_action: move |(game, action): (GameSummary, GameAction)| {
                                    navigate_to(history, history_pos, MainRoute::Game(game.app_id));
                                    if action == GameAction::Install {
                                        pending_install.set(Some(game));
                                    } else {
                                        start_game_action(runner, action, game);
                                    }
                                },
                            }
                        },
                        MainRoute::Collections => rsx! {
                            CollectionsView {
                                collections,
                                on_select_collection: move |col| {
                                    active_collection.set(Some(col));
                                    navigate_to(history, history_pos, MainRoute::Home);
                                },
                            }
                        },
                        MainRoute::Downloads => rsx! {
                            DownloadsView {
                                games: game_list,
                                operation: operation_view,
                                busy,
                                on_stop: move |_| request_stop(bridge, operation),
                                on_update_game: move |game: GameSummary| {
                                    start_game_action(runner, GameAction::Update, game);
                                },
                                on_select_game: move |id| navigate_to(history, history_pos, MainRoute::Game(id)),
                            }
                        },
                        MainRoute::Game(_) => rsx! {
                            GameDetailsView {
                                game: selected_game.clone(),
                                operation: operation_view,
                                busy,
                                on_action: move |action| {
                                    if let Some(game) = selected_game.clone() {
                                        if action == GameAction::Install {
                                            pending_install.set(Some(game));
                                        } else {
                                            start_game_action(runner, action, game);
                                        }
                                    }
                                },
                                on_stop: move |_| request_stop(bridge, operation),
                                on_refresh: move |_| refresh += 1,
                                on_go_home: move |_| navigate_to(history, history_pos, MainRoute::Home),
                            }
                        },
                    }
                }
            }

            if let Some(install_game) = pending_install() {
                InstallModal {
                    game: install_game,
                    bridge: bridge.read().clone(),
                    on_cancel: move |_| pending_install.set(None),
                    on_confirm: move |selection: InstallSelection| {
                        pending_install.set(None);
                        start_install_with_options(runner, selection);
                    },
                }
            }
        }
    }
}

#[cfg(feature = "desktop-gui")]
#[derive(Clone, Copy)]
struct CliRunner {
    bridge: Signal<Result<CliBridge, String>>,
    operation: Signal<Option<OperationView>>,
    active_task: Signal<Option<Task>>,
    refresh: Signal<u64>,
}

#[cfg(feature = "desktop-gui")]
fn navigate_to(
    mut history: Signal<Vec<MainRoute>>,
    mut history_pos: Signal<usize>,
    target: MainRoute,
) {
    let mut stack = history.write();
    let current = stack.get(history_pos()).copied();
    if current == Some(target) {
        return;
    }
    let next_pos = history_pos() + 1;
    stack.truncate(next_pos);
    stack.push(target);
    history_pos.set(next_pos);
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
fn start_game_action(runner: CliRunner, action: GameAction, game: GameSummary) {
    let command = command_for_action(action, game.app_id);
    run_cli_game_command(runner, action, game.app_id, command);
}

#[cfg(feature = "desktop-gui")]
fn start_install_with_options(runner: CliRunner, selection: InstallSelection) {
    let app_id = selection.app_id;
    let command = CliCommand::InstallTo {
        app_id,
        library: selection.library,
        language: selection.language,
    };
    run_cli_game_command(runner, GameAction::Install, app_id, command);
}

#[cfg(feature = "desktop-gui")]
fn run_cli_game_command(
    mut runner: CliRunner,
    action: GameAction,
    app_id: u32,
    command: CliCommand,
) {
    let bridge = match runner.bridge.read().clone() {
        Ok(bridge) => bridge,
        Err(error) => {
            runner
                .operation
                .set(Some(game_operation(action, app_id, error, None, true)));
            return;
        }
    };
    runner.operation.set(Some(game_operation(
        action,
        app_id,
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
                runner.operation.set(Some(game_operation(
                    action,
                    app_id,
                    start_error.to_string(),
                    None,
                    true,
                )));
                runner.active_task.set(None);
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
                    speed_bps,
                    file,
                } => {
                    message = match state.as_str() {
                        "queued" => "Waiting for the install queue…".into(),
                        "verifying" => "Verifying game files…".into(),
                        "moving" => "Finishing installation…".into(),
                        _ => "Downloading game files…".into(),
                    };
                    let detail = file.unwrap_or_else(|| {
                        format!(
                            "{} / {}",
                            format_bytes(bytes_done),
                            format_bytes(total_bytes)
                        )
                    });
                    progress = Some(ProgressView {
                        percent,
                        speed_bps,
                        detail,
                    });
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
            runner.operation.set(Some(game_operation(
                action,
                app_id,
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
        runner.operation.set(Some(game_operation(
            action, app_id, message, progress, error,
        )));
        runner.active_task.set(None);
        runner.refresh += 1;
    });
    runner.active_task.set(Some(task));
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
