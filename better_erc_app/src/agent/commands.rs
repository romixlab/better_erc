//! What an agent can ask the app for: one typed list. The doc comment of each command and argument is what the agent
//! reads about it, and what the skills can quote.

use crate::pages::Page;
use better_erc::checks::Severity;
use schemars::{JsonSchema, SchemaGenerator, generate::SchemaSettings};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::fmt;

/// The commands that change what the app shows; the others only read
const ACTS: [&str; 4] = ["select", "show_page", "set_scope", "set_state"];

/// A command with its arguments.
///
/// None changes a design, a project file, a waiver or a review.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub(crate) enum Command {
    /// The open projects: name, path, load state, generation, the state of the product now, its switches and its named states. `is_yours` marks the
    /// project this agent was started for; the other commands take it when no project is named. The generation grows each
    /// time the app has read the files again.
    Projects {},
    /// What the person has selected in the app, and the scope of its views.
    Selection {},
    /// The findings of the checks on a project and the boards linked to it, worst first, each with its message, fix and
    /// items. A finding with a cause follows from another one: fix that one first.
    Findings {
        /// A project by its name; without it, yours
        #[serde(default)]
        project: Option<String>,
        /// Only these check ids or categories, such as `I2C-3` or `I2C`
        #[serde(default)]
        checks: Vec<String>,
        /// Only these severities
        #[serde(default)]
        severities: Vec<Level>,
        /// Only findings about this item, as other commands name it in `item`
        #[serde(default)]
        item: Option<String>,
        /// Only findings with this text in the message, the check or an item's name
        #[serde(default)]
        text: String,
        /// The waived findings too
        #[serde(default)]
        waived: bool,
        /// Also what the linked boards have by themselves, whatever they are linked to
        #[serde(default)]
        linked_own: bool,
        /// Leave out this many: the `next` of the answer before
        #[serde(default)]
        skip: usize,
    },
    /// The parts of a project and the boards linked to it: value, class, part number, footprint, sheet, rails, supply and
    /// counts of findings.
    Parts {
        /// A project by its name; without it, yours
        #[serde(default)]
        project: Option<String>,
        /// Only parts with this text in the designator, value, class, part number or footprint
        #[serde(default)]
        text: String,
        /// Leave out this many: the `next` of the answer before
        #[serde(default)]
        skip: usize,
    },
    /// One part with its fields and pins, and the net of each pin.
    Part {
        /// The part, as `parts` names it in `item`
        item: String,
    },
    /// The nets of a project and the boards linked to it: class, voltage with its source, supply and number of pins.
    Nets {
        /// A project by its name; without it, yours
        #[serde(default)]
        project: Option<String>,
        /// Only nets with this text in the name or class
        #[serde(default)]
        text: String,
        /// Leave out this many: the `next` of the answer before
        #[serde(default)]
        skip: usize,
    },
    /// One net with every pin on it.
    Net {
        /// The net, as `nets` names it in `item`
        item: String,
    },
    /// The power tree of a project and the boards linked to it, in the state now: one kind of rows at a time.
    Power {
        /// A project by its name; without it, yours
        #[serde(default)]
        project: Option<String>,
        /// Which rows
        #[serde(default)]
        rows: PowerRows,
        /// Leave out this many: the `next` of the answer before
        #[serde(default)]
        skip: usize,
    },
    /// What the circuits do in figures with tolerances and sources. Without a name: the calculations there are, with how
    /// many circuits each found. An unknown figure says what it lacks.
    Calculations {
        /// A project by its name; without it, yours
        #[serde(default)]
        project: Option<String>,
        /// The calculation to show, such as `divider`
        #[serde(default)]
        name: Option<String>,
        /// Leave out this many: the `next` of the answer before
        #[serde(default)]
        skip: usize,
    },
    /// Selects items in the app, in place of what is selected: every view shows them and the inspector has their details.
    /// An empty list clears the selection.
    Select {
        /// The items, as other commands name them in `item`
        items: Vec<String>,
    },
    /// Shows a page of the app. The page `agent` has this agent's own terminal.
    ShowPage { page: Page },
    /// Sets which boards the app's views show.
    SetScope {
        boards: Boards,
        /// A project by its name; without it, yours. Unused for `all`.
        #[serde(default)]
        project: Option<String>,
    },
    /// Shows a project in a named state, or with the switches given changed and the others in their usual position. Without
    /// both, All on. The findings do not change: the checks run in Off, All on and the project's named states only, and
    /// each finding says the states it was found in.
    SetState {
        /// A project by its name; without it, yours
        #[serde(default)]
        project: Option<String>,
        /// A named state, as `projects` lists it. Not together with `switches`.
        #[serde(default)]
        state: Option<String>,
        /// The switches to change, by their keys as `projects` lists them, such as `source:J1`: a board is detached, a source
        /// absent, a supply off
        #[serde(default)]
        switches: Vec<String>,
    },
}

/// How bad a finding is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Level {
    Error,
    Warning,
    Suggestion,
    Info,
}

impl From<Level> for Severity {
    fn from(level: Level) -> Severity {
        match level {
            Level::Error => Severity::Error,
            Level::Warning => Severity::Warning,
            Level::Suggestion => Severity::Suggestion,
            Level::Info => Severity::Info,
        }
    }
}

/// Rows of the power tree
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PowerRows {
    /// The nets that carry a supply: voltage, whether each is on, what switches it off and its loads
    #[default]
    Rails,
    /// Where power enters: connectors and batteries
    Sources,
    /// The parts that make one rail from another
    Converters,
    /// What brings one net up from another: converters, switches, diodes and passive links
    Feeds,
    /// The boards, sources and supplies to switch: whether each is changed now, and what it takes down
    Switches,
}

/// Which boards the views show
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Boards {
    /// Those of every open project
    All,
    /// The project's own
    Own,
    /// The project's own and those linked to them
    Linked,
}

/// A command as an agent reads about it
#[derive(Clone, Debug, PartialEq)]
pub struct CommandInfo {
    pub name: String,
    pub description: String,
    /// The JSON schema of its arguments
    pub arguments: Value,
    /// Whether it changes what the app shows
    pub acts: bool,
}

/// Every command, in the order of the list
pub fn commands() -> Vec<CommandInfo> {
    // One schema for each command, with nothing to look up elsewhere
    let settings = SchemaSettings::draft2020_12().with(|s| s.inline_subschemas = true);
    let schema = SchemaGenerator::new(settings).into_root_schema_for::<Command>();
    let variants = schema.get("oneOf").and_then(Value::as_array);
    variants.into_iter().flatten().filter_map(info).collect()
}

fn info(variant: &Value) -> Option<CommandInfo> {
    let name = variant.pointer("/properties/name/const")?.as_str()?;
    Some(CommandInfo {
        name: name.to_owned(),
        // The lines of a doc comment are one paragraph
        description: variant.get("description")?.as_str()?.replace('\n', " "),
        arguments: variant.pointer("/properties/arguments")?.clone(),
        acts: ACTS.contains(&name),
    })
}

/// Why a call is none of a command
#[derive(Debug)]
pub(super) enum CallError {
    /// No command has this name
    Unknown(String),
    /// Its arguments are not those of the command
    Arguments(serde_json::Error),
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CallError::Unknown(name) => write!(f, "no command {name:?}"),
            CallError::Arguments(error) => write!(f, "the arguments do not fit: {error}"),
        }
    }
}

impl std::error::Error for CallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CallError::Unknown(_) => None,
            CallError::Arguments(error) => Some(error),
        }
    }
}

/// The command `name` with `arguments`; none are an empty object
pub(super) fn parse(name: &str, arguments: Option<Value>) -> Result<Command, CallError> {
    if !commands().iter().any(|command| command.name == name) {
        return Err(CallError::Unknown(name.to_owned()));
    }
    let arguments = arguments
        .filter(|a| !a.is_null())
        .unwrap_or_else(|| Value::Object(Map::new()));
    let call = serde_json::json!({ "name": name, "arguments": arguments });
    serde_json::from_value(call).map_err(CallError::Arguments)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_command_and_argument_is_described() {
        let commands = commands();
        let names: Vec<&str> = commands.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names.len(), 13, "{names:?}");
        for act in ACTS {
            assert!(names.contains(&act), "{act}");
        }
        for command in &commands {
            assert!(command.description.len() > 20, "{command:?}");
            assert_eq!(command.arguments["type"], "object", "{command:?}");
            assert!(
                !command.arguments.to_string().contains("$ref"),
                "{command:?}"
            );
        }
        let findings = commands.iter().find(|c| c.name == "findings").unwrap();
        let checks = &findings.arguments["properties"]["checks"]["description"];
        assert!(checks.as_str().unwrap().contains("I2C-3"));
    }

    #[test]
    fn a_page_is_named_as_in_the_saved_layout() {
        for page in Page::ALL {
            let command = parse("show_page", Some(json!({ "page": page.key() }))).unwrap();
            assert_eq!(command, Command::ShowPage { page });
        }
    }

    #[test]
    fn arguments_that_do_not_fit_are_refused() {
        assert_eq!(parse("projects", None).unwrap(), Command::Projects {});
        assert!(matches!(parse("edit", None), Err(CallError::Unknown(_))));
        for wrong in [
            json!({ "item": 1 }),
            json!({}),
            json!({ "item": "a", "more": 1 }),
            json!([]),
        ] {
            let refused = parse("part", Some(wrong.clone()));
            assert!(
                matches!(refused, Err(CallError::Arguments(_))),
                "{wrong}: {refused:?}"
            );
        }
    }
}
