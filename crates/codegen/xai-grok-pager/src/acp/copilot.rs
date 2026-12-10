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
    tokio::spawn(async move {
        loop {
            tokio::select! {
                biased;
                () = writer_cancel.cancelled() => break,
                line = to_agent_rx.recv() => {
                    let Some(line) = line else { break };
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
