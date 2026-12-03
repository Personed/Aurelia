use super::views::LibraryView;
use dioxus::prelude::*;

#[component]
pub(crate) fn App() -> Element {
    rsx! {
        document::Link {
            rel: "stylesheet",
            href: asset!("/assets/spacetheme/css/root.css"),
        }
        document::Link {
            rel: "stylesheet",
            href: asset!("/assets/spacetheme/css/libraryroot.custom.css"),
        }
        document::Link {
            rel: "stylesheet",
            href: asset!("/assets/aurelia-gui.css"),
        }
        LibraryView {}
    }
}
