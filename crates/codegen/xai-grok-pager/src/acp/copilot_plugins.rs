//! Serves the extensions modal's `x.ai/*` requests from the Copilot CLI.
//!
//! Copilot's ACP server does not implement Grok's extension methods, but its CLI exposes the same
//! data as JSON (`copilot plugin … --json`, `copilot skill list --json`, …). The Copilot bridge
//! answers these requests locally so the modal's tabs work. This module owns the Marketplace tab and
//! request routing; [`super::copilot_extensions`] owns the other tabs.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;
use xai_hooks_plugins_types::{
    ActionOutcome, MarketplaceAction, MarketplaceListResponse, MarketplacePluginEntry,
    MarketplaceScanResult, OutcomeStatus,
};

/// Request parameter that marks a `x.ai/marketplace/list` call as coming from the Marketplace tab.
/// Background callers (session-start catalog and update checks) omit it, so they never start CLI processes.
pub const INTERACTIVE_LIST_PARAM: &str = "cbCopilotCli";

const LIST_METHOD: &str = "_x.ai/marketplace/list";
const ACTION_METHOD: &str = "_x.ai/marketplace/action";
const CLI_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_ERROR_CHARS: usize = 300;

/// An extensions request the bridge answers itself instead of forwarding to Copilot.
#[derive(Debug)]
pub(super) struct LocalRequest {
    id: serde_json::Value,
    kind: RequestKind,
}

#[derive(Debug)]
enum RequestKind {
    List,
    Action(MarketplaceAction),
    Extensions(super::copilot_extensions::Request),
}

impl LocalRequest {
    /// Returns the request when `line` is an extensions request the bridge should answer.
    pub(super) fn parse(line: &str) -> Option<Self> {
        if !line.contains("\"_x.ai/") {
            return None;
        }
        let message: serde_json::Value = serde_json::from_str(line).ok()?;
        let id = message.get("id")?.clone();
        let params = message.get("params")?;
        let kind = match message.get("method")?.as_str()? {
            LIST_METHOD
                if params.get(INTERACTIVE_LIST_PARAM).and_then(|v| v.as_bool()) == Some(true) =>
            {
                RequestKind::List
            }
            ACTION_METHOD => {
                RequestKind::Action(serde_json::from_value(params.get("action")?.clone()).ok()?)
            }
            method => RequestKind::Extensions(super::copilot_extensions::Request::parse(
                method.strip_prefix('_')?,
                params,
            )?),
        };
        Some(Self { id, kind })
    }

    /// Runs the Copilot CLI and returns the JSON-RPC response line.
    pub(super) async fn respond(self, bin: PathBuf) -> String {
        let result = match self.kind {
            RequestKind::List => Ok(serde_json::to_value(list(&bin).await).unwrap_or_default()),
            RequestKind::Action(action) => {
                Ok(serde_json::to_value(run_action(&bin, action).await).unwrap_or_default())
            }
            RequestKind::Extensions(request) => request.respond(&bin).await,
        };
        match result {
            Ok(result) => {
                serde_json::json!({ "jsonrpc": "2.0", "id": self.id, "result": result }).to_string()
            }
            Err(message) => serde_json::json!({
                "jsonrpc": "2.0",
                "id": self.id,
                "error": { "code": -32603, "message": message },
            })
            .to_string(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct CliMarketplace {
    name: String,
}

#[derive(Debug, Deserialize)]
struct CliMarketplacePlugin {
    name: String,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CliInstalledPlugin {
    name: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    marketplace: String,
    #[serde(default)]
    version: Option<String>,
}

async fn list(bin: &Path) -> MarketplaceListResponse {
    let marketplaces =
        match run_json::<Vec<CliMarketplace>>(bin, &["plugin", "marketplace", "list", "--json"])
            .await
        {
            Ok(marketplaces) => marketplaces,
            Err(error) => {
                return MarketplaceListResponse {
                    sources: vec![failed_source("copilot", error)],
                };
            }
        };
    let installed = run_json::<Vec<CliInstalledPlugin>>(bin, &["plugin", "list", "--json"])
        .await
        .unwrap_or_default();

    let browses: Vec<_> = marketplaces
        .into_iter()
        .map(|marketplace| {
            let bin = bin.to_path_buf();
            tokio::spawn(async move {
                let args = [
                    "plugin",
                    "marketplace",
                    "browse",
                    marketplace.name.as_str(),
                    "--json",
                ];
                let plugins = run_json::<Vec<CliMarketplacePlugin>>(&bin, &args).await;
                (marketplace.name, plugins)
            })
        })
        .collect();

    let mut sources = Vec::with_capacity(browses.len());
    for browse in browses {
        let Ok((name, plugins)) = browse.await else {
            continue;
        };
        sources.push(match plugins {
            Ok(plugins) => scan_result(name, plugins, &installed),
            Err(error) => failed_source(&name, error),
        });
    }
    MarketplaceListResponse { sources }
}

fn scan_result(
    marketplace: String,
    plugins: Vec<CliMarketplacePlugin>,
    installed: &[CliInstalledPlugin],
) -> MarketplaceScanResult {
    let plugins = plugins
        .into_iter()
        .map(|plugin| {
            let installed = installed.iter().find(|entry| {
                entry.source == "installed"
                    && entry.name == plugin.name
                    && (entry.marketplace.is_empty() || entry.marketplace == marketplace)
            });
            MarketplacePluginEntry {
                relative_path: plugin.name.clone(),
                name: plugin.name,
                version: None,
                description: plugin.description,
                category: None,
                author: None,
                tags: Vec::new(),
                keywords: Vec::new(),
                domains: Vec::new(),
                homepage: None,
                skill_count: 0,
                has_hooks: false,
                has_agents: false,
                has_mcp: false,
                install_status: if installed.is_some() {
                    "installed"
                } else {
                    "not_installed"
                }
                .to_string(),
                installed_version: installed.and_then(|entry| entry.version.clone()),
                components: None,
                remote_url: None,
                remote_ref: None,
                remote_sha: None,
                remote_subdir: None,
            }
        })
        .collect();
    MarketplaceScanResult {
        source_url_or_path: marketplace.clone(),
        source_name: marketplace,
        source_kind: "git".to_string(),
        plugins,
        error: None,
    }
}

fn failed_source(name: &str, error: String) -> MarketplaceScanResult {
    MarketplaceScanResult {
        source_name: name.to_string(),
        source_kind: "git".to_string(),
        source_url_or_path: name.to_string(),
        plugins: Vec::new(),
        error: Some(error),
    }
}

/// `copilot` arguments and the success message for a marketplace action.
fn action_command(action: MarketplaceAction) -> Result<(Vec<String>, String), String> {
    let arg = |value: String| {
        if value.trim().is_empty() || value.starts_with('-') {
            Err(format!("Invalid name: {value:?}"))
        } else {
            Ok(value)
        }
    };
    let restart = "Start a new session (/new) to use it.";
    let argv = |args: &[&str]| args.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    Ok(match action {
        MarketplaceAction::Refresh { source_url_or_path } => {
            let mut args = argv(&["plugin", "marketplace", "update"]);
            if let Some(source) = source_url_or_path {
                args.push(arg(source)?);
            }
            (args, "Marketplace catalogs updated.".to_string())
        }
        MarketplaceAction::Install {
            source_url_or_path,
            plugin_relative_path,
        } => {
            let plugin = arg(plugin_relative_path)?;
            let source = format!("{plugin}@{}", arg(source_url_or_path)?);
            (
                argv(&["plugin", "install", &source]),
                format!("Installed {plugin}. {restart}"),
            )
        }
        MarketplaceAction::Update {
            plugin_relative_path,
            ..
        } => {
            let plugin = arg(plugin_relative_path)?;
            (
                argv(&["plugin", "update", &plugin]),
                format!("Updated {plugin}. {restart}"),
            )
        }
        MarketplaceAction::Uninstall {
            plugin_relative_path,
            ..
        } => {
            let plugin = arg(plugin_relative_path)?;
            (
                argv(&["plugin", "uninstall", &plugin]),
                format!("Uninstalled {plugin}. Start a new session (/new) to unload it."),
            )
        }
        MarketplaceAction::AddSource { url } => {
            let url = arg(url)?;
            (
                argv(&["plugin", "marketplace", "add", &url]),
                format!("Added marketplace {url}."),
            )
        }
        MarketplaceAction::RemoveSource { source_url_or_path } => {
            let source = arg(source_url_or_path)?;
            (
                argv(&["plugin", "marketplace", "remove", &source]),
                format!("Removed marketplace {source}."),
            )
        }
    })
}

async fn run_action(bin: &Path, action: MarketplaceAction) -> ActionOutcome {
    let outcome = |status, message, requires_restart| ActionOutcome {
        status,
        message,
        requires_reload: false,
        requires_restart,
    };
    let (args, message) = match action_command(action) {
        Ok(command) => command,
        Err(error) => return outcome(OutcomeStatus::ValidationError, error, false),
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(bin, &args).await {
        Ok(_) => {
            let restart = args.first() == Some(&"plugin") && args.get(1) != Some(&"marketplace");
            outcome(OutcomeStatus::Success, message, restart)
        }
        Err(error) => outcome(OutcomeStatus::InternalError, error, false),
    }
}

pub(super) async fn run_json<T: serde::de::DeserializeOwned>(bin: &Path, args: &[&str]) -> Result<T, String> {
    let stdout = run(bin, args).await?;
    serde_json::from_str(&stdout).map_err(|error| {
        tracing::warn!(?args, %error, "unexpected Copilot CLI JSON");
        format!("Unexpected output from `copilot {}`", args.join(" "))
    })
}

/// Runs the Copilot CLI non-interactively and returns stdout, or a short error.
pub(super) async fn run(bin: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = tokio::process::Command::new(bin);
    command
        .args(args)
        .env("COPILOT_TELEMETRY_DISABLED", "true")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[allow(
        clippy::disallowed_methods,
        reason = "the child is awaited here and killed on drop when the timeout fires"
    )]
    let output = tokio::time::timeout(CLI_TIMEOUT, command.output()).await;
    let output = match output {
        Ok(Ok(output)) => output,
        Ok(Err(error)) => return Err(format!("Couldn't run the Copilot CLI: {error}")),
        Err(_) => return Err(format!("`copilot {}` timed out", args.join(" "))),
    };
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(error_summary(&stderr)
            .or_else(|| error_summary(&stdout))
            .unwrap_or_else(|| format!("`copilot {}` failed ({})", args.join(" "), output.status)))
    }
}

/// Last non-empty output line, without control characters and limited in length.
fn error_summary(output: &str) -> Option<String> {
    let line = output
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())?;
    let clean: String = strip_ansi(line)
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.chars().take(MAX_ERROR_CHARS).collect())
}

fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, params: serde_json::Value) -> String {
        serde_json::json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params})
            .to_string()
    }

    #[test]
    fn intercepts_only_interactive_list_and_marketplace_actions() {
        let interactive = request(
            LIST_METHOD,
            serde_json::json!({"sessionId": "s", INTERACTIVE_LIST_PARAM: true}),
        );
        assert!(matches!(
            LocalRequest::parse(&interactive),
            Some(LocalRequest {
                kind: RequestKind::List,
                ..
            })
        ));

        let background = request(LIST_METHOD, serde_json::json!({"sessionId": "s"}));
        assert!(LocalRequest::parse(&background).is_none());

        let install = request(
            ACTION_METHOD,
            serde_json::json!({"sessionId": "s", "action": {"type": "install", "source_url_or_path": "awesome-copilot", "plugin_relative_path": "ui5"}}),
        );
        assert!(matches!(
            LocalRequest::parse(&install),
            Some(LocalRequest {
                kind: RequestKind::Action(MarketplaceAction::Install { .. }),
                ..
            })
        ));

        let plugins = request("_x.ai/plugins/list", serde_json::json!({"sessionId": "s"}));
        assert!(matches!(
            LocalRequest::parse(&plugins),
            Some(LocalRequest { kind: RequestKind::Extensions(_), .. })
        ));

        let unserved = request("_x.ai/billing", serde_json::json!({"sessionId": "s"}));
        assert!(LocalRequest::parse(&unserved).is_none());
    }

    #[test]
    fn maps_actions_to_copilot_plugin_commands() {
        let (args, _) = action_command(MarketplaceAction::Install {
            source_url_or_path: "awesome-copilot".into(),
            plugin_relative_path: "ui5".into(),
        })
        .expect("install");
        assert_eq!(args, ["plugin", "install", "ui5@awesome-copilot"]);

        let (args, _) = action_command(MarketplaceAction::Uninstall {
            source_url_or_path: "awesome-copilot".into(),
            plugin_relative_path: "ui5".into(),
        })
        .expect("uninstall");
        assert_eq!(args, ["plugin", "uninstall", "ui5"]);

        assert!(
            action_command(MarketplaceAction::AddSource {
                url: "--force".into()
            })
            .is_err(),
            "option-like names are rejected"
        );
    }

    #[test]
    fn marks_plugins_installed_from_their_marketplace() {
        let plugins = vec![
            CliMarketplacePlugin {
                name: "ui5".into(),
                description: Some("UI5".into()),
            },
            CliMarketplacePlugin {
                name: "winui".into(),
                description: None,
            },
        ];
        let installed = vec![
            CliInstalledPlugin {
                name: "ui5".into(),
                source: "installed".into(),
                marketplace: "awesome-copilot".into(),
                version: Some("1.2.0".into()),
            },
            CliInstalledPlugin {
                name: "winui".into(),
                source: "installed".into(),
                marketplace: "other".into(),
                version: None,
            },
        ];
        let result = scan_result("awesome-copilot".into(), plugins, &installed);
        assert_eq!(result.plugins[0].install_status, "installed");
        assert_eq!(
            result.plugins[0].installed_version.as_deref(),
            Some("1.2.0")
        );
        assert_eq!(result.plugins[1].install_status, "not_installed");
    }

    #[test]
    fn summarizes_cli_errors() {
        assert_eq!(
            error_summary("\n\u{1b}[31mError: plugin not found\u{1b}[0m\n\n").as_deref(),
            Some("Error: plugin not found")
        );
        assert_eq!(error_summary("  \n"), None);
    }
}
