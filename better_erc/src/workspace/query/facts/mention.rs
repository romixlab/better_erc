//! The parts, pins and nets of a board that a text names, and the web addresses in it.

use crate::workspace::query::{Named, Selected};
use erc_model::{Board, BoardId, NetId, PartId, SheetId, Subject};
use std::collections::HashMap;

/// How many items one text can name: a longer text is a listing, not a note
const MENTIONS_MAX: usize = 200;

/// The words of a text
fn words(text: &str) -> impl Iterator<Item = &str> {
    let is_between = |c: char| c.is_whitespace() || ",;()[]<>\"'`|→←=*".contains(c);
    let words = text.split(is_between);
    let words = words.map(|w| w.trim_end_matches(['.', ':', '!', '?']));
    words.filter(|w| !w.is_empty())
}

/// The http and https addresses in a text, each once
pub(super) fn web_links(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || "<>\"'`|".contains(c)) {
        let starts = [word.find("https://"), word.find("http://")];
        let Some(start) = starts.into_iter().flatten().min() else {
            continue;
        };
        let link = &word[start..];
        let mut link = link.trim_end_matches(['.', ',', ';', ':', '!', '?']);
        // `(see https://example.com)`: the bracket is the sentence's, unless the address opened it
        while link.ends_with(')') && link.matches(')').count() > link.matches('(').count() {
            link = &link[..link.len() - 1];
        }
        let host = link.split_once("://").map_or("", |(_, rest)| rest);
        if !host.is_empty() && !out.iter().any(|l| l == link) {
            out.push(link.to_owned());
        }
    }
    out
}

/// The names of a board's parts and nets
struct Names<'b> {
    id: BoardId,
    board: &'b Board,
    parts: HashMap<&'b str, PartId>,
    nets: HashMap<&'b str, NetId>,
    /// By the last word of the name: `SWDIO` of `/MCU/SWDIO`
    short: HashMap<&'b str, Vec<NetId>>,
    /// The path of the text's sheet, whose nets come before those of the others
    path: String,
}

impl<'b> Names<'b> {
    fn of((id, board): (BoardId, &'b Board), sheet: SheetId) -> Names<'b> {
        let parts = board.parts.iter().enumerate();
        let mut names = Names {
            id,
            board,
            parts: parts
                .map(|(i, p)| (p.designator.as_str(), PartId::from_index(i)))
                .collect(),
            nets: HashMap::new(),
            short: HashMap::new(),
            path: board.sheet_path(sheet),
        };
        for (i, net) in board.nets.iter().enumerate() {
            let id = NetId::from_index(i);
            names.nets.insert(&net.name, id);
            if let Some((_, last)) = net.name.rsplit_once('/') {
                names.short.entry(last).or_default().push(id);
            }
        }
        names
    }

    /// What one word names
    fn word(&self, word: &str) -> Vec<Subject> {
        let id = self.id;
        if let Some(part) = self.parts.get(word) {
            return vec![Subject::Part(id, *part)];
        }
        for dot in ['.', ':', '-'] {
            if let Some((part, pin)) = word.rsplit_once(dot)
                && let Some(part) = self.parts.get(part)
            {
                let mut pins = self.board.pins_by_number(*part, pin);
                if let Some(pin) = pins.next() {
                    return vec![Subject::Pin(id, pin)];
                }
            }
        }
        self.nets(word)
            .into_iter()
            .map(|n| Subject::Net(id, n))
            .collect()
    }

    fn nets(&self, word: &str) -> Vec<NetId> {
        // `A` and `3` are words of a sentence far more often than nets
        if word.chars().count() < 2 || !word.chars().any(char::is_alphabetic) {
            return Vec::new();
        }
        let here = format!("{}/{word}", self.path.trim_end_matches('/'));
        let full = self.nets.get(here.as_str()).or(self.nets.get(word));
        match full {
            Some(net) => vec![*net],
            None => self.short.get(word).cloned().unwrap_or_default(),
        }
    }
}

impl Selected {
    /// The parts, pins and nets of a sheet's board that a text names, each once in the order of the text
    pub(super) fn mentions(&self, (board, sheet): (BoardId, SheetId), text: &str) -> Vec<Named> {
        if text.trim().is_empty() {
            return Vec::new();
        }
        let b = self.snapshot.design.board(board);
        let names = Names::of((board, b), sheet);
        let mut found: Vec<Subject> = Vec::new();
        for word in words(text) {
            let mut all = names.word(word);
            if all.is_empty() {
                // `R1-R4`, `R1/R2`, `SDA/SCL`
                let split = word.split(['-', '/', '+', ':', '~', '.']);
                let pieces = split.filter(|piece| *piece != word);
                all = pieces.flat_map(|piece| names.word(piece)).collect();
            }
            for subject in all {
                if found.len() < MENTIONS_MAX && !found.contains(&subject) {
                    found.push(subject);
                }
            }
        }
        let named = found.into_iter().map(|subject| match subject {
            Subject::Part(_, part) => self.item_named(subject, &b.part(part).designator),
            Subject::Pin(_, pin) => {
                let of = &b.part(b.pin(pin).part).designator;
                let name = format!("{of}.{}", b.pin(pin).number);
                self.item_named(subject, &name)
            }
            Subject::Net(_, net) => self.item_named(subject, &b.net(net).name),
            _ => unreachable!("a word names a part, a pin or a net"),
        });
        named.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_leave_the_punctuation() {
        let found: Vec<&str> = words("Fit R1, R2 (not R3.4): see /MCU/SWDIO.").collect();
        assert_eq!(
            found,
            ["Fit", "R1", "R2", "not", "R3.4", "see", "/MCU/SWDIO"]
        );
    }

    #[test]
    fn only_web_addresses_are_links() {
        let text = "See https://example.com/a_(b), (http://example.com/c). file:///etc/passwd ftp://x https://";
        assert_eq!(
            web_links(text),
            ["https://example.com/a_(b)", "http://example.com/c"]
        );
    }
}
