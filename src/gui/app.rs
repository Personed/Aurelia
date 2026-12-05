use super::views::LibraryView;
use dioxus::prelude::*;

#[component]
pub(crate) fn App() -> Element {
    #[cfg(windows)]
    super::render_check::use_render_check();

    // Cargo builds do not run the Dioxus bundler. Request the staged assets by
    // URL so WebView2 never sees paths from the machine that built the binary.
    rsx! {
        document::Link {
            rel: "stylesheet",
            href: "/assets/spacetheme/css/root.css",
        }
        document::Link {
            rel: "stylesheet",
            href: "/assets/spacetheme/css/regular.css",
        }
        document::Link {
            rel: "stylesheet",
            href: "/assets/spacetheme/css/startupLogin.custom.css",
        }
        document::Link {
            rel: "stylesheet",
            href: "/assets/spacetheme/css/libraryroot.custom.css",
        }
        document::Link {
            rel: "stylesheet",
            href: "/assets/aurelia-gui.css",
        }
        LibraryView {}
    }
}
