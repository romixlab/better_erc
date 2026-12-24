//! The command line of each preset. No argument changes what an agent trusts, its sandbox or its permissions.

use super::Preset;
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
    fn no_argument_widens_rights() {
        let conversations = [
            Conversation::New("id".to_owned()),
            Conversation::Resume("id".to_owned()),
            Conversation::Pick,
        ];
        for preset in Preset::ALL {
            for conversation in &conversations {
                let args = args(preset, conversation, &[]).join(" ");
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
