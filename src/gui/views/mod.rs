//! Library and game-detail view models.

mod game_details;
#[cfg(feature = "desktop-gui")]
mod home;
#[cfg(feature = "desktop-gui")]
mod install_modal;
mod library;
#[cfg(feature = "desktop-gui")]
mod store;

pub use game_details::{GameAction, available_game_actions, command_for_action, primary_action};
#[cfg(feature = "desktop-gui")]
pub(crate) use library::LibraryView;

#[cfg(feature = "desktop-gui")]
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ProgressView {
    pub percent: f64,
    pub speed_bps: u64,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MainRoute {
    Store,
    StoreSearch,
    StoreApp(u32),
    Wishlist,
    Home,
    Game(u32),
    Collections,
    Downloads,
}

#[cfg(feature = "desktop-gui")]
pub(super) fn format_speed(speed_bps: u64) -> String {
    if speed_bps == 0 {
        return "0 B/s".into();
    }
    const UNITS: [&str; 4] = ["B/s", "KB/s", "MB/s", "GB/s"];
    let mut value = speed_bps as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// SpaceTheme window controls (Minimize, Maximize, Close) for frameless desktop windows.
#[cfg(feature = "desktop-gui")]
#[dioxus::prelude::component]
pub(super) fn WindowControls() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    let mut is_maximized = use_signal(|| dioxus::desktop::window().is_maximized());

    rsx! {
        div {
            class: "st-window-controls",
            onmousedown: move |event| event.stop_propagation(),
            button {
                class: "st-win-btn",
                title: "Minimize",
                onclick: move |_| dioxus::desktop::window().set_minimized(true),
                svg { width: "10", height: "10", view_box: "0 0 10 10",
                    line { x1: "1", y1: "5", x2: "9", y2: "5", stroke: "currentColor", stroke_width: "1.4" }
                }
            }
            button {
                class: "st-win-btn",
                title: if is_maximized() { "Restore" } else { "Maximize" },
                onclick: move |_| {
                    let window = dioxus::desktop::window();
                    let next = !window.is_maximized();
                    window.set_maximized(next);
                    is_maximized.set(next);
                },
                svg { width: "10", height: "10", view_box: "0 0 10 10", fill: "none",
                    rect { x: "1.5", y: "1.5", width: "7", height: "7", stroke: "currentColor", stroke_width: "1.3" }
                }
            }
            button {
                class: "st-win-btn close",
                title: "Close",
                onclick: move |_| dioxus::desktop::window().close(),
                svg { width: "10", height: "10", view_box: "0 0 10 10",
                    line { x1: "1.5", y1: "1.5", x2: "8.5", y2: "8.5", stroke: "currentColor", stroke_width: "1.4" }
                    line { x1: "8.5", y1: "1.5", x2: "1.5", y2: "8.5", stroke: "currentColor", stroke_width: "1.4" }
                }
            }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn open_path_in_file_manager(path: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

#[cfg(feature = "desktop-gui")]
pub(super) fn open_external_url(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

#[cfg(feature = "desktop-gui")]
pub(super) fn spacetheme_brand_mark() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg {
            class: "st-wordmark-icon",
            view_box: "0 0 24 24",
            fill: "none",
            rect {
                x: "2",
                y: "2",
                width: "20",
                height: "20",
                rx: "6",
                fill: "rgba(102, 108, 255, 0.18)",
                stroke: "rgb(102, 108, 255)",
                stroke_width: "1.6",
            }
            path {
                d: "M12 6.2L16.8 17.2H14.5L13.5 14.8H10.5L9.5 17.2H7.2L12 6.2ZM12 9.4L11.1 12.8H12.9L12 9.4Z",
                fill: "rgb(135, 140, 255)",
            }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn play_triangle_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg {
            width: "15",
            height: "15",
            view_box: "0 0 16 16",
            fill: "currentColor",
            path { d: "M4 2.8v10.4L13 8 4 2.8z" }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn download_arrow_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg {
            width: "15",
            height: "15",
            view_box: "0 0 16 16",
            fill: "currentColor",
            path { d: "M8.75 2.5v6.94l2.22-2.22 1.06 1.06L8 12.31 3.97 8.28l1.06-1.06 2.22 2.22V2.5h1.5zM3 13.5h10V15H3v-1.5z" }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn search_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg { width: "14", height: "14", view_box: "0 0 16 16", fill: "none",
            circle { cx: "7", cy: "7", r: "4.5", stroke: "currentColor", stroke_width: "1.5" }
            path { d: "M10.5 10.5L14 14", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round" }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn home_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg { width: "14", height: "14", view_box: "0 0 16 16", fill: "currentColor",
            path { d: "M8 2L2 7v7h4v-4h4v4h4V7L8 2z" }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn refresh_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg { width: "14", height: "14", view_box: "0 0 16 16", fill: "none",
            path {
                d: "M13.5 8a5.5 5.5 0 1 1-1.4-3.67M13.5 2.5v2.75h-2.75",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn switch_user_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg { width: "14", height: "14", view_box: "0 0 16 16", fill: "none",
            circle { cx: "6.5", cy: "5", r: "2.5", stroke: "currentColor", stroke_width: "1.4" }
            path { d: "M2 13.5c0-2.2 2-3.5 4.5-3.5s4.5 1.3 4.5 3.5", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
            path { d: "M11.5 6.5h3m-1.2-1.2L14.5 6.5l-1.2 1.2", stroke: "currentColor", stroke_width: "1.3", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn folder_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg { width: "15", height: "15", view_box: "0 0 16 16", fill: "currentColor",
            path { d: "M2 3.5A1.5 1.5 0 0 1 3.5 2h2.7l1.3 1.5h5A1.5 1.5 0 0 1 14 5v7.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12.5v-9z" }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn store_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg { width: "15", height: "15", view_box: "0 0 16 16", fill: "none",
            path {
                d: "M6.5 3.5H3.5A1.5 1.5 0 0 0 2 5v7.5A1.5 1.5 0 0 0 3.5 14H11a1.5 1.5 0 0 0 1.5-1.5v-3M9.5 2H14v4.5M14 2L7.5 8.5",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn bookmark_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg { width: "14", height: "14", view_box: "0 0 16 16", fill: "currentColor",
            path { d: "M4 2.5A1.5 1.5 0 0 1 5.5 1h5A1.5 1.5 0 0 1 12 2.5V14l-4-2.5L4 14V2.5z" }
        }
    }
}

#[cfg(feature = "desktop-gui")]
pub(super) fn drive_svg() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {
        svg { width: "16", height: "16", view_box: "0 0 16 16", fill: "none",
            rect { x: "2", y: "4", width: "12", height: "8", rx: "2", stroke: "currentColor", stroke_width: "1.4" }
            path { d: "M4.5 9.5h3M11 9.5h.5", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round" }
        }
    }
}
