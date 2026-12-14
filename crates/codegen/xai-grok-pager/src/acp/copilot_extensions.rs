//! Serves the extensions modal's Plugins, Skills, MCP Servers, Hooks, and Workflows tabs from
//! the Copilot CLI and Copilot's hook files.
//!
//! Changes made here are saved to Copilot's configuration and apply to sessions started afterwards.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use xai_hooks_plugins_types::{
    ActionOutcome, HookEvent, HookHandlerType, HookInfo, HookStatus, HooksAction,
    HooksListResponse, McpStatus, OutcomeStatus, PluginInfo, PluginOrigin, PluginScope,
    PluginsAction, PluginsListResponse,
};

use super::copilot_plugins::{run, run_json};

const NEXT_SESSION: &str = "Start a new session (/new) to apply it.";

/// A request for one of the non-marketplace tabs.
#[derive(Debug)]
pub(super) enum Request {
    PluginsList,
    PluginsAction(PluginsAction),
    SkillsList,
    SkillsToggle { name: String, enabled: bool },
    SkillsRefreshBaseline,
    McpList,
    McpToggle { server_name: String, enabled: bool },
    McpToggleTool,
    McpDelete { server_name: String },
    HooksList,
    HooksAction(HooksAction),
    WorkflowsList,
}

impl Request {
    /// The request for `method` (without its `_` wire prefix), when the bridge answers it.
    pub(super) fn parse(method: &str, params: &serde_json::Value) -> Option<Self> {
        let text = |key: &str| params.get(key).and_then(|v| v.as_str()).map(str::to_string);
        let flag = |key: &str| params.get(key).and_then(|v| v.as_bool());
        let action = || params.get("action").cloned();
        Some(match method {
            "x.ai/plugins/list" => Self::PluginsList,
            "x.ai/plugins/action" => Self::PluginsAction(serde_json::from_value(action()?).ok()?),
            "x.ai/skills/list" => Self::SkillsList,
            "x.ai/skills/toggle" => Self::SkillsToggle {
                name: text("name")?,
                enabled: flag("enabled")?,
            },
            "x.ai/skills/refresh-baseline" => Self::SkillsRefreshBaseline,
            "x.ai/mcp/list" => Self::McpList,
            "x.ai/mcp/toggle" => Self::McpToggle {
                server_name: text("server_name")?,
                enabled: flag("enabled")?,
            },
            "x.ai/mcp/toggle_tool" => Self::McpToggleTool,
            "x.ai/mcp/delete" => Self::McpDelete {
                server_name: text("server_name")?,
            },
            "x.ai/hooks/list" => Self::HooksList,
            "x.ai/hooks/action" => Self::HooksAction(serde_json::from_value(action()?).ok()?),
            "x.ai/workflows/list" => Self::WorkflowsList,
            _ => return None,
        })
    }

    /// The JSON-RPC `result` for the request, or the error message.
    pub(super) async fn respond(self, bin: &Path) -> Result<serde_json::Value, String> {
        match self {
            Self::PluginsList => Ok(json(&plugins_list(bin).await?)),
            Self::PluginsAction(action) => Ok(json(&plugins_action(bin, action).await)),
            Self::SkillsList => skills_list(bin).await,
            Self::SkillsToggle { name, enabled } => {
                let verb = if enabled { "enable" } else { "disable" };
                run(bin, &["skill", verb, cli_arg(&name)?]).await?;
                skills_list(bin).await
            }
            Self::SkillsRefreshBaseline => Ok(serde_json::json!({})),
            Self::McpList => mcp_list(bin).await,
            Self::McpToggle {
                server_name,
                enabled,
            } => {
                let verb = if enabled { "enable" } else { "disable" };
                run(bin, &["mcp", verb, cli_arg(&server_name)?]).await?;
                Ok(serde_json::json!({}))
            }
            Self::McpToggleTool => Err(
                "Copilot can't turn off single MCP tools. Disable the whole server instead.".into(),
            ),
            Self::McpDelete { server_name } => {
                run(bin, &["mcp", "remove", cli_arg(&server_name)?]).await?;
                Ok(serde_json::json!({}))
            }
            Self::HooksList => Ok(json(&hooks_list(&copilot_home()?, &workspace_root()))),
            Self::HooksAction(action) => Ok(json(&hooks_action(action))),
            Self::WorkflowsList => Ok(serde_json::json!({ "workflows": [] })),
        }
    }
}

fn json<T: serde::Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or_default()
}

/// A name passed to the CLI as one argument; names that look like options are refused.
fn cli_arg(value: &str) -> Result<&str, String> {
    if value.trim().is_empty() || value.starts_with('-') {
        Err(format!("Invalid name: {value:?}"))
    } else {
        Ok(value)
    }
}

fn outcome(
    status: OutcomeStatus,
    message: impl Into<String>,
    requires_restart: bool,
) -> ActionOutcome {
    ActionOutcome {
        status,
        message: message.into(),
        requires_reload: false,
        requires_restart,
    }
}

// ---------------------------------------------------------------------------
// Plugins
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct CliPlugin {
    name: String,
    #[serde(default = "enabled_by_default")]
    enabled: bool,
    #[serde(default)]
    source: String,
    #[serde(default)]
    marketplace: String,
    #[serde(default)]
    version: Option<String>,
}

fn enabled_by_default() -> bool {
    true
}

async fn plugins_list(bin: &Path) -> Result<PluginsListResponse, String> {
    let plugins: Vec<CliPlugin> = run_json(bin, &["plugin", "list", "--json"]).await?;
    Ok(PluginsListResponse {
        plugins: plugins.into_iter().map(plugin_info).collect(),
    })
}

const BUILTIN_PLUGINS_GROUP: &str = "Built into Copilot";

fn plugin_info(plugin: CliPlugin) -> PluginInfo {
    let marketplace = (!plugin.marketplace.is_empty()).then_some(plugin.marketplace);
    let builtin = plugin.source == "builtin";
    PluginInfo {
        // The id is what actions receive; Copilot accepts `name@marketplace` for marketplace installs.
        id: match &marketplace {
            Some(marketplace) => format!("{}@{marketplace}", plugin.name),
            None => plugin.name.clone(),
        },
        name: plugin.name,
        root: String::new(),
        scope: PluginScope::User,
        trusted: true,
        enabled: plugin.enabled,
        version: plugin.version,
        description: None,
        skill_count: 0,
        skill_names: Vec::new(),
        agent_count: 0,
        agent_names: Vec::new(),
        hook_status: HookStatus::None,
        hook_count: 0,
        mcp_server_count: 0,
        mcp_status: McpStatus::None,
        marketplace_source: marketplace,
        // The Plugins tab groups by marketplace; built-ins get their own group.
        origin: builtin.then(|| PluginOrigin::MarketplaceInstall {
            source_name: Some(BUILTIN_PLUGINS_GROUP.to_string()),
            git_url: None,
        }),
        conflict: None,
    }
}

async fn plugins_action(bin: &Path, action: PluginsAction) -> ActionOutcome {
    let (args, message): (Vec<String>, String) = match action {
        PluginsAction::Reload => {
            return outcome(
                OutcomeStatus::Success,
                format!("Copilot loads plugins when a session starts. {NEXT_SESSION}"),
                true,
            );
        }
        PluginsAction::Install { source } => (
            vec!["plugin".into(), "install".into(), source.clone()],
            format!("Installed {source}. {NEXT_SESSION}"),
        ),
        PluginsAction::Uninstall { plugin_id, .. } => (
            vec!["plugin".into(), "uninstall".into(), plugin_id.clone()],
            format!("Uninstalled {plugin_id}. {NEXT_SESSION}"),
        ),
        PluginsAction::Update {
            plugin_id: Some(plugin_id),
        } => (
            vec!["plugin".into(), "update".into(), plugin_id.clone()],
            format!("Updated {plugin_id}. {NEXT_SESSION}"),
        ),
        PluginsAction::Update { plugin_id: None } => (
            vec!["plugin".into(), "update".into(), "--all".into()],
            format!("Updated all plugins. {NEXT_SESSION}"),
        ),
        PluginsAction::Enable { plugin_id } => (
            vec!["plugin".into(), "enable".into(), plugin_id.clone()],
            format!("Enabled {plugin_id}. {NEXT_SESSION}"),
        ),
        PluginsAction::Disable { plugin_id } => (
            vec!["plugin".into(), "disable".into(), plugin_id.clone()],
            format!("Disabled {plugin_id}. {NEXT_SESSION}"),
        ),
        PluginsAction::Add { .. } | PluginsAction::Remove { .. } => {
            return outcome(
                OutcomeStatus::Unsupported,
                "Copilot has no plugin folders to add. Install a plugin from the Marketplace tab, \
                 or start Copilot with --plugin-dir to try a local one.",
                false,
            );
        }
    };
    if let Some(name) = args.get(2)
        && let Err(error) = cli_arg(name)
    {
        return outcome(OutcomeStatus::ValidationError, error, false);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(bin, &args).await {
        Ok(_) => outcome(OutcomeStatus::Success, message, true),
        Err(error) => outcome(OutcomeStatus::InternalError, error, false),
    }
}

// ---------------------------------------------------------------------------
// Skills
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct CliSkill {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    path: String,
    #[serde(default = "enabled_by_default")]
    enabled: bool,
}

/// `x.ai/skills/list` result: the Skills tab's `SkillsListResponse` wire shape.
async fn skills_list(bin: &Path) -> Result<serde_json::Value, String> {
    let skills: Vec<CliSkill> = run_json(bin, &["skill", "list", "--json"]).await?;
    Ok(skills_response(skills))
}

fn skills_response(skills: Vec<CliSkill>) -> serde_json::Value {
    let skills: Vec<_> = skills
        .into_iter()
        .map(|skill| {
            serde_json::json!({
                "name": skill.name,
                "description": skill.description,
                "hasUserSpecifiedDescription": true,
                "path": skill.path,
                "scope": skill_scope(&skill.source),
                "enabled": skill.enabled,
            })
        })
        .collect();
    serde_json::json!({ "skills": skills })
}

/// Maps Copilot's skill source (`personal-copilot`, `project-github`, `builtin`, …) to a Skills tab scope.
fn skill_scope(source: &str) -> &'static str {
    if source.starts_with("project") || source.starts_with("repo") {
        "repo"
    } else if source == "builtin" {
        "bundled"
    } else if source.starts_with("plugin") {
        "plugin"
    } else {
        "user"
    }
}

// ---------------------------------------------------------------------------
// MCP servers
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CliMcpList {
    #[serde(default)]
    mcp_servers: serde_json::Map<String, serde_json::Value>,
}

/// `x.ai/mcp/list` result. Copilot reports configuration, not live connection state, so an enabled
/// server shows as ready.
async fn mcp_list(bin: &Path) -> Result<serde_json::Value, String> {
    let list: CliMcpList = run_json(bin, &["mcp", "list", "--json"]).await?;
    Ok(mcp_response(list))
}

fn mcp_response(list: CliMcpList) -> serde_json::Value {
    let servers: Vec<_> = list
        .mcp_servers
        .into_iter()
        .map(|(name, server)| {
            let text = |key: &str| server.get(key).and_then(|v| v.as_str());
            let enabled = server
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let source_label = match text("sourcePlugin") {
                Some(plugin) => format!("plugin: {plugin}"),
                None => text("source").unwrap_or("user").to_string(),
            };
            serde_json::json!({
                "name": name,
                "source": "local",
                "sourceLabel": source_label,
                "type": text("type").unwrap_or("stdio"),
                "session": {
                    "enabled": enabled,
                    "status": enabled.then_some("ready"),
                },
            })
        })
        .collect();
    serde_json::json!({ "servers": servers })
}

// ---------------------------------------------------------------------------
// Hooks
// ---------------------------------------------------------------------------

/// `$COPILOT_HOME`, or `~/.copilot`.
fn copilot_home() -> Result<PathBuf, String> {
    if let Some(home) = std::env::var_os("COPILOT_HOME").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(home));
    }
    xai_dirs::home_dir()
        .map(|home| home.join(".copilot"))
        .ok_or_else(|| "Couldn't find your home folder".to_string())
}

/// The repository root for the working directory (its nearest `.git` ancestor), else the working directory.
fn workspace_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    cwd.ancestors()
        .find(|dir| dir.join(".git").exists())
        .map_or_else(|| cwd.clone(), Path::to_path_buf)
}

/// Hooks from Copilot's hook files (`~/.copilot/hooks/*.json`, `.github/hooks/*.json`) and the
/// `hooks` key of its settings files. Read-only: Copilot has no command to change hooks.
fn hooks_list(copilot_home: &Path, workspace: &Path) -> HooksListResponse {
    let mut hooks = Vec::new();
    let mut load_errors = Vec::new();
    let user_settings = copilot_home.join("settings.json");
    let all_disabled = read_json(&user_settings)
        .ok()
        .and_then(|settings| settings.get("disableAllHooks").and_then(|v| v.as_bool()))
        .unwrap_or(false);

    let mut sources: Vec<PathBuf> = Vec::new();
    for dir in [
        copilot_home.join("hooks"),
        workspace.join(".github").join("hooks"),
    ] {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        files.sort();
        sources.extend(files);
    }
    sources.extend([
        user_settings,
        workspace
            .join(".github")
            .join("copilot")
            .join("settings.json"),
        workspace.join(".claude").join("settings.json"),
    ]);

    for path in sources {
        if !path.is_file() {
            continue;
        }
        match read_json(&path) {
            Ok(document) => {
                if let Some(events) = document.get("hooks").and_then(|v| v.as_object()) {
                    collect_hooks(&path, events, all_disabled, &mut hooks);
                }
            }
            Err(error) => load_errors.push(format!("{}: {error}", path.display())),
        }
    }
    HooksListResponse {
        hooks,
        project_trusted: true,
        load_errors,
    }
}

fn read_json(path: &Path) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn collect_hooks(
    path: &Path,
    events: &serde_json::Map<String, serde_json::Value>,
    disabled: bool,
    hooks: &mut Vec<HookInfo>,
) {
    let file = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    let source_dir = path
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    for (event_name, entries) in events {
        let Some(entries) = entries.as_array() else {
            continue;
        };
        let mut index = 0;
        for entry in entries {
            // Claude Code nests handlers under a matcher group: `{ "matcher": …, "hooks": [ … ] }`.
            let handlers = match entry.get("hooks").and_then(|v| v.as_array()) {
                Some(nested) => nested.iter().collect::<Vec<_>>(),
                None => vec![entry],
            };
            let group_matcher = entry.get("matcher").and_then(|v| v.as_str());
            for handler in handlers {
                let text = |key: &str| {
                    handler
                        .get(key)
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                };
                let url = text("url");
                let command = text("command")
                    .or_else(|| text(if cfg!(windows) { "powershell" } else { "bash" }))
                    .or_else(|| text("bash"));
                let timeout_secs = handler
                    .get("timeoutSec")
                    .or_else(|| handler.get("timeout"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(30);
                hooks.push(HookInfo {
                    name: format!("{file}:{event_name}[{index}]"),
                    event: hook_event(event_name),
                    handler_type: if url.is_some() && command.is_none() {
                        HookHandlerType::Http
                    } else {
                        HookHandlerType::Command
                    },
                    matcher: text("matcher").or_else(|| group_matcher.map(str::to_string)),
                    command,
                    url,
                    timeout_ms: timeout_secs.saturating_mul(1000),
                    source_dir: source_dir.clone(),
                    disabled,
                    pinned: false,
                    removable: false,
                });
                index += 1;
            }
        }
    }
}

/// Maps Copilot (`userPromptSubmitted`, `agentStop`) and Claude Code (`PreToolUse`) event names.
fn hook_event(name: &str) -> HookEvent {
    match name.to_ascii_lowercase().replace(['_', '-'], "").as_str() {
        "sessionstart" => HookEvent::SessionStart,
        "sessionend" => HookEvent::SessionEnd,
        "userpromptsubmitted" | "userpromptsubmit" => HookEvent::UserPromptSubmit,
        "pretooluse" => HookEvent::PreToolUse,
        "posttooluse" => HookEvent::PostToolUse,
        "posttoolusefailure" => HookEvent::PostToolUseFailure,
        "permissiondenied" => HookEvent::PermissionDenied,
        "agentstop" | "stop" => HookEvent::Stop,
        "erroroccurred" | "stopfailure" => HookEvent::StopFailure,
        "subagentstart" => HookEvent::SubagentStart,
        "subagentstop" => HookEvent::SubagentStop,
        "precompact" => HookEvent::PreCompact,
        "postcompact" => HookEvent::PostCompact,
        "notification" => HookEvent::Notification,
        _ => HookEvent::Unknown,
    }
}

fn hooks_action(action: HooksAction) -> ActionOutcome {
    match action {
        HooksAction::Reload => outcome(
            OutcomeStatus::Success,
            format!("Copilot loads hooks when a session starts. {NEXT_SESSION}"),
            true,
        ),
        _ => outcome(
            OutcomeStatus::Unsupported,
            "Edit hook files in ~/.copilot/hooks or .github/hooks to change Copilot hooks.",
            false,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_tab_methods_it_serves() {
        let params = serde_json::json!({"server_name": "rea", "enabled": false, "name": "lint"});
        assert!(matches!(
            Request::parse("x.ai/mcp/toggle", &params),
            Some(Request::McpToggle { enabled: false, .. })
        ));
        assert!(matches!(
            Request::parse("x.ai/skills/toggle", &params),
            Some(Request::SkillsToggle { .. })
        ));
        assert!(matches!(
            Request::parse(
                "x.ai/plugins/action",
                &serde_json::json!({"action": {"type": "disable", "plugin_id": "ui5@awesome-copilot"}})
            ),
            Some(Request::PluginsAction(PluginsAction::Disable { .. }))
        ));
        assert!(Request::parse("x.ai/billing", &params).is_none());
        assert!(Request::parse("x.ai/mcp/upsert", &params).is_none());
    }

    #[test]
    fn plugins_use_marketplace_qualified_ids_and_round_trip() {
        let plugins: Vec<CliPlugin> = serde_json::from_str(
            r#"[{"name":"ui5","enabled":false,"source":"installed","marketplace":"awesome-copilot","version":"1.0.2"},
                {"name":"browser-use","enabled":true,"source":"builtin","marketplace":""}]"#,
        )
        .unwrap();
        let response = PluginsListResponse {
            plugins: plugins.into_iter().map(plugin_info).collect(),
        };
        let wire: PluginsListResponse =
            serde_json::from_value(serde_json::to_value(&response).unwrap()).unwrap();
        assert_eq!(wire.plugins[0].id, "ui5@awesome-copilot");
        assert!(!wire.plugins[0].enabled);
        assert_eq!(wire.plugins[1].id, "browser-use");
        assert!(matches!(
            &wire.plugins[1].origin,
            Some(PluginOrigin::MarketplaceInstall { source_name: Some(group), .. }) if group == BUILTIN_PLUGINS_GROUP
        ));
    }

    #[test]
    fn skills_parse_as_the_skills_tab_listing() {
        let skills: Vec<CliSkill> = serde_json::from_str(
            r#"[{"name":"lint","description":"Lint","source":"personal-copilot","path":"/s/lint","enabled":false},
                {"name":"media","description":"Media","source":"builtin","path":"/b/media","enabled":true}]"#,
        )
        .unwrap();
        let raw = skills_response(skills).to_string();
        let listing = crate::acp::skills_listing::parse_reply(&raw).expect("parses");
        assert_eq!(listing.skills.len(), 2);
        assert!(!listing.skills[0].enabled);
        assert_eq!(
            serde_json::to_value(listing.skills[1].scope).unwrap(),
            "bundled"
        );
    }

    #[test]
    fn mcp_servers_convert_with_plugin_sections() {
        let list: CliMcpList = serde_json::from_str(
            r#"{"mcpServers":{"rea":{"source":"user","enabled":true},
                "computer-use":{"source":"builtin","sourcePlugin":"computer-use","enabled":false}}}"#,
        )
        .unwrap();
        let wire: crate::views::mcps_modal::McpsListResponse =
            serde_json::from_value(mcp_response(list)).unwrap();
        let servers = crate::views::mcps_modal::convert_list_response(wire);
        let rea = servers.iter().find(|s| s.name == "rea").unwrap();
        assert!(rea.enabled);
        assert_eq!(
            rea.status,
            crate::views::mcps_modal::McpServerDisplayStatus::Ready
        );
        let computer = servers.iter().find(|s| s.name == "computer-use").unwrap();
        assert!(!computer.enabled);
        assert_eq!(computer.plugin_name.as_deref(), Some("computer-use"));
    }

    #[test]
    fn hooks_are_read_from_copilot_and_claude_formats() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("copilot");
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(home.join("hooks")).unwrap();
        std::fs::create_dir_all(repo.join(".claude")).unwrap();
        std::fs::write(
            home.join("hooks").join("safety.json"),
            r#"{"version":1,"hooks":{"preToolUse":[{"type":"command","bash":"./check.sh","matcher":"bash","timeoutSec":5}]}}"#,
        )
        .unwrap();
        std::fs::write(
            repo.join(".claude").join("settings.json"),
            r#"{"hooks":{"Stop":[{"matcher":"","hooks":[{"type":"command","command":"say done"}]}]}}"#,
        )
        .unwrap();
        std::fs::write(home.join("hooks").join("broken.json"), "{").unwrap();

        let response = hooks_list(&home, &repo);
        let wire: HooksListResponse =
            serde_json::from_value(serde_json::to_value(&response).unwrap()).unwrap();
        assert_eq!(wire.hooks.len(), 2);
        assert_eq!(wire.hooks[0].event, HookEvent::PreToolUse);
        assert_eq!(wire.hooks[0].command.as_deref(), Some("./check.sh"));
        assert_eq!(wire.hooks[0].timeout_ms, 5000);
        assert_eq!(wire.hooks[1].event, HookEvent::Stop);
        assert_eq!(wire.hooks[1].command.as_deref(), Some("say done"));
        assert_eq!(wire.load_errors.len(), 1);
    }
}
