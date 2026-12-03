//! Verify the release login inside its own WebView2 instance.

use std::{path::Path, path::PathBuf, time::Duration};

use anyhow::{Context, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use dioxus::desktop::{DesktopContext, use_window, wry::WebViewExtWindows};
use dioxus::prelude::*;
use serde_json::Value;
use tokio::{sync::oneshot, time::timeout};
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use windows_core::w;

pub(super) fn use_render_check() {
    let output = consume_context::<Option<PathBuf>>();
    let window = use_window();
    use_effect(move || {
        if let Some(output) = output.clone() {
            let window = window.clone();
            spawn(async move {
                let result = check_login(&window, &output).await;
                if let Err(error) = &result {
                    let _ = std::fs::write(output.join("render-error.txt"), format!("{error:#}"));
                }
                std::process::exit(i32::from(result.is_err()));
            });
        }
    });
}

async fn check_login(window: &DesktopContext, output: &Path) -> Result<()> {
    let evidence: Value = timeout(
        Duration::from_secs(25),
        document::eval(include_str!("check_render.js")).join(),
    )
    .await
    .context("the login did not return its rendered styles")??;
    std::fs::write(
        output.join("render.json"),
        serde_json::to_vec_pretty(&evidence)?,
    )?;
    capture_login(window, &output.join("gui-smoke.png")).await?;
    anyhow::ensure!(
        evidence["passed"].as_bool() == Some(true),
        "SpaceTheme styles were not applied to the login"
    );
    Ok(())
}

async fn capture_login(window: &DesktopContext, path: &Path) -> Result<()> {
    let (send, receive) = oneshot::channel();
    let callback =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, json| {
            let _ = send.send(status.map(|()| json));
            Ok(())
        }));
    // The Dioxus task runs on the window thread that owns this WebView2.
    // The COM callback sends the result after control returns to that thread.
    unsafe {
        window.webview.webview().CallDevToolsProtocolMethod(
            w!("Page.captureScreenshot"),
            w!("{\"format\":\"png\"}"),
            &callback,
        )?;
    }
    let json = timeout(Duration::from_secs(8), receive)
        .await
        .context("WebView2 did not return a screenshot")???;
    let result: Value = serde_json::from_str(&json)?;
    let data = result["data"]
        .as_str()
        .context("WebView2 returned no screenshot data")?;
    std::fs::write(path, STANDARD.decode(data)?)?;
    Ok(())
}
