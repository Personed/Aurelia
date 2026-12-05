use super::{download_arrow_svg, drive_svg};
use crate::gui::cli::CliBridge;
use crate::gui::{
    GameSummary, InstallDriveOption, InstallPreview, format_bytes_human, merge_install_targets,
    system_disks,
};
use dioxus::prelude::*;

/// Confirmed install target chosen in [`InstallModal`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct InstallSelection {
    pub app_id: u32,
    pub library: Option<String>,
    pub language: Option<String>,
}

/// SpaceTheme modal dialog for choosing install drive/library folder and language before installing.
#[component]
pub(crate) fn InstallModal(
    game: GameSummary,
    bridge: Result<CliBridge, String>,
    on_confirm: EventHandler<InstallSelection>,
    on_cancel: EventHandler<()>,
) -> Element {
    let mut drives = use_signal(|| merge_install_targets(Vec::new(), &system_disks()));
    let mut selected_path = use_signal(|| {
        drives
            .read()
            .first()
            .map(|drive| drive.path.clone())
            .unwrap_or_default()
    });
    let mut preview = use_signal(|| None::<InstallPreview>);
    let mut preview_loading = use_signal(|| true);
    let mut preview_error = use_signal(|| None::<String>);
    let mut selected_language = use_signal(String::new);

    let app_id = game.app_id;
    use_effect(use_reactive!(|app_id| {
        preview_loading.set(true);
        preview_error.set(None);
        preview.set(None);
        let disks = system_disks();
        match bridge.clone() {
            Ok(cli) => {
                spawn(async move {
                    let (libs_res, dry_res) =
                        tokio::join!(cli.list_libraries(), cli.install_dry_run(app_id));
                    let libs = libs_res.unwrap_or_default();
                    let merged = merge_install_targets(libs, &disks);
                    if let Some(first) = merged.first() {
                        selected_path.set(first.path.clone());
                    }
                    drives.set(merged);
                    match dry_res {
                        Ok(info) => {
                            let default_lang = info
                                .default_language
                                .clone()
                                .or_else(|| info.languages.first().cloned())
                                .unwrap_or_default();
                            selected_language.set(default_lang);
                            preview.set(Some(info));
                        }
                        Err(err) => preview_error.set(Some(err.to_string())),
                    }
                    preview_loading.set(false);
                });
            }
            Err(err) => {
                preview_error.set(Some(err));
                preview_loading.set(false);
            }
        }
    }));

    let art = game
        .assets
        .header
        .as_ref()
        .or(game.assets.capsule.as_ref())
        .or(game.assets.hero.as_ref());
    let drive_list = drives.read().clone();
    let current_path = selected_path.read().clone();
    let current_preview = preview.read().clone();
    let required_bytes = current_preview.as_ref().map_or(0, |info| info.disk_size);

    rsx! {
        div {
            class: "st-modal-backdrop",
            onclick: move |_| on_cancel.call(()),
            section {
                class: "st-modal-dialog",
                onclick: move |event| event.stop_propagation(),
                header { class: "st-modal-header",
                    span { class: "st-modal-title", "Install — {game.name}" }
                    button {
                        class: "st-modal-close",
                        title: "Cancel",
                        onclick: move |_| on_cancel.call(()),
                        "✕"
                    }
                }

                div { class: "st-modal-body",
                    div { class: "st-install-summary",
                        if let Some(url) = art {
                            img { class: "st-install-thumb", src: "{url}", alt: "" }
                        } else {
                            div { class: "st-install-thumb placeholder-art", "A" }
                        }
                        div { class: "st-install-meta",
                            strong { "{game.name}" }
                            if preview_loading() {
                                span { class: "st-detail-label", "Estimating download & disk space…" }
                            } else if let Some(info) = current_preview.as_ref() {
                                div { class: "st-install-sizes",
                                    span {
                                        "Download: "
                                        strong { "{format_bytes_human(info.download_size)}" }
                                    }
                                    span {
                                        "Space required: "
                                        strong { "{format_bytes_human(info.disk_size)}" }
                                    }
                                    if !info.platform.is_empty() {
                                        span { style: "text-transform: capitalize;", "{info.platform}" }
                                    }
                                }
                            } else if let Some(err) = preview_error.read().as_deref() {
                                span { class: "st-detail-label", "Size estimate unavailable ({err})" }
                            }
                        }
                    }

                    div { class: "st-modal-section",
                        div { class: "st-panel-card-header",
                            span { "Choose install location (disk / Steam library)" }
                            span { "{drive_list.len()} available" }
                        }
                        div { class: "st-drive-list",
                            for drive in drive_list.iter() {
                                {render_drive_option(drive, &current_path, required_bytes, selected_path)}
                            }
                        }
                        label { class: "st-path-field",
                            span { class: "auth-field-label", "Install library folder" }
                            input {
                                class: "st-text-input",
                                r#type: "text",
                                value: "{current_path}",
                                placeholder: "e.g. D:\\SteamLibrary",
                                oninput: move |event| selected_path.set(event.value()),
                            }
                        }
                    }

                    if let Some(info) = current_preview.as_ref() {
                        if !info.languages.is_empty() {
                            div { class: "st-modal-section",
                                label { class: "st-path-field",
                                    span { class: "auth-field-label", "Language" }
                                    select {
                                        class: "st-select-input",
                                        value: "{selected_language}",
                                        onchange: move |event| selected_language.set(event.value()),
                                        for lang in info.languages.iter() {
                                            option { key: "{lang}", value: "{lang}", "{lang}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                footer { class: "st-modal-footer",
                    button {
                        class: "aurelia-button",
                        onclick: move |_| on_cancel.call(()),
                        "Cancel"
                    }
                    button {
                        class: "aurelia-button install",
                        disabled: current_path.trim().is_empty(),
                        onclick: move |_| {
                            let lib = selected_path.read().trim().to_string();
                            let lang = selected_language.read().trim().to_string();
                            on_confirm.call(InstallSelection {
                                app_id,
                                library: (!lib.is_empty()).then_some(lib),
                                language: (!lang.is_empty()).then_some(lang),
                            });
                        },
                        {download_arrow_svg()}
                        span { "Install" }
                    }
                }
            }
        }
    }
}

fn render_drive_option(
    drive: &InstallDriveOption,
    current_path: &str,
    required_bytes: u64,
    mut selected_path: Signal<String>,
) -> Element {
    let is_selected = current_path.trim().eq_ignore_ascii_case(drive.path.trim());
    let path_for_click = drive.path.clone();
    let enough_space =
        required_bytes == 0 || drive.free_bytes.is_none_or(|free| free >= required_bytes);
    let used_pct = match (drive.free_bytes, drive.total_bytes) {
        (Some(free), Some(total)) if total > 0 => {
            ((total.saturating_sub(free)) as f64 * 100.0 / total as f64).clamp(0.0, 100.0)
        }
        _ => 0.0,
    };

    rsx! {
        button {
            key: "{drive.path}",
            class: if is_selected { "st-drive-card selected" } else { "st-drive-card" },
            onclick: move |_| selected_path.set(path_for_click.clone()),
            div { class: "st-drive-icon", {drive_svg()} }
            div { class: "st-drive-info",
                div { class: "st-drive-top",
                    strong { "{drive.label}" }
                    span {
                        class: if enough_space { "st-drive-free" } else { "st-drive-free low" },
                        if let Some(free) = drive.free_bytes {
                            "{format_bytes_human(free)} free"
                        } else {
                            "Available"
                        }
                    }
                }
                span { class: "st-drive-path", "{drive.path}" }
                if drive.total_bytes.is_some_and(|total| total > 0) {
                    div { class: "st-progress-track",
                        div { class: "st-progress-fill", style: "width: {used_pct:.1}%;" }
                    }
                }
            }
        }
    }
}
