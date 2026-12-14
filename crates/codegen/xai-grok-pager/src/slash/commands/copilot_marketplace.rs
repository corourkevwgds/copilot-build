//! `/marketplace`: Copilot plugin marketplaces and plugins. Without arguments it opens the
//! interactive Marketplace tab, which the Copilot bridge serves from `copilot plugin … --json`.
//! With arguments, cb runs `copilot plugin …` in the foreground and returns on Enter.

use crate::app::actions::Action;
use crate::slash::command::{AppCtx, ArgItem, CommandExecCtx, CommandResult, SlashCommand, slash_meta};
use crate::views::extensions_modal::ExtensionsTab;
use xai_grok_telemetry::events::ExtensionsModalTrigger;

pub struct CopilotMarketplaceCommand;

/// Verbs of `copilot plugin` itself; everything else is a `copilot plugin marketplace` verb.
const PLUGIN_VERBS: &[&str] = &["install", "uninstall", "update", "list", "enable", "disable"];

/// Anthropic's official Claude Code plugins. Copilot rejects this repo's whole marketplace.json
/// (it has a source type Copilot does not support), but each plugin installs from its subdirectory.
const CLAUDE_PLUGINS_REPO: &str = "anthropics/claude-plugins-official";

/// `claude:<plugin>` installs that plugin from [`CLAUDE_PLUGINS_REPO`].
fn expand_claude_source(word: String) -> String {
    match word.strip_prefix("claude:") {
        Some(name) if !name.is_empty() => format!("{CLAUDE_PLUGINS_REPO}:plugins/{name}"),
        _ => word,
    }
}

const SUGGESTIONS: &[(&str, &str)] = &[
    ("list", "List configured marketplaces"),
    ("browse awesome-copilot", "Browse plugins in a marketplace"),
    ("install ", "Install a plugin (name@marketplace, owner/repo, or claude:<plugin>)"),
    ("uninstall ", "Uninstall a plugin"),
    ("update", "Update installed plugins"),
    ("add ", "Add a marketplace (owner/repo)"),
    ("remove ", "Remove a marketplace"),
];

/// `copilot` arguments for the typed `/marketplace` arguments.
pub(crate) fn copilot_args(args: &str) -> Result<Vec<String>, String> {
    let words = shlex::split(args.trim()).ok_or_else(|| "Unbalanced quotes".to_string())?;
    let mut argv = vec!["plugin".to_string()];
    match words.first().map(String::as_str) {
        None => argv.extend(["marketplace".to_string(), "list".to_string()]),
        Some("install") => argv.extend(words.into_iter().map(expand_claude_source)),
        Some(verb) if PLUGIN_VERBS.contains(&verb) && verb != "list" => argv.extend(words),
        Some("plugins") => argv.push("list".to_string()),
        Some(_) => {
            argv.push("marketplace".to_string());
            argv.extend(words);
        }
    }
    Ok(argv)
}

impl SlashCommand for CopilotMarketplaceCommand {
    slash_meta! {
        name: "marketplace",
        description: "Browse and install Copilot plugins",
        usage: "/marketplace [list | browse <marketplace> | install <plugin> | plugins | add <repo>] (no arguments: interactive browser)",
        takes_args: true,
    }

    fn suggest_args(&self, _ctx: &AppCtx, _args_query: &str) -> Option<Vec<ArgItem>> {
        Some(
            SUGGESTIONS
                .iter()
                .map(|(insert, description)| ArgItem {
                    display: insert.trim().to_string(),
                    match_text: insert.trim().to_string(),
                    insert_text: (*insert).to_string(),
                    description: (*description).to_string(),
                })
                .collect(),
        )
    }

    fn run(&self, _ctx: &mut CommandExecCtx, args: &str) -> CommandResult {
        if args.trim().is_empty() {
            return CommandResult::Action(Action::OpenExtensionsModal {
                tab: ExtensionsTab::Marketplace,
                trigger: ExtensionsModalTrigger::SlashCommand,
            });
        }
        match copilot_args(args) {
            Ok(argv) => CommandResult::Action(Action::RunCopilotCli(argv)),
            Err(error) => CommandResult::Error(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::copilot_args;

    fn args(s: &str) -> Vec<String> {
        copilot_args(s).expect("valid")
    }

    #[test]
    fn maps_to_copilot_plugin_commands() {
        assert_eq!(args(""), ["plugin", "marketplace", "list"]);
        assert_eq!(args("list"), ["plugin", "marketplace", "list"]);
        assert_eq!(args("browse awesome-copilot"), ["plugin", "marketplace", "browse", "awesome-copilot"]);
        assert_eq!(args("install foo@awesome-copilot"), ["plugin", "install", "foo@awesome-copilot"]);
        assert_eq!(args("plugins"), ["plugin", "list"]);
        assert_eq!(
            args("install claude:commit-commands"),
            ["plugin", "install", "anthropics/claude-plugins-official:plugins/commit-commands"]
        );
        assert!(copilot_args("install \"unterminated").is_err());
    }
}
