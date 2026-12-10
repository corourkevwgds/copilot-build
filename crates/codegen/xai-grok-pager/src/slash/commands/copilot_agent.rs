//! `/agent` (aliases `/agents`, `/personas`, `/config-agents`): switch the session to one of
//! Copilot's custom agents, read from the agent's `agent` session option.

use crate::acp::copilot::{AGENT_CONFIG_ID, ConfigChoice, config_choices};
use crate::app::actions::Action;
use crate::slash::command::{
    AppCtx, ArgItem, CommandExecCtx, CommandResult, SlashCommand, slash_meta,
};

pub struct CopilotAgentCommand;

fn choice_label(choice: &ConfigChoice) -> &str {
    if choice.value.is_empty() {
        "default"
    } else if choice.name.is_empty() {
        &choice.value
    } else {
        &choice.name
    }
}

fn arg_items(current: &str, choices: &[ConfigChoice]) -> Vec<ArgItem> {
    choices
        .iter()
        .map(|choice| {
            let label = choice_label(choice);
            let mut description = choice.description.clone();
            if choice.value == current {
                description = format!("{description} (active)").trim().to_string();
            }
            ArgItem {
                display: label.to_string(),
                match_text: label.to_string(),
                insert_text: label.to_string(),
                description,
            }
        })
        .collect()
}

/// Resolve typed text to a choice by value or display name (case-insensitive).
fn resolve<'a>(choices: &'a [ConfigChoice], typed: &str) -> Option<&'a ConfigChoice> {
    let typed = typed.trim();
    choices.iter().find(|choice| {
        choice.value.eq_ignore_ascii_case(typed) || choice_label(choice).eq_ignore_ascii_case(typed)
    })
}

impl SlashCommand for CopilotAgentCommand {
    slash_meta! {
        name: "agent",
        aliases: ["agents", "personas", "config-agents"],
        description: "Switch to a Copilot custom agent",
        usage: "/agent <name>",
        takes_args: true,
        session_scoped: true,
    }

    fn suggest_args(&self, _ctx: &AppCtx, _args_query: &str) -> Option<Vec<ArgItem>> {
        let (current, choices) = config_choices(AGENT_CONFIG_ID)?;
        (!choices.is_empty()).then(|| arg_items(&current, &choices))
    }

    fn run(&self, _ctx: &mut CommandExecCtx, args: &str) -> CommandResult {
        let Some((current, choices)) = config_choices(AGENT_CONFIG_ID) else {
            return CommandResult::Error(
                "No custom agents available. Add them under .github/agents or ~/.copilot/agents."
                    .to_string(),
            );
        };
        if args.trim().is_empty() {
            let active = choices
                .iter()
                .find(|c| c.value == current)
                .map_or("default", choice_label);
            let names: Vec<&str> = choices.iter().map(choice_label).collect();
            return CommandResult::Error(format!(
                "Active agent: {active}. Available: {}",
                names.join(", ")
            ));
        }
        match resolve(&choices, args) {
            Some(choice) => CommandResult::Action(Action::SetSessionConfigOption {
                config_id: AGENT_CONFIG_ID.to_string(),
                value: choice.value.clone(),
                label: format!("Agent: {}", choice_label(choice)),
            }),
            None => CommandResult::Error(format!("Unknown agent: {}", args.trim())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices() -> Vec<ConfigChoice> {
        vec![
            ConfigChoice {
                value: String::new(),
                name: String::new(),
                description: String::new(),
            },
            ConfigChoice {
                value: "backend".into(),
                name: "Backend".into(),
                description: "APIs".into(),
            },
        ]
    }

    #[test]
    fn resolves_by_value_or_name_and_default() {
        let choices = choices();
        assert_eq!(resolve(&choices, "BACKEND").map(|c| c.value.as_str()), Some("backend"));
        assert_eq!(resolve(&choices, "default").map(|c| c.value.as_str()), Some(""));
        assert!(resolve(&choices, "nope").is_none());
    }

    #[test]
    fn marks_the_active_agent() {
        let items = arg_items("backend", &choices());
        assert_eq!(items[0].display, "default");
        assert_eq!(items[1].description, "APIs (active)");
    }
}
