//! Process bridge for the sibling Aurelia CLI.

use crate::gui::model::{
    GameSummary, InstallPreview, StoreAppDetail, StoreAppRow, StoreEventItem, WishlistData,
};
use anyhow::{Context, Result, bail};
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::mpsc::{self, UnboundedReceiver};

/// Typed events emitted by `aurelia --json` commands.
#[derive(Debug, Clone, PartialEq)]
pub enum CliEvent {
    Progress {
        state: String,
        bytes_done: u64,
        total_bytes: u64,
        percent: f64,
        speed_bps: u64,
        file: Option<String>,
    },
    QrChallenge {
        url: String,
    },
    QrScanned,
    GuardRequired {
        kind: String,
    },
    AwaitingConfirmation {
        message: String,
    },
    Result {
        ok: bool,
        kind: String,
        message: String,
    },
    Error {
        message: String,
    },
}

/// A GUI action routed through the existing CLI implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    LoginQr,
    Install {
        app_id: u32,
    },
    InstallTo {
        app_id: u32,
        library: Option<String>,
        language: Option<String>,
    },
    Update {
        app_id: u32,
    },
    Play {
        app_id: u32,
    },
    StopGame {
        app_id: u32,
    },
    StopInstall {
        app_id: u32,
    },
    PauseInstall {
        app_id: u32,
    },
}

/// Session details reported by `aurelia --json login --health`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionInfo {
    pub logged_in: bool,
    pub account: Option<String>,
    pub steam_id: Option<u64>,
}

/// Resolved location of the CLI executable distributed beside the GUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliBridge {
    executable: PathBuf,
}

/// A running CLI task and its merged stdout/stderr event stream.
pub struct CliProcess {
    child: Child,
    events: UnboundedReceiver<CliEvent>,
    // QR login listens for stdin EOF as cancellation, so keep the pipe alive until
    // the GUI explicitly kills the child after the user cancels the operation.
    _stdin: Option<ChildStdin>,
}

impl CliBridge {
    /// Find the CLI beside the GUI executable (or the Cargo development binary).
    pub fn discover() -> Result<Self> {
        let gui = std::env::current_exe().context("could not locate the Aurelia GUI executable")?;
        let executable = super::find_cli_binary(&gui).ok_or_else(|| {
            anyhow::anyhow!("the Aurelia CLI was not found beside {}", gui.display())
        })?;
        Ok(Self { executable })
    }

    /// Construct a bridge for a known CLI path.
    pub fn from_executable(executable: impl Into<PathBuf>) -> Self {
        Self {
            executable: executable.into(),
        }
    }

    /// Return the executable path used by this bridge.
    pub fn executable(&self) -> &std::path::Path {
        &self.executable
    }

    async fn run_json(&self, args: &[&str]) -> Result<String> {
        let mut command = Command::new(&self.executable);
        command
            .arg("--json")
            .args(args)
            .stdin(Stdio::null())
            .kill_on_drop(true);
        hide_console(&mut command);
        let output = command
            .output()
            .await
            .with_context(|| format!("could not start {}", self.executable.display()))?;

        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let message = stderr
                .lines()
                .chain(stdout.lines())
                .find_map(cli_error_message)
                .unwrap_or_else(|| format!("Aurelia CLI exited with {}", output.status));
            bail!(message);
        }

        Ok(stdout)
    }

    /// Check the saved Steam session without starting a new login flow.
    pub async fn session_is_authenticated(&self) -> Result<bool> {
        Ok(self.session_status().await?.logged_in)
    }

    /// Load the saved Steam session status and account metadata.
    pub async fn session_status(&self) -> Result<SessionInfo> {
        let stdout = self.run_json(&["login", "--health"]).await?;
        parse_session_info(&stdout)
    }

    /// Load the current library from the CLI's JSON output.
    pub async fn list_games(&self) -> Result<Vec<GameSummary>> {
        let stdout = self.run_json(&["list"]).await?;
        parse_game_list(&stdout)
    }

    /// Load the available Steam library folders and their free bytes.
    pub async fn list_libraries(&self) -> Result<Vec<(String, Option<u64>)>> {
        let stdout = self.run_json(&["libraries"]).await?;
        parse_libraries_json(&stdout)
    }

    /// Estimate download size, disk requirement, and languages via `aurelia install --dry-run`.
    pub async fn install_dry_run(&self, app_id: u32) -> Result<InstallPreview> {
        let id = app_id.to_string();
        let stdout = self.run_json(&["install", &id, "--dry-run"]).await?;
        parse_install_preview(&stdout)
    }

    /// Fetch top sellers, specials, or discounted top sellers from the Steam Store.
    pub async fn fetch_store_deals(&self, scope: &str, count: usize) -> Result<Vec<StoreAppRow>> {
        let count_arg = count.to_string();
        let stdout = self
            .run_json(&["deals", "--scope", scope, "--count", &count_arg])
            .await?;
        parse_store_results(&stdout)
    }

    /// Search the Steam Store by title.
    pub async fn search_store(&self, term: &str, count: usize) -> Result<Vec<StoreAppRow>> {
        let count_arg = count.to_string();
        let stdout = self
            .run_json(&["search", term, "--count", &count_arg])
            .await?;
        parse_store_results(&stdout)
    }

    /// Fetch active store-wide sales and events.
    pub async fn fetch_store_events(&self) -> Result<Vec<StoreEventItem>> {
        let stdout = self.run_json(&["events"]).await?;
        parse_store_events(&stdout)
    }

    /// Fetch the signed-in user's Steam wishlist.
    pub async fn fetch_wishlist(&self) -> Result<WishlistData> {
        let stdout = self.run_json(&["wishlist", "--count", "50"]).await?;
        parse_wishlist_json(&stdout)
    }

    /// Add an app to the signed-in user's wishlist.
    pub async fn wishlist_add(&self, app_id: u32) -> Result<()> {
        let id = app_id.to_string();
        let _ = self.run_json(&["wishlist", "add", &id]).await?;
        Ok(())
    }

    /// Remove an app from the signed-in user's wishlist.
    pub async fn wishlist_remove(&self, app_id: u32) -> Result<()> {
        let id = app_id.to_string();
        let _ = self.run_json(&["wishlist", "remove", &id]).await?;
        Ok(())
    }

    /// Fetch full Store metadata for one app via `aurelia info <app_id>`.
    pub async fn fetch_store_app(&self, app_id: u32) -> Result<StoreAppDetail> {
        let id = app_id.to_string();
        let stdout = self.run_json(&["info", &id]).await?;
        parse_store_app_detail(&stdout)
    }

    /// Start a supported action and stream its JSON/NDJSON events.
    pub async fn start(&self, action: CliCommand) -> Result<CliProcess> {
        let mut args: Vec<String> = vec!["--json".into()];
        let keep_stdin_open = matches!(action, CliCommand::LoginQr);
        match action {
            CliCommand::LoginQr => {
                args.push("login".into());
                args.push("--qr".into());
            }
            CliCommand::Install { app_id } => {
                args.push("install".into());
                args.push(app_id.to_string());
            }
            CliCommand::InstallTo {
                app_id,
                library,
                language,
            } => {
                args.push("install".into());
                args.push(app_id.to_string());
                if let Some(lib) = library.filter(|s| !s.trim().is_empty()) {
                    args.push("--library".into());
                    args.push(lib);
                }
                if let Some(lang) = language.filter(|s| !s.trim().is_empty()) {
                    args.push("--language".into());
                    args.push(lang);
                }
            }
            CliCommand::Update { app_id } => {
                args.push("update".into());
                args.push(app_id.to_string());
            }
            CliCommand::Play { app_id } => {
                args.push("play".into());
                args.push(app_id.to_string());
            }
            CliCommand::StopGame { app_id } => {
                args.push("stop".into());
                args.push(app_id.to_string());
            }
            CliCommand::StopInstall { app_id } => {
                args.push("install".into());
                args.push("stop".into());
                args.push(app_id.to_string());
            }
            CliCommand::PauseInstall { app_id } => {
                args.push("install".into());
                args.push("pause".into());
                args.push(app_id.to_string());
            }
        }

        let mut command = Command::new(&self.executable);
        command
            .args(args)
            .stdin(if keep_stdin_open {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        hide_console(&mut command);
        let mut child = command
            .spawn()
            .with_context(|| format!("could not start {}", self.executable.display()))?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().context("CLI stdout was not piped")?;
        let stderr = child.stderr.take().context("CLI stderr was not piped")?;
        let (sender, events) = mpsc::unbounded_channel();
        tokio::spawn(read_events(stdout, sender.clone()));
        tokio::spawn(read_events(stderr, sender));

        Ok(CliProcess {
            child,
            events,
            _stdin: stdin,
        })
    }
}

/// Parse the `logged_in` state from `aurelia --json login --health`.
pub fn parse_session_health(raw: &str) -> Result<bool> {
    Ok(parse_session_info(raw)?.logged_in)
}

/// Parse session status and account metadata from `aurelia --json login --health`.
pub fn parse_session_info(raw: &str) -> Result<SessionInfo> {
    let value: serde_json::Value =
        serde_json::from_str(raw).context("invalid session health JSON")?;
    let logged_in = value
        .get("logged_in")
        .and_then(serde_json::Value::as_bool)
        .context("Aurelia CLI returned no logged_in session status")?;
    let account = value
        .get("account")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let steam_id = value.get("steam_id").and_then(serde_json::Value::as_u64);
    Ok(SessionInfo {
        logged_in,
        account,
        steam_id,
    })
}

impl CliProcess {
    /// Receive the next parsed event from either output stream.
    pub async fn next_event(&mut self) -> Option<CliEvent> {
        self.events.recv().await
    }

    /// Wait for process termination after its output streams have closed.
    pub async fn wait(&mut self) -> Result<ExitStatus> {
        self.child
            .wait()
            .await
            .context("failed waiting for Aurelia CLI")
    }

    /// Cancel the current operation.
    pub async fn terminate(&mut self) -> Result<()> {
        if self.child.id().is_some() {
            self.child
                .kill()
                .await
                .context("failed to stop Aurelia CLI operation")?;
        }
        Ok(())
    }
}

/// Parse the JSON array returned by `aurelia --json list`.
pub fn parse_game_list(raw: &str) -> Result<Vec<GameSummary>> {
    let value: serde_json::Value = serde_json::from_str(raw).context("invalid library JSON")?;
    if let Some(games) = value.as_array() {
        return serde_json::from_value(serde_json::Value::Array(games.clone()))
            .context("invalid game entry in library JSON");
    }

    if let Some(message) = value
        .get("error")
        .and_then(serde_json::Value::as_str)
        .or_else(|| value.get("message").and_then(serde_json::Value::as_str))
    {
        bail!(message.to_string());
    }

    bail!("Aurelia CLI returned a non-library JSON response")
}

/// Parse the JSON object returned by `aurelia --json libraries`.
pub fn parse_libraries_json(raw: &str) -> Result<Vec<(String, Option<u64>)>> {
    let value: serde_json::Value = serde_json::from_str(raw).context("invalid libraries JSON")?;
    let Some(entries) = value.get("libraries").and_then(serde_json::Value::as_array) else {
        if let Some(message) = value
            .get("error")
            .and_then(serde_json::Value::as_str)
            .or_else(|| value.get("message").and_then(serde_json::Value::as_str))
        {
            bail!(message.to_string());
        }
        return Ok(Vec::new());
    };
    Ok(entries
        .iter()
        .filter_map(|entry| {
            let path = entry.get("path")?.as_str()?.to_string();
            let free = entry.get("free_bytes").and_then(serde_json::Value::as_u64);
            Some((path, free))
        })
        .collect())
}

/// Parse the JSON object returned by `aurelia --json install <app_id> --dry-run`.
pub fn parse_install_preview(raw: &str) -> Result<InstallPreview> {
    let value: serde_json::Value =
        serde_json::from_str(raw).context("invalid install preview JSON")?;
    if let Some(message) = value
        .get("error")
        .and_then(serde_json::Value::as_str)
        .or_else(|| value.get("message").and_then(serde_json::Value::as_str))
    {
        bail!(message.to_string());
    }
    serde_json::from_value(value).context("unexpected install preview JSON shape")
}

/// Parse the `results` array returned by `aurelia deals --json` and `aurelia search --json`.
pub fn parse_store_results(raw: &str) -> Result<Vec<StoreAppRow>> {
    let value: serde_json::Value = serde_json::from_str(raw).context("invalid store JSON")?;
    if let Some(message) = value
        .get("error")
        .and_then(serde_json::Value::as_str)
        .or_else(|| value.get("message").and_then(serde_json::Value::as_str))
    {
        bail!(message.to_string());
    }
    let Some(results) = value.get("results").and_then(serde_json::Value::as_array) else {
        return Ok(Vec::new());
    };
    serde_json::from_value(serde_json::Value::Array(results.clone()))
        .context("unexpected store row JSON shape")
}

/// Parse the `events` array returned by `aurelia events --json`.
pub fn parse_store_events(raw: &str) -> Result<Vec<StoreEventItem>> {
    let value: serde_json::Value = serde_json::from_str(raw).context("invalid events JSON")?;
    if let Some(message) = value
        .get("error")
        .and_then(serde_json::Value::as_str)
        .or_else(|| value.get("message").and_then(serde_json::Value::as_str))
    {
        bail!(message.to_string());
    }
    let Some(events) = value.get("events").and_then(serde_json::Value::as_array) else {
        return Ok(Vec::new());
    };
    serde_json::from_value(serde_json::Value::Array(events.clone()))
        .context("unexpected store event JSON shape")
}

/// Parse the JSON object returned by `aurelia wishlist --json`.
pub fn parse_wishlist_json(raw: &str) -> Result<WishlistData> {
    let value: serde_json::Value = serde_json::from_str(raw).context("invalid wishlist JSON")?;
    if let Some(message) = value
        .get("error")
        .and_then(serde_json::Value::as_str)
        .or_else(|| value.get("message").and_then(serde_json::Value::as_str))
    {
        bail!(message.to_string());
    }
    serde_json::from_value(value).context("unexpected wishlist JSON shape")
}

/// Parse the JSON object returned by `aurelia info <app_id> --json`.
pub fn parse_store_app_detail(raw: &str) -> Result<StoreAppDetail> {
    let value: serde_json::Value = serde_json::from_str(raw).context("invalid info JSON")?;
    if let Some(message) = value
        .get("error")
        .and_then(serde_json::Value::as_str)
        .or_else(|| value.get("message").and_then(serde_json::Value::as_str))
    {
        bail!(message.to_string());
    }
    serde_json::from_value(value).context("unexpected info JSON shape")
}

/// Parse one JSON/NDJSON line. Malformed, unrelated, and future events are ignored.
pub fn parse_cli_event(line: &str) -> Option<CliEvent> {
    let value: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let event = value.get("event").and_then(serde_json::Value::as_str);

    if event == Some("progress") {
        let bytes_done = value
            .get("bytes_downloaded")
            .or_else(|| value.get("bytes_done"))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_default();
        let total_bytes = value
            .get("total_bytes")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_default();
        let percent = value
            .get("percent")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or_else(|| {
                if total_bytes == 0 {
                    0.0
                } else {
                    bytes_done as f64 * 100.0 / total_bytes as f64
                }
            })
            .clamp(0.0, 100.0);
        return Some(CliEvent::Progress {
            state: string_field(&value, "state").unwrap_or_else(|| "working".into()),
            bytes_done,
            total_bytes,
            percent,
            speed_bps: value
                .get("speed_bps")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or_default(),
            file: string_field(&value, "file"),
        });
    }

    match event {
        Some("qr_challenge") => Some(CliEvent::QrChallenge {
            url: string_field(&value, "url")?,
        }),
        Some("qr_scanned") => Some(CliEvent::QrScanned),
        Some("guard_required") => Some(CliEvent::GuardRequired {
            kind: string_field(&value, "type").unwrap_or_else(|| "code".into()),
        }),
        Some("awaiting_confirmation") => Some(CliEvent::AwaitingConfirmation {
            message: string_field(&value, "message")
                .unwrap_or_else(|| "Approve the login in Steam Mobile.".into()),
        }),
        Some("result") => {
            let ok = value
                .get("ok")
                .and_then(serde_json::Value::as_bool)
                // Existing commands such as install/update report their success
                // result with a `status` but no `ok`; nonzero exit status remains
                // authoritative to the process caller.
                .unwrap_or_else(|| value.get("error").is_none());
            Some(CliEvent::Result {
                ok,
                kind: string_field(&value, "type")
                    .or_else(|| string_field(&value, "status"))
                    .unwrap_or_default(),
                message: if ok {
                    string_field(&value, "account")
                        .or_else(|| string_field(&value, "status"))
                        .unwrap_or_else(|| "Operation completed".into())
                } else {
                    string_field(&value, "error")
                        .or_else(|| string_field(&value, "message"))
                        .unwrap_or_else(|| "Operation failed".into())
                },
            })
        }
        Some("error") => Some(CliEvent::Error {
            message: string_field(&value, "message")
                .or_else(|| string_field(&value, "error"))
                .unwrap_or_else(|| "Aurelia CLI reported an error".into()),
        }),
        Some("not_found") => Some(CliEvent::Error {
            message: "No matching install was found.".into(),
        }),
        Some("pausing" | "stopping") => Some(CliEvent::Result {
            ok: true,
            kind: event?.to_owned(),
            message: if event == Some("pausing") {
                "Pausing install".into()
            } else {
                "Stopping install".into()
            },
        }),
        _ if value.get("error").is_some() => Some(CliEvent::Error {
            message: string_field(&value, "error")
                .unwrap_or_else(|| "Aurelia CLI reported an error".into()),
        }),
        _ => None,
    }
}

fn string_field(value: &serde_json::Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

fn cli_error_message(line: &str) -> Option<String> {
    match parse_cli_event(line)? {
        CliEvent::Error { message } => Some(message),
        CliEvent::Result {
            ok: false, message, ..
        } => Some(message),
        _ => None,
    }
}

async fn read_events<R>(stream: R, sender: mpsc::UnboundedSender<CliEvent>)
where
    R: tokio::io::AsyncRead + Unpin,
{
    let mut lines = BufReader::new(stream).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if let Some(event) = parse_cli_event(&line)
            && sender.send(event).is_err()
        {
            break;
        }
    }
}

#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.as_std_mut().creation_flags(0x08000000);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::parse_session_health;

    #[test]
    fn session_health_reports_logged_in_state() {
        assert!(parse_session_health(r#"{"logged_in":true,"account":"alice"}"#).unwrap());
        assert!(!parse_session_health(r#"{"logged_in":false}"#).unwrap());

        let info = super::parse_session_info(
            r#"{"logged_in":true,"account":"alice","steam_id":76561198000000000}"#,
        )
        .unwrap();
        assert_eq!(info.account.as_deref(), Some("alice"));
        assert_eq!(info.steam_id, Some(76561198000000000));
    }

    #[test]
    fn session_health_rejects_malformed_or_missing_status() {
        assert!(parse_session_health("not json").is_err());
        assert!(parse_session_health(r#"{"account":"alice"}"#).is_err());
    }
}
