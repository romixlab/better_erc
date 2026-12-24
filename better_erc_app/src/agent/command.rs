//! The command line of each preset. No argument changes what an agent trusts, its sandbox or its permissions, and none
//! has its token.

use super::{Preset, SERVER, SOCKET_VARIABLE, TOKEN_VARIABLE};
use serde_json::json;
use std::fmt;

/// Which conversation of the agent a program goes on with
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Conversation {
    /// A new one, under this id where the program takes one
    New(String),
    /// The one with this id; Codex goes on with its last one of the folder
    Resume(String),
    /// The one the person picks from the program's own list, as when two tiles ran it in the folder
    Pick,
}

impl Conversation {
    /// A new conversation under a random id, a UUID as Claude wants it
    pub(crate) fn new() -> Result<Conversation, getrandom::Error> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes)?;
        // Version 4, variant 1 of RFC 9562
        bytes[6] = bytes[6] & 0x0f | 0x40;
        bytes[8] = bytes[8] & 0x3f | 0x80;
        let digits = format!("{:032x}", u128::from_be_bytes(bytes));
        let parts = [0..8, 8..12, 12..16, 16..20, 20..32].map(|part| &digits[part]);
        Ok(Conversation::New(parts.join("-")))
    }
}

/// The argument that makes this app's program the server of an agent
const SERVE: &str = "--agent-bridge";

/// The arguments that tell `preset` of its MCP server, which is the program `app`; they stand before those of [`args`].
/// The person's own servers stay.
pub(crate) fn server_args(preset: Preset, app: &str) -> Vec<String> {
    match preset {
        Preset::Claude => {
            let servers = json!({ "mcpServers": { SERVER: { "command": app, "args": [SERVE] } } });
            vec!["--mcp-config".to_owned(), servers.to_string()]
        }
        Preset::Codex => {
            // Codex hands a server no variable but the named ones. The values are TOML, which reads these JSON texts.
            let settings = [
                ("command", json!(app)),
                ("args", json!([SERVE])),
                ("env_vars", json!([SOCKET_VARIABLE, TOKEN_VARIABLE])),
            ];
            let settings =
                settings.map(|(key, value)| format!("mcp_servers.{SERVER}.{key}={value}"));
            settings
                .into_iter()
                .flat_map(|setting| ["-c".to_owned(), setting])
                .collect()
        }
        Preset::Shell | Preset::Command => Vec::new(),
    }
}

/// The arguments of `preset` for `conversation`; `typed` are those of a command the person typed
pub(crate) fn args(preset: Preset, conversation: &Conversation, typed: &[String]) -> Vec<String> {
    let words = |words: &[&str]| words.iter().map(|&word| word.to_owned()).collect();
    match (preset, conversation) {
        (Preset::Claude, Conversation::New(id)) => words(&["--session-id", id]),
        (Preset::Claude, Conversation::Resume(id)) => words(&["--resume", id]),
        (Preset::Claude, Conversation::Pick) => words(&["--resume"]),
        (Preset::Codex, Conversation::New(_)) => Vec::new(),
        (Preset::Codex, Conversation::Resume(_)) => words(&["resume", "--last"]),
        (Preset::Codex, Conversation::Pick) => words(&["resume"]),
        (Preset::Shell, _) => Vec::new(),
        (Preset::Command, _) => typed.to_vec(),
    }
}

/// Why a typed command line is none
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SplitError {
    Empty,
    OpenQuote,
}

impl fmt::Display for SplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SplitError::Empty => "Type a program and its arguments",
            SplitError::OpenQuote => "A quote is not closed",
        })
    }
}

impl std::error::Error for SplitError {}

/// The words of a typed command line: split at spaces, with single and double quotes around a word with spaces. No
/// shell reads it: `$HOME`, `*` and `|` stay as they are.
pub(crate) fn split(text: &str) -> Result<Vec<String>, SplitError> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for c in text.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            None if c.is_whitespace() => words.extend(word.take()),
            Some(_) | None => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err(SplitError::OpenQuote);
    }
    words.extend(word);
    if words.is_empty() {
        Err(SplitError::Empty)
    } else {
        Ok(words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_hold_a_word_together_and_no_shell_reads_it() {
        let words = split(r#"aider --model "a b" '' $HOME"#).unwrap();
        assert_eq!(words, ["aider", "--model", "a b", "", "$HOME"]);
        assert_eq!(split("  "), Err(SplitError::Empty));
        assert_eq!(split("a 'b"), Err(SplitError::OpenQuote));
    }

    #[test]
    fn a_new_conversation_has_a_uuid_of_its_own() {
        let ids = [(); 2].map(|()| match Conversation::new().unwrap() {
            Conversation::New(id) => id,
            other => panic!("{other:?} is not new"),
        });
        assert_ne!(ids[0], ids[1]);
        for id in ids {
            let lengths: Vec<usize> = id.split('-').map(str::len).collect();
            assert_eq!(lengths, [8, 4, 4, 4, 12], "{id}");
            assert_eq!(&id[14..15], "4", "{id}");
        }
    }

    #[test]
    fn claude_and_codex_are_told_of_the_server_and_nobody_else() {
        let app = "/opt/a \"b\"/app";
        let claude = server_args(Preset::Claude, app);
        assert_eq!(claude[0], "--mcp-config");
        let config: serde_json::Value = serde_json::from_str(&claude[1]).unwrap();
        let server = json!({ "command": app, "args": ["--agent-bridge"] });
        assert_eq!(config, json!({ "mcpServers": { "better_erc": server } }));
        let codex = [
            "-c",
            r#"mcp_servers.better_erc.command="/opt/a \"b\"/app""#,
            "-c",
            r#"mcp_servers.better_erc.args=["--agent-bridge"]"#,
            "-c",
            r#"mcp_servers.better_erc.env_vars=["BETTER_ERC_AGENT_SOCKET","BETTER_ERC_AGENT_TOKEN"]"#,
        ];
        assert_eq!(server_args(Preset::Codex, app), codex);
        for preset in [Preset::Shell, Preset::Command] {
            assert!(server_args(preset, app).is_empty());
        }
    }

    #[test]
    fn no_argument_widens_rights() {
        let conversations = [
            Conversation::New("id".to_owned()),
            Conversation::Resume("id".to_owned()),
            Conversation::Pick,
        ];
        for preset in Preset::ALL {
            for conversation in &conversations {
                let mut args = args(preset, conversation, &[]);
                args.extend(server_args(preset, "/opt/app"));
                let args = args.join(" ");
                for word in [
                    "trust",
                    "danger",
                    "approval",
                    "sandbox",
                    "permission",
                    "yolo",
                    "auto",
                ] {
                    assert!(!args.contains(word), "{word} in {args}");
                }
            }
        }
    }
}
