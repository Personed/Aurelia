use super::super::{GameGroup, GameSummary};
use super::{GameAction, OperationView, download_arrow_svg, format_speed, play_triangle_svg};
use dioxus::prelude::*;

/// SpaceTheme Library Home view with Recent/Installed shelf and All Games grid.
#[component]
pub(crate) fn LibraryHomeView(
    games: Vec<GameSummary>,
    busy: bool,
    on_select_game: EventHandler<u32>,
    on_quick_action: EventHandler<(GameSummary, GameAction)>,
) -> Element {
    let installed: Vec<GameSummary> = games
        .iter()
        .filter(|game| game.is_installed)
        .cloned()
        .collect();
    let featured = installed
        .first()
        .cloned()
        .or_else(|| games.first().cloned());
    let shelf_rest: Vec<GameSummary> = if let Some(first) = featured.as_ref() {
        installed
            .iter()
            .filter(|game| game.app_id != first.app_id)
            .take(8)
            .cloned()
            .collect()
    } else {
        Vec::new()
    };

    if games.is_empty() {
        return rsx! {
            section { class: "empty-selection",
                div { class: "empty-icon", "A" }
                h2 { "Your library is empty" }
                p { "No matching games were found in this view." }
            }
        };
    }

    rsx! {
        div { class: "st-main-stack",
            if let Some(lead) = featured {
                section { class: "st-shelf",
                    div { class: "st-shelf-header",
                        span { class: "st-shelf-title",
                            if installed.is_empty() { "Featured Game" } else { "Ready to Play" }
                            span { class: "st-shelf-count", "({installed.len()})" }
                        }
                        div { class: "st-shelf-divider" }
                        span { class: "st-shelf-sort", "SORT BY Alphabetical" }
                    }
                    div { class: "st-featured-row",
                        {
                            let lead_for_click = lead.clone();
                            let lead_for_action = lead.clone();
                            let lead_art = lead.assets.capsule.as_ref().or(lead.assets.header.as_ref());
                            let lead_action = if lead.is_installed {
                                GameAction::Play
                            } else {
                                GameAction::Install
                            };
                            rsx! {
                                div {
                                    class: "st-featured-card",
                                    onclick: move |_| on_select_game.call(lead_for_click.app_id),
                                    if let Some(url) = lead_art {
                                        img { class: "st-featured-art", src: "{url}", alt: "" }
                                    } else {
                                        div { class: "st-featured-art placeholder-art", "{lead.name}" }
                                    }
                                    div { class: "st-featured-body",
                                        div {
                                            h3 { "{lead.name}" }
                                            div { class: "st-featured-meta",
                                                span { "App {lead.app_id}" }
                                                span {
                                                    if lead.is_installed {
                                                        if lead.update_available { "Update available" } else { "Installed" }
                                                    } else {
                                                        "In library"
                                                    }
                                                }
                                            }
                                        }
                                        div { class: "st-featured-actions",
                                            button {
                                                class: if lead_action == GameAction::Play {
                                                    "st-mini-play-btn play"
                                                } else {
                                                    "st-mini-play-btn install"
                                                },
                                                disabled: busy,
                                                title: "{lead_action.label()}",
                                                onclick: move |event| {
                                                    event.stop_propagation();
                                                    on_quick_action.call((lead_for_action.clone(), lead_action));
                                                },
                                                if lead_action == GameAction::Play {
                                                    {play_triangle_svg()}
                                                } else {
                                                    {download_arrow_svg()}
                                                }
                                            }
                                            span { class: "st-shelf-sort",
                                                "{lead.platform.as_deref().unwrap_or(\"Steam\")}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        for game in shelf_rest {
                            {render_cover_card(game, on_select_game)}
                        }
                    }
                }
            }

            section { class: "st-shelf",
                div { class: "st-shelf-header",
                    span { class: "st-shelf-title",
                        "All Games"
                        span { class: "st-shelf-count", "({games.len()})" }
                    }
                    div { class: "st-shelf-divider" }
                    span { class: "st-shelf-sort", "SORT BY Name" }
                }
                div { class: "st-cover-grid",
                    for game in games {
                        {render_cover_card(game, on_select_game)}
                    }
                }
            }
        }
    }
}

fn render_cover_card(game: GameSummary, on_select_game: EventHandler<u32>) -> Element {
    let app_id = game.app_id;
    let art = game
        .assets
        .capsule
        .as_ref()
        .or(game.assets.header.as_ref())
        .or(game.assets.hero.as_ref());
    let class = if game.is_installed {
        "st-game-card installed"
    } else {
        "st-game-card"
    };

    rsx! {
        button {
            key: "{app_id}",
            class: "{class}",
            onclick: move |_| on_select_game.call(app_id),
            if let Some(url) = art {
                img { class: "st-game-card-img", src: "{url}", alt: "{game.name}" }
            } else {
                div { class: "st-game-card-fallback", "{game.name}" }
            }
            if game.update_available {
                span { class: "st-card-status-badge update", title: "Update available",
                    {download_arrow_svg()}
                }
            } else if game.is_installed {
                span { class: "st-card-status-badge", title: "Installed",
                    {play_triangle_svg()}
                }
            }
            div { class: "st-game-card-overlay",
                span { class: "st-game-card-title", "{game.name}" }
            }
        }
    }
}

/// SpaceTheme Collections Grid view.
#[component]
pub(crate) fn CollectionsView(
    collections: Vec<GameGroup>,
    on_select_collection: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "st-main-stack",
            section { class: "st-shelf",
                div { class: "st-shelf-header",
                    span { class: "st-shelf-title",
                        "Collections"
                        span { class: "st-shelf-count", "({collections.len()})" }
                    }
                    div { class: "st-shelf-divider" }
                }
                if collections.is_empty() {
                    div { class: "library-state",
                        strong { "No collections yet" }
                        p { "Installed games and Steam collections will appear here." }
                    }
                } else {
                    div { class: "st-collections-grid",
                        for group in collections {
                            {
                                let name = group.name.clone();
                                let count = group.games.len();
                                let thumbs: Vec<Option<String>> = (0..6)
                                    .map(|idx| {
                                        group.games.get(idx).and_then(|game| {
                                            game.assets
                                                .capsule
                                                .clone()
                                                .or_else(|| game.assets.header.clone())
                                        })
                                    })
                                    .collect();
                                rsx! {
                                    button {
                                        key: "{group.name}",
                                        class: "st-collection-card",
                                        onclick: move |_| on_select_collection.call(name.clone()),
                                        div { class: "st-collection-mosaic",
                                            for (idx, thumb) in thumbs.into_iter().enumerate() {
                                                if let Some(url) = thumb {
                                                    img { key: "{idx}", src: "{url}", alt: "" }
                                                } else {
                                                    div { key: "{idx}", class: "st-collection-mosaic-empty" }
                                                }
                                            }
                                        }
                                        div { class: "st-collection-card-footer",
                                            span { class: "st-collection-card-count", "( {count} )" }
                                            span { class: "st-collection-card-name", "{group.name}" }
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

/// SpaceTheme Downloads view.
#[component]
pub(crate) fn DownloadsView(
    games: Vec<GameSummary>,
    operation: Option<OperationView>,
    busy: bool,
    on_stop: EventHandler<()>,
    on_update_game: EventHandler<GameSummary>,
    on_select_game: EventHandler<u32>,
) -> Element {
    let active_download = match operation {
        Some(OperationView::Game {
            action,
            app_id,
            message,
            progress,
            error,
        }) if matches!(action, GameAction::Install | GameAction::Update) => {
            let game = games.iter().find(|item| item.app_id == app_id).cloned();
            Some((action, app_id, message, progress, error, game))
        }
        _ => None,
    };
    let updates: Vec<GameSummary> = games
        .iter()
        .filter(|game| game.update_available)
        .cloned()
        .collect();

    rsx! {
        div { class: "st-main-stack",
            if let Some((action, app_id, message, progress, error, game)) = active_download {
                {
                    let title = game
                        .as_ref()
                        .map_or_else(|| format!("App {app_id}"), |item| item.name.clone());
                    let banner = game.as_ref().and_then(|item| {
                        item.assets
                            .header
                            .clone()
                            .or_else(|| item.assets.hero.clone())
                    });
                    let percent = progress.as_ref().map_or(0.0, |p| p.percent);
                    let speed = progress
                        .as_ref()
                        .map_or_else(|| "0 B/s".into(), |p| format_speed(p.speed_bps));
                    let detail = progress.as_ref().map_or(message.clone(), |p| p.detail.clone());
                    rsx! {
                        section { class: if error { "st-download-hero error" } else { "st-download-hero" },
                            div { class: "st-download-banner",
                                if let Some(url) = banner {
                                    img { src: "{url}", alt: "" }
                                }
                            }
                            div { class: "st-download-stats",
                                strong { style: "font-size: 16px; color: #ffffff;",
                                    "{title} ({action.label()})"
                                }
                                div { class: "st-download-metrics",
                                    div {
                                        div { class: "st-download-metric-label", "Network" }
                                        div { class: "st-download-metric-val", "{speed}" }
                                    }
                                    div {
                                        div { class: "st-download-metric-label", "Progress" }
                                        div { class: "st-download-metric-val", "{percent:.0}%" }
                                    }
                                    div {
                                        div { class: "st-download-metric-label", "Status" }
                                        div { class: "st-download-metric-val", "{message}" }
                                    }
                                }
                                div { class: "st-progress-track",
                                    div { class: "st-progress-fill", style: "width: {percent}%;" }
                                }
                                span { class: "progress-detail", "{detail}" }
                            }
                            if busy {
                                button {
                                    class: "aurelia-button danger",
                                    onclick: move |_| on_stop.call(()),
                                    "Stop"
                                }
                            }
                        }
                    }
                }
            } else {
                section { class: "st-shelf",
                    div { class: "st-shelf-header",
                        span { class: "st-shelf-title", "Downloads" }
                        div { class: "st-shelf-divider" }
                    }
                    div { class: "st-subcard",
                        span { class: "st-detail-label",
                            "No active download. Install or update a game from your library to track progress here."
                        }
                    }
                }
            }

            section { class: "st-shelf",
                div { class: "st-shelf-header",
                    span { class: "st-shelf-title",
                        "Updates Available"
                        span { class: "st-shelf-count", "({updates.len()})" }
                    }
                    div { class: "st-shelf-divider" }
                }
                if updates.is_empty() {
                    div { class: "st-subcard",
                        span { class: "st-detail-label", "All installed games are up to date." }
                    }
                } else {
                    for game in updates {
                        {
                            let id = game.app_id;
                            let for_update = game.clone();
                            rsx! {
                                div { key: "{id}", class: "st-download-queue-item",
                                    button {
                                        class: "text-button",
                                        onclick: move |_| on_select_game.call(id),
                                        "{game.name}"
                                    }
                                    button {
                                        class: "aurelia-button install",
                                        disabled: busy,
                                        onclick: move |_| on_update_game.call(for_update.clone()),
                                        "Update"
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
