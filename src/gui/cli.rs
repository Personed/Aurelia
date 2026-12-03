//! Process bridge for the sibling Aurelia CLI.

use crate::gui::model::GameSummary;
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliCommand {
    LoginQr,
    Install { app_id: u32 },
    Update { app_id: u32 },
    Play { app_id: u32 },
    StopGame { app_id: u32 },
    StopInstall { app_id: u32 },
    PauseInstall { app_id: u32 },
}

/// Resolved location of the CLI executable distributed beside the GUI.
#[derive(Debug, Clone)]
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

    /// Check the saved Steam session without starting a new login flow.
    pub async fn session_is_authenticated(&self) -> Result<bool> {
        let mut command = Command::new(&self.executable);
        command
            .args(["--json", "login", "--health"])
            .stdin(Stdio::null())
            .kill_on_drop(true);
        hide_console(&mut command);
        let output = command
            .output()
            .await
            .with_context(|| format!("could not start {}", self.executable.display()))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let message = stderr
                .lines()
                .chain(stdout.lines())
                .find_map(cli_error_message)
                .unwrap_or_else(|| format!("Aurelia CLI exited with {}", output.status));
            bail!(message);
        }

        parse_session_health(&stdout)
    }

    /// Load the current library from the CLI's JSON output.
    pub async fn list_games(&self) -> Result<Vec<GameSummary>> {
        let mut command = Command::new(&self.executable);
        command
            .args(["--json", "list"])
            .stdin(Stdio::null())
            .kill_on_drop(true);
        hide_console(&mut command);
        let output = command
            .output()
            .await
            .with_context(|| format!("could not start {}", self.executable.display()))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let message = stderr
                .lines()
                .chain(stdout.lines())
                .find_map(cli_error_message)
                .unwrap_or_else(|| format!("Aurelia CLI exited with {}", output.status));
            bail!(message);
        }

        parse_game_list(&stdout)
    }

    /// Start a supported action and stream its JSON/NDJSON events.
    pub async fn start(&self, action: CliCommand) -> Result<CliProcess> {
        let mut args = vec!["--json"];
        let app_id;
        match action {
            CliCommand::LoginQr => args.extend(["login", "--qr"]),
            CliCommand::Install { app_id: id } => {
                app_id = id.to_string();
                args.extend(["install", &app_id]);
            }
            CliCommand::Update { app_id: id } => {
                app_id = id.to_string();
                args.extend(["update", &app_id]);
            }
            CliCommand::Play { app_id: id } => {
                app_id = id.to_string();
                args.extend(["play", &app_id]);
            }
            CliCommand::StopGame { app_id: id } => {
                app_id = id.to_string();
                args.extend(["stop", &app_id]);
            }
            CliCommand::StopInstall { app_id: id } => {
                app_id = id.to_string();
                args.extend(["install", "stop", &app_id]);
            }
            CliCommand::PauseInstall { app_id: id } => {
                app_id = id.to_string();
                args.extend(["install", "pause", &app_id]);
            }
        }

        let keep_stdin_open = action == CliCommand::LoginQr;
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
    let value: serde_json::Value =
        serde_json::from_str(raw).context("invalid session health JSON")?;
    value
        .get("logged_in")
        .and_then(serde_json::Value::as_bool)
        .context("Aurelia CLI returned no logged_in session status")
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
    }

    #[test]
    fn session_health_rejects_malformed_or_missing_status() {
        assert!(parse_session_health("not json").is_err());
        assert!(parse_session_health(r#"{"account":"alice"}"#).is_err());
    }
}
