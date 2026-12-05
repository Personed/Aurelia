use super::{bookmark_svg, open_external_url, search_svg, store_svg};
use crate::gui::cli::CliBridge;
use crate::gui::{GameSummary, StoreAppDetail, StoreAppRow, StoreEventItem, WishlistData};
use dioxus::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StoreTab {
    Featured,
    TopSellers,
    Specials,
}

/// SpaceTheme Store Home view (matches `storeHome.webp`).
#[component]
pub(crate) fn StoreHomeView(
    bridge: Result<CliBridge, String>,
    search_query: Signal<String>,
    on_open_app: EventHandler<u32>,
    on_submit_search: EventHandler<String>,
    on_open_wishlist: EventHandler<()>,
) -> Element {
    let tab = use_signal(|| StoreTab::Featured);
    let mut featured_index = use_signal(|| 0_usize);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut top_sellers = use_signal(Vec::<StoreAppRow>::new);
    let mut specials = use_signal(Vec::<StoreAppRow>::new);
    let mut events = use_signal(Vec::<StoreEventItem>::new);
    let mut wishlist_count = use_signal(|| 0_usize);
    let mut reload = use_signal(|| 0_u64);

    use_effect(move || {
        let _gen = reload();
        loading.set(true);
        error.set(None);
        match bridge.clone() {
            Ok(cli) => {
                spawn(async move {
                    let (top_res, spec_res, ev_res, wish_res) = tokio::join!(
                        cli.fetch_store_deals("top-sellers", 12),
                        cli.fetch_store_deals("specials", 12),
                        cli.fetch_store_events(),
                        cli.fetch_wishlist(),
                    );
                    match top_res {
                        Ok(rows) => top_sellers.set(rows),
                        Err(err) => error.set(Some(err.to_string())),
                    }
                    if let Ok(rows) = spec_res {
                        specials.set(rows);
                    }
                    if let Ok(list) = ev_res {
                        events.set(list);
                    }
                    if let Ok(wish) = wish_res {
                        wishlist_count.set(wish.total);
                    }
                    loading.set(false);
                });
            }
            Err(err) => {
                error.set(Some(err));
                loading.set(false);
            }
        }
    });

    let top_list = top_sellers.read().clone();
    let specials_list = specials.read().clone();
    let event_list = events.read().clone();
    let carousel_items: Vec<StoreAppRow> = top_list.iter().take(6).cloned().collect();
    let carousel_len = carousel_items.len().max(1);
    let active_idx = if carousel_items.is_empty() {
        0
    } else {
        featured_index() % carousel_items.len()
    };
    let active_featured = carousel_items.get(active_idx).cloned();
    let query_text = search_query.read().clone();

    rsx! {
        div { class: "st-main-stack",
            {render_store_subbar(
                tab(),
                &query_text,
                wishlist_count(),
                tab,
                search_query,
                on_submit_search,
                on_open_wishlist,
            )}

            if loading() && top_list.is_empty() && specials_list.is_empty() {
                div { class: "library-state",
                    div { class: "st-radial-loader" }
                    span { "Loading Steam Store…" }
                }
            } else if let Some(err) = error.read().as_deref() {
                if top_list.is_empty() && specials_list.is_empty() {
                    div { class: "library-state",
                        strong { "Couldn't load the Steam Store" }
                        p { "{err}" }
                        button {
                            class: "aurelia-button primary",
                            onclick: move |_| reload += 1,
                            "Try again"
                        }
                    }
                }
            }

            if tab() == StoreTab::Featured {
                if let Some(featured) = active_featured {
                    section { class: "st-shelf",
                        div { class: "st-shelf-header",
                            span { class: "st-shelf-title", "Featured & Recommended" }
                            div { class: "st-shelf-divider" }
                        }
                        div { class: "st-store-carousel",
                            button {
                                class: "st-carousel-arrow",
                                title: "Previous",
                                onclick: move |_| {
                                    featured_index.set((active_idx + carousel_len - 1) % carousel_len);
                                },
                                "‹"
                            }
                            div {
                                class: "st-carousel-card",
                                onclick: move |_| on_open_app.call(featured.app_id),
                                img {
                                    class: "st-carousel-img",
                                    src: "{featured.header_url()}",
                                    alt: "{featured.display_name()}",
                                }
                                div { class: "st-carousel-info",
                                    div {
                                        h2 { "{featured.display_name()}" }
                                        if let Some(rev) = featured.reviews.as_deref() {
                                            span { class: "st-review-text", "{rev}" }
                                        }
                                    }
                                    div { class: "st-carousel-meta",
                                        if let Some(date) = featured.release_date.as_deref() {
                                            span { class: "st-detail-label", "Released {date}" }
                                        }
                                        if !featured.platforms.is_empty() {
                                            span { class: "st-detail-label", "{featured.platforms.join(\" · \")}" }
                                        }
                                    }
                                    div { class: "st-carousel-footer",
                                        span { class: "st-tag-chip", "Top Seller" }
                                        {render_price_pill(&featured)}
                                    }
                                }
                            }
                            button {
                                class: "st-carousel-arrow",
                                title: "Next",
                                onclick: move |_| {
                                    featured_index.set((active_idx + 1) % carousel_len);
                                },
                                "›"
                            }
                        }
                        div { class: "st-carousel-dots",
                            for idx in 0..carousel_items.len() {
                                button {
                                    key: "{idx}",
                                    class: if idx == active_idx { "st-carousel-dot active" } else { "st-carousel-dot" },
                                    onclick: move |_| featured_index.set(idx),
                                }
                            }
                        }
                    }
                }

                if !event_list.is_empty() {
                    section { class: "st-shelf",
                        div { class: "st-shelf-header",
                            span { class: "st-shelf-title", "Discounts & Events" }
                            div { class: "st-shelf-divider" }
                        }
                        div { class: "st-events-row",
                            for ev in event_list.iter().take(4) {
                                {
                                    let assoc_id = ev.associated_id;
                                    rsx! {
                                        button {
                                            key: "{ev.gid}",
                                            class: "st-event-card",
                                            disabled: assoc_id == 0,
                                            onclick: move |_| {
                                                if assoc_id > 0 {
                                                    on_open_app.call(assoc_id);
                                                }
                                            },
                                            span { class: "st-event-kind", "{ev.kind}" }
                                            strong { "{ev.title}" }
                                            if !ev.associated_name.is_empty() {
                                                span { class: "st-detail-label", "{ev.associated_name}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if matches!(tab(), StoreTab::Featured | StoreTab::Specials) && !specials_list.is_empty() {
                section { class: "st-shelf",
                    div { class: "st-shelf-header",
                        span { class: "st-shelf-title",
                            "Specials"
                            span { class: "st-shelf-count", "({specials_list.len()})" }
                        }
                        div { class: "st-shelf-divider" }
                    }
                    div { class: "st-store-grid",
                        for item in specials_list {
                            {render_store_card(item, on_open_app)}
                        }
                    }
                }
            }

            if matches!(tab(), StoreTab::Featured | StoreTab::TopSellers) && !top_list.is_empty() {
                section { class: "st-shelf",
                    div { class: "st-shelf-header",
                        span { class: "st-shelf-title",
                            "Top Sellers"
                            span { class: "st-shelf-count", "({top_list.len()})" }
                        }
                        div { class: "st-shelf-divider" }
                    }
                    div { class: "st-store-grid",
                        for item in top_list {
                            {render_store_card(item, on_open_app)}
                        }
                    }
                }
            }
        }
    }
}

/// SpaceTheme Store Search Results view (matches `storeSearchPage.webp`).
#[component]
pub(crate) fn StoreSearchView(
    bridge: Result<CliBridge, String>,
    term: String,
    on_open_app: EventHandler<u32>,
    on_search: EventHandler<String>,
    on_back_store: EventHandler<()>,
) -> Element {
    let mut input = use_signal(|| term.clone());
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut results = use_signal(Vec::<StoreAppRow>::new);

    let term_key = term.clone();
    use_effect(use_reactive!(|term_key| {
        input.set(term_key.clone());
        loading.set(true);
        error.set(None);
        match bridge.clone() {
            Ok(cli) => {
                spawn(async move {
                    match cli.search_store(&term_key, 24).await {
                        Ok(rows) => results.set(rows),
                        Err(err) => error.set(Some(err.to_string())),
                    }
                    loading.set(false);
                });
            }
            Err(err) => {
                error.set(Some(err));
                loading.set(false);
            }
        }
    }));

    let rows = results.read().clone();
    let input_val = input.read().clone();

    rsx! {
        div { class: "st-main-stack",
            div { class: "st-store-subbar",
                button {
                    class: "st-store-pill",
                    onclick: move |_| on_back_store.call(()),
                    "‹ Store Home"
                }
                form {
                    class: "st-store-search-form",
                    onsubmit: move |event| {
                        event.prevent_default();
                        let q = input.read().trim().to_string();
                        if !q.is_empty() {
                            on_search.call(q);
                        }
                    },
                    label { class: "st-store-search",
                        input {
                            r#type: "search",
                            placeholder: "Search the store",
                            value: "{input_val}",
                            oninput: move |event| input.set(event.value()),
                        }
                        button {
                            r#type: "submit",
                            class: "st-store-search-btn",
                            title: "Search",
                            {search_svg()}
                        }
                    }
                }
            }

            section { class: "st-shelf",
                div { class: "st-shelf-header",
                    span { class: "st-shelf-title",
                        "Search: \"{term}\""
                        span { class: "st-shelf-count", "({rows.len()})" }
                    }
                    div { class: "st-shelf-divider" }
                }
                if loading() {
                    div { class: "library-state",
                        div { class: "st-radial-loader" }
                        span { "Searching Steam Store…" }
                    }
                } else if let Some(err) = error.read().as_deref() {
                    div { class: "library-state",
                        strong { "Search failed" }
                        p { "{err}" }
                    }
                } else if rows.is_empty() {
                    div { class: "library-state",
                        strong { "No store results" }
                        p { "Try a different title or keyword." }
                    }
                } else {
                    div { class: "st-store-grid",
                        for item in rows {
                            {render_store_card(item, on_open_app)}
                        }
                    }
                }
            }
        }
    }
}

/// SpaceTheme Store Gamepage view (matches `storeGamepage.webp`).
#[component]
pub(crate) fn StoreAppView(
    app_id: u32,
    bridge: Result<CliBridge, String>,
    owned_game: Option<GameSummary>,
    on_back_store: EventHandler<()>,
    on_open_in_library: EventHandler<u32>,
    on_install_game: EventHandler<GameSummary>,
) -> Element {
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut detail = use_signal(|| None::<StoreAppDetail>);
    let mut selected_shot = use_signal(|| 0_usize);
    let mut wishlist_busy = use_signal(|| false);
    let mut wishlisted = use_signal(|| false);
    let wishlist_bridge = bridge.clone();

    use_effect(use_reactive!(|app_id| {
        loading.set(true);
        error.set(None);
        detail.set(None);
        selected_shot.set(0);
        match bridge.clone() {
            Ok(cli) => {
                spawn(async move {
                    let (info_res, wish_res) =
                        tokio::join!(cli.fetch_store_app(app_id), cli.fetch_wishlist());
                    match info_res {
                        Ok(info) => detail.set(Some(info)),
                        Err(err) => error.set(Some(err.to_string())),
                    }
                    if let Ok(wish) = wish_res {
                        wishlisted.set(wish.items.iter().any(|item| item.app_id == app_id));
                    }
                    loading.set(false);
                });
            }
            Err(err) => {
                error.set(Some(err));
                loading.set(false);
            }
        }
    }));

    if loading() {
        return rsx! {
            div { class: "st-main-stack",
                div { class: "library-state",
                    div { class: "st-radial-loader" }
                    span { "Loading store page…" }
                }
            }
        };
    }

    let Some(app) = detail.read().clone() else {
        return rsx! {
            div { class: "st-main-stack",
                div { class: "library-state",
                    strong { "Store page unavailable" }
                    if let Some(err) = error.read().as_deref() {
                        p { "{err}" }
                    }
                    button {
                        class: "aurelia-button primary",
                        onclick: move |_| on_back_store.call(()),
                        "Back to Store"
                    }
                }
            }
        };
    };

    let active_shot = app
        .screenshots
        .get(selected_shot())
        .cloned()
        .or_else(|| app.assets.header.clone())
        .unwrap_or_else(|| {
            format!(
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/header.jpg",
                app.app_id
            )
        });
    let capsule_header = app.assets.header.clone().unwrap_or_else(|| {
        format!(
            "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/header.jpg",
            app.app_id
        )
    });
    let store_url = app
        .store_url
        .clone()
        .unwrap_or_else(|| format!("https://store.steampowered.com/app/{}", app.app_id));

    rsx! {
        div { class: "st-main-stack",
            div { class: "st-store-subbar",
                button {
                    class: "st-store-pill",
                    onclick: move |_| on_back_store.call(()),
                    "‹ Store Home"
                }
                div { style: "display: flex; align-items: center; gap: 6px;",
                    button {
                        class: if wishlisted() { "st-wishlist-pill active" } else { "st-wishlist-pill" },
                        disabled: wishlist_busy(),
                        onclick: move |_| {
                            if let Ok(cli) = wishlist_bridge.clone() {
                                let currently = wishlisted();
                                wishlist_busy.set(true);
                                spawn(async move {
                                    let res = if currently {
                                        cli.wishlist_remove(app_id).await
                                    } else {
                                        cli.wishlist_add(app_id).await
                                    };
                                    if res.is_ok() {
                                        wishlisted.set(!currently);
                                    }
                                    wishlist_busy.set(false);
                                });
                            }
                        },
                        {bookmark_svg()}
                        span { if wishlisted() { "On Wishlist" } else { "Add to Wishlist" } }
                    }
                    button {
                        class: "st-store-pill",
                        onclick: move |_| open_external_url(&store_url),
                        {store_svg()}
                        span { "Steam Web" }
                    }
                }
            }

            div { class: "st-store-app-header",
                h1 { "{app.name}" }
                if !app.app_type.is_empty() {
                    span { class: "st-tag-chip", "{app.app_type}" }
                }
                if app.early_access {
                    span { class: "st-tag-chip accent", "Early Access" }
                }
            }

            div { class: "st-store-app-grid",
                div { class: "st-gamepage-col",
                    div { class: "st-panel-card",
                        img { class: "st-store-screenshot-main", src: "{active_shot}", alt: "" }
                        if app.screenshots.len() > 1 {
                            div { class: "st-store-thumbs",
                                for (idx, shot) in app.screenshots.iter().take(8).enumerate() {
                                    button {
                                        key: "{idx}",
                                        class: if idx == selected_shot() { "st-store-thumb active" } else { "st-store-thumb" },
                                        onclick: move |_| selected_shot.set(idx),
                                        img { src: "{shot}", alt: "" }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "st-panel-card",
                        div { class: "st-store-buy-row",
                            div {
                                strong { style: "font-size: 16px; color: #ffffff;",
                                    if let Some(lib_game) = owned_game.as_ref() {
                                        if lib_game.is_installed {
                                            "{app.name} is installed"
                                        } else {
                                            "{app.name} is in your library"
                                        }
                                    } else {
                                        "Buy {app.name}"
                                    }
                                }
                                if !app.platforms.is_empty() {
                                    div { class: "st-detail-label", "{app.platforms.join(\" · \")}" }
                                }
                            }
                            div { style: "display: flex; align-items: center; gap: 10px;",
                                if let Some(lib_game) = owned_game {
                                    if !lib_game.is_installed {
                                        {
                                            let for_install = lib_game.clone();
                                            rsx! {
                                                button {
                                                    class: "aurelia-button install",
                                                    onclick: move |_| on_install_game.call(for_install.clone()),
                                                    "Install"
                                                }
                                            }
                                        }
                                    }
                                    button {
                                        class: "aurelia-button play",
                                        onclick: move |_| on_open_in_library.call(lib_game.app_id),
                                        "Open in Library"
                                    }
                                } else {
                                    {render_detail_price(&app)}
                                    {
                                        let url_buy = app.store_url.clone().unwrap_or_else(|| {
                                            format!("https://store.steampowered.com/app/{}", app.app_id)
                                        });
                                        rsx! {
                                            button {
                                                class: "aurelia-button play",
                                                onclick: move |_| open_external_url(&url_buy),
                                                "View on Steam"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if !app.purchase_options.is_empty() {
                        div { class: "st-panel-card",
                            div { class: "st-panel-card-header",
                                span { "Packages & Bundles" }
                                span { "{app.purchase_options.len()}" }
                            }
                            for opt in app.purchase_options.iter().take(6) {
                                div { key: "{opt.id}", class: "st-subcard",
                                    div { class: "st-detail-row",
                                        span { class: "st-detail-value", style: "text-align: left;", "{opt.name}" }
                                        div { style: "display: flex; align-items: center; gap: 8px;",
                                            if opt.discount_pct > 0 {
                                                span { class: "st-discount-badge", "-{opt.discount_pct}%" }
                                            }
                                            span { class: "st-price-final",
                                                "{opt.price.as_deref().unwrap_or(\"Included\")}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                div { class: "st-gamepage-col",
                    div { class: "st-panel-card",
                        img { class: "st-store-capsule-header", src: "{capsule_header}", alt: "{app.name}" }
                        if !app.description.is_empty() {
                            p { class: "auth-card-description", "{app.description}" }
                        }
                        div { class: "st-subcard",
                            if let Some(reviews) = app.reviews.as_deref() {
                                div { class: "st-detail-row",
                                    span { class: "st-detail-label", "Reviews" }
                                    span { class: "st-detail-value", style: "color: rgb(var(--st-green));", "{reviews}" }
                                }
                            }
                            if let Some(date) = app.release_date.as_deref() {
                                div { class: "st-detail-row",
                                    span { class: "st-detail-label", "Release Date" }
                                    span { class: "st-detail-value", "{date}" }
                                }
                            }
                            if !app.developers.is_empty() {
                                div { class: "st-detail-row",
                                    span { class: "st-detail-label", "Developer" }
                                    span { class: "st-detail-value", "{app.developers.join(\", \")}" }
                                }
                            }
                            if !app.publishers.is_empty() {
                                div { class: "st-detail-row",
                                    span { class: "st-detail-label", "Publisher" }
                                    span { class: "st-detail-value", "{app.publishers.join(\", \")}" }
                                }
                            }
                        }
                        if !app.tags.is_empty() {
                            div { class: "st-tag-row",
                                for tag in app.tags.iter().filter_map(|t| t.name.as_deref()).take(8) {
                                    span { key: "{tag}", class: "st-tag-chip", "{tag}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// SpaceTheme Wishlist view.
#[component]
pub(crate) fn WishlistView(
    bridge: Result<CliBridge, String>,
    on_open_app: EventHandler<u32>,
    on_back_store: EventHandler<()>,
) -> Element {
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut data = use_signal(WishlistData::default);
    let mut reload = use_signal(|| 0_u64);

    use_effect(move || {
        let _gen = reload();
        loading.set(true);
        error.set(None);
        match bridge.clone() {
            Ok(cli) => {
                spawn(async move {
                    match cli.fetch_wishlist().await {
                        Ok(wish) => data.set(wish),
                        Err(err) => error.set(Some(err.to_string())),
                    }
                    loading.set(false);
                });
            }
            Err(err) => {
                error.set(Some(err));
                loading.set(false);
            }
        }
    });

    let wish = data.read().clone();

    rsx! {
        div { class: "st-main-stack",
            div { class: "st-store-subbar",
                button {
                    class: "st-store-pill",
                    onclick: move |_| on_back_store.call(()),
                    "‹ Store Home"
                }
                button {
                    class: "st-store-pill",
                    onclick: move |_| reload += 1,
                    "Refresh Wishlist"
                }
            }
            section { class: "st-shelf",
                div { class: "st-shelf-header",
                    span { class: "st-shelf-title",
                        "Wishlist"
                        span { class: "st-shelf-count", "({wish.total})" }
                    }
                    div { class: "st-shelf-divider" }
                }
                if loading() {
                    div { class: "library-state",
                        div { class: "st-radial-loader" }
                        span { "Loading wishlist…" }
                    }
                } else if let Some(err) = error.read().as_deref() {
                    div { class: "library-state",
                        strong { "Couldn't load wishlist" }
                        p { "{err}" }
                    }
                } else if wish.items.is_empty() {
                    div { class: "library-state",
                        strong { "Your wishlist is empty" }
                        p { "Add games from the Steam Store to track discounts here." }
                    }
                } else {
                    div { class: "st-store-grid",
                        for item in wish.items {
                            {render_store_card(item, on_open_app)}
                        }
                    }
                }
            }
        }
    }
}

fn render_store_subbar(
    active_tab: StoreTab,
    query_text: &str,
    wishlist_count: usize,
    mut tab: Signal<StoreTab>,
    mut search_query: Signal<String>,
    on_submit_search: EventHandler<String>,
    on_open_wishlist: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "st-store-subbar",
            div { class: "st-store-nav-pills",
                button {
                    class: if active_tab == StoreTab::Featured { "st-store-pill active" } else { "st-store-pill" },
                    onclick: move |_| tab.set(StoreTab::Featured),
                    "Featured"
                }
                button {
                    class: if active_tab == StoreTab::TopSellers { "st-store-pill active" } else { "st-store-pill" },
                    onclick: move |_| tab.set(StoreTab::TopSellers),
                    "Top Sellers"
                }
                button {
                    class: if active_tab == StoreTab::Specials { "st-store-pill active" } else { "st-store-pill" },
                    onclick: move |_| tab.set(StoreTab::Specials),
                    "Specials"
                }
            }
            div { style: "display: flex; align-items: center; gap: 8px;",
                form {
                    class: "st-store-search-form",
                    onsubmit: move |event| {
                        event.prevent_default();
                        let q = search_query.read().trim().to_string();
                        if !q.is_empty() {
                            on_submit_search.call(q);
                        }
                    },
                    label { class: "st-store-search",
                        input {
                            r#type: "search",
                            placeholder: "Search the store",
                            value: "{query_text}",
                            oninput: move |event| search_query.set(event.value()),
                        }
                        button {
                            r#type: "submit",
                            class: "st-store-search-btn",
                            title: "Search the store",
                            {search_svg()}
                        }
                    }
                }
                button {
                    class: "st-wishlist-pill",
                    title: "Open Wishlist",
                    onclick: move |_| on_open_wishlist.call(()),
                    {bookmark_svg()}
                    span { "{wishlist_count}" }
                }
            }
        }
    }
}

fn render_store_card(item: StoreAppRow, on_open_app: EventHandler<u32>) -> Element {
    let app_id = item.app_id;
    let title = item.display_name();
    let art = item.header_url();
    rsx! {
        button {
            key: "{app_id}",
            class: "st-store-card",
            onclick: move |_| on_open_app.call(app_id),
            img { class: "st-store-card-img", src: "{art}", alt: "{title}" }
            div { class: "st-store-card-body",
                strong { class: "st-store-card-title", "{title}" }
                div { class: "st-store-card-footer",
                    span { class: "st-store-card-sub",
                        "{item.release_date.as_deref().or(item.reviews.as_deref()).unwrap_or(\"\")}"
                    }
                    {render_price_pill(&item)}
                }
            }
        }
    }
}

fn render_price_pill(item: &StoreAppRow) -> Element {
    if item.is_free {
        return rsx! { span { class: "st-price-final", "Free" } };
    }
    rsx! {
        div { class: "st-price-box",
            if item.discount_pct > 0 {
                span { class: "st-discount-badge", "-{item.discount_pct}%" }
            }
            div { class: "st-price-stack",
                if item.discount_pct > 0 {
                    if let Some(orig) = item.original_price.as_deref() {
                        span { class: "st-price-original", "{orig}" }
                    }
                }
                span { class: "st-price-final",
                    "{item.price.as_deref().unwrap_or(\"—\")}"
                }
            }
        }
    }
}

fn render_detail_price(app: &StoreAppDetail) -> Element {
    if app.is_free {
        return rsx! { span { class: "st-price-final", "Free to Play" } };
    }
    rsx! {
        div { class: "st-price-box",
            if app.discount_pct > 0 {
                span { class: "st-discount-badge", "-{app.discount_pct}%" }
            }
            div { class: "st-price-stack",
                if app.discount_pct > 0 {
                    if let Some(orig) = app.original_price.as_deref() {
                        span { class: "st-price-original", "{orig}" }
                    }
                }
                span { class: "st-price-final",
                    "{app.price.as_deref().unwrap_or(\"View on Steam\")}"
                }
            }
        }
    }
}
