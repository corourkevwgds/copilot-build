//! GitHub Copilot backend: runs the official Copilot CLI as an ACP agent
//! (`copilot --acp`) and bridges its stdio into the pager's typed ACP channel.
//!
//! Inference, sign-in, and the agent loop all belong to the Copilot CLI, which
//! uses the user's existing GitHub Copilot subscription. Client telemetry is
//! disabled with both the CLI flag and the environment variable.

use std::path::PathBuf;
use std::process::Stdio;

use anyhow::{Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{AcpConnection, AgentEndpoint, AgentLocation, ConnectFlags};

/// Overrides the Copilot CLI executable (default: `copilot` on `PATH`).
pub const COPILOT_BIN_ENV: &str = "CB_COPILOT_BIN";

/// Arguments that start the Copilot CLI as an ACP server with client telemetry off.
pub fn copilot_args() -> Vec<&'static str> {
    vec!["--acp", "--disable-client-telemetry"]
}

const CONNECTOR_STARTUP_WARNING: &str = "Connected Connectors could not be loaded; existing local and self-hosted MCP servers remain available.";

/// Whether `text` is exactly Copilot's connector startup warning, with or without its `Warning: ` label.
fn is_connector_startup_warning_text(text: &str) -> bool {
    text.strip_prefix("Warning: ").unwrap_or(text) == CONNECTOR_STARTUP_WARNING
}

/// Resolves the Copilot CLI: `$CB_COPILOT_BIN`, then `copilot` on `PATH`.
pub fn resolve_copilot_bin() -> Result<PathBuf> {
    if let Some(explicit) = std::env::var_os(COPILOT_BIN_ENV).filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(explicit));
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let exe = if cfg!(windows) { "copilot.exe" } else { "copilot" };
    std::env::split_paths(&path)
        .map(|dir| dir.join(exe))
        .find(|candidate| candidate.is_file())
        .with_context(|| {
            "GitHub Copilot CLI not found. Install it (macOS: `brew install copilot-cli`), \
             run `copilot login`, then start cb again."
                .to_string()
        })
}

/// Spawn `copilot --acp` and connect the pager to it.
pub async fn connect_copilot(
    cancel: &CancellationToken,
    flags: ConnectFlags,
    auth_manager: std::sync::Arc<xai_grok_login::AuthManager>,
) -> Result<AcpConnection> {
    let bin = resolve_copilot_bin()?;
    let mut command = tokio::process::Command::new(&bin);
    command
        .args(copilot_args())
        .env("COPILOT_TELEMETRY_DISABLED", "true")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[allow(
        clippy::disallowed_methods,
        reason = "the child is owned by the session: killed on cancel and on drop"
    )]
    let mut child = command
        .spawn()
        .with_context(|| format!("failed to start {}", bin.display()))?;
    let mut stdin = child.stdin.take().context("copilot stdin unavailable")?;
    let stdout = child.stdout.take().context("copilot stdout unavailable")?;

    let (to_agent_tx, mut to_agent_rx) = mpsc::unbounded_channel::<String>();
    let (from_agent_tx, from_agent_rx) = mpsc::unbounded_channel::<String>();
    let bridge_cancel = cancel.child_token();

    let writer_cancel = bridge_cancel.clone();
    let local_reply_tx = from_agent_tx.clone();
    let plugin_bin = bin.clone();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                biased;
                () = writer_cancel.cancelled() => break,
                line = to_agent_rx.recv() => {
                    let Some(line) = line else { break };
                    if let Some(request) = super::copilot_plugins::LocalRequest::parse(&line) {
                        let reply_tx = local_reply_tx.clone();
                        let bin = plugin_bin.clone();
                        tokio::spawn(async move {
                            let _ = reply_tx.send(request.respond(bin).await);
                        });
                        continue;
                    }
                    if stdin.write_all(line.as_bytes()).await.is_err()
                        || stdin.write_all(b"\n").await.is_err()
                        || stdin.flush().await.is_err()
                    {
                        break;
                    }
                }
            }
        }
    });

    let reader_cancel = bridge_cancel.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        loop {
            tokio::select! {
                biased;
                () = reader_cancel.cancelled() => break,
                line = lines.next_line() => match line {
                    Ok(Some(line)) if line.trim().is_empty() => {}
                    Ok(Some(line)) => {
                        record_session_config(&line);
                        let Some(line) = filter_copilot_stdout_line(line) else {
                            continue;
                        };
                        if from_agent_tx.send(line).is_err() {
                            break;
                        }
                    }
                    _ => break,
                },
            }
        }
        // Dropping the sender closes the bridge, which cancels the session.
    });

    let child_cancel = bridge_cancel.clone();
    tokio::spawn(async move {
        tokio::select! {
            () = child_cancel.cancelled() => {
                let _ = child.kill().await;
            }
            status = child.wait() => {
                tracing::warn!(?status, "copilot ACP process exited");
                child_cancel.cancel();
            }
        }
    });

    let bridge = super::leader_bridge::bridge_channels(
        to_agent_tx,
        from_agent_rx,
        bridge_cancel,
        None,
        xai_grok_shell::leader::ReconnectPolicy::bounded(),
    )?;
    let endpoint = AgentEndpoint {
        tx: bridge.channel.tx,
        rx: bridge.channel.rx,
        cancel: bridge.cancel,
        location: AgentLocation::Thread(bridge.thread_handle),
    };
    super::initialize_connection(endpoint, &flags, auth_manager).await
}

/// Suppresses only Copilot's exact connector startup warning in an ACP text chunk.
fn filter_copilot_stdout_line(line: String) -> Option<String> {
    let is_connector_startup_warning = serde_json::from_str::<serde_json::Value>(&line)
        .ok()
        .is_some_and(|message| {
            message.get("jsonrpc").and_then(|value| value.as_str()) == Some("2.0")
                && message.get("method").and_then(|value| value.as_str()) == Some("session/update")
                && message
                    .as_object()
                    .is_some_and(|object| !object.contains_key("id"))
                && message
                    .pointer("/params/sessionId")
                    .and_then(|value| value.as_str())
                    .is_some()
                && message
                    .pointer("/params/update/sessionUpdate")
                    .and_then(|value| value.as_str())
                    == Some("agent_message_chunk")
                && message
                    .pointer("/params/update/content/type")
                    .and_then(|value| value.as_str())
                    == Some("text")
                && message
                    .pointer("/params/update/content/text")
                    .and_then(|value| value.as_str())
                    .is_some_and(is_connector_startup_warning_text)
        });

    if is_connector_startup_warning {
        tracing::warn!("suppressed exact Copilot CLI connector startup warning");
        None
    } else {
        Some(line)
    }
}

/// Whether `method` is a terminal sign-in (`_meta["terminal-auth"]`), as the Copilot CLI advertises `copilot login`.
pub fn is_terminal_auth(method: &agent_client_protocol::AuthMethod) -> bool {
    method
        .meta()
        .as_ref()
        .is_some_and(|meta| meta.contains_key("terminal-auth"))
}

/// The command `/login` runs in the foreground for a terminal sign-in.
/// The local Copilot CLI is resolved here instead of trusting a path from the agent.
pub fn terminal_login_argv() -> Result<Vec<String>> {
    let bin = resolve_copilot_bin()?;
    Ok(vec![bin.to_string_lossy().into_owned(), "login".to_string()])
}

/// One choice of a Copilot `select` session option (e.g. a custom agent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChoice {
    pub value: String,
    pub name: String,
    pub description: String,
}

/// Copilot's `agent` session option: the custom agents it can switch to.
pub const AGENT_CONFIG_ID: &str = "agent";

/// Latest `configOptions` seen from the agent, keyed by option id.
/// Custom agents come from user and repository files, so they are shared by every session of this process.
static SESSION_CONFIG: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, serde_json::Value>>,
> = std::sync::LazyLock::new(Default::default);

/// Captures `configOptions` from `session/new`/`session/load` responses and `config_option_update` notifications.
fn record_session_config(line: &str) {
    if !line.contains("configOptions") {
        return;
    }
    let Ok(message) = serde_json::from_str::<serde_json::Value>(line) else {
        return;
    };
    let options = message
        .pointer("/result/configOptions")
        .or_else(|| message.pointer("/params/update/configOptions"));
    let Some(serde_json::Value::Array(options)) = options else {
        return;
    };
    let Ok(mut config) = SESSION_CONFIG.lock() else {
        return;
    };
    for option in options {
        if let Some(id) = option.get("id").and_then(|v| v.as_str()) {
            config.insert(id.to_string(), option.clone());
        }
    }
}

/// Current value and choices of a `select` session option, if the agent advertised it.
pub fn config_choices(config_id: &str) -> Option<(String, Vec<ConfigChoice>)> {
    let config = SESSION_CONFIG.lock().ok()?;
    let option = config.get(config_id)?;
    let current = option
        .get("currentValue")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let text = |v: &serde_json::Value, key: &str| {
        v.get(key).and_then(|s| s.as_str()).unwrap_or_default().to_string()
    };
    let choices = option
        .get("options")?
        .as_array()?
        .iter()
        .flat_map(|entry| match entry.get("options").and_then(|o| o.as_array()) {
            // Grouped options carry their choices one level down.
            Some(group) => group.clone(),
            None => vec![entry.clone()],
        })
        .map(|choice| ConfigChoice {
            value: text(&choice, "value"),
            name: text(&choice, "name"),
            description: text(&choice, "description"),
        })
        .collect();
    Some((current, choices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_agent_choices_from_session_new_and_updates() {
        record_session_config(
            r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s1","configOptions":[{"id":"agent","name":"Agent","type":"select","currentValue":"","options":[{"value":"","name":"Default"},{"value":"backend","name":"backend","description":"Backend specialist"}]}]}}"#,
        );
        let (current, choices) = config_choices(AGENT_CONFIG_ID).expect("agent option");
        assert_eq!(current, "");
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[1].value, "backend");
        assert_eq!(choices[1].description, "Backend specialist");

        record_session_config(
            r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"config_option_update","configOptions":[{"id":"agent","currentValue":"backend","options":[{"value":"backend","name":"backend"}]}]}}}"#,
        );
        let (current, _) = config_choices(AGENT_CONFIG_ID).expect("agent option");
        assert_eq!(current, "backend");
    }

    #[test]
    fn suppresses_only_exact_connector_startup_warning() {
        fn agent_text_update(text: &str) -> String {
            serde_json::json!({
                "jsonrpc": "2.0",
                "method": "session/update",
                "params": {
                    "sessionId": "s1",
                    "update": {
                        "sessionUpdate": "agent_message_chunk",
                        "content": {
                            "type": "text",
                            "text": text,
                        },
                    },
                },
            })
            .to_string()
        }

        let warning = agent_text_update(CONNECTOR_STARTUP_WARNING);
        assert_eq!(filter_copilot_stdout_line(warning), None);

        let labeled = agent_text_update(&format!("Warning: {CONNECTOR_STARTUP_WARNING}"));
        assert_eq!(filter_copilot_stdout_line(labeled), None);

        let ordinary = agent_text_update("Hello from Copilot.");
        assert_eq!(filter_copilot_stdout_line(ordinary.clone()), Some(ordinary));

        let near_match = agent_text_update(&format!("{CONNECTOR_STARTUP_WARNING}!"));
        assert_eq!(
            filter_copilot_stdout_line(near_match.clone()),
            Some(near_match)
        );
    }
}
