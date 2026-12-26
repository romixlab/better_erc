//! What a trace step says of a way inside a chip (VIEW-65): the element, when it is closed, whether it conducts in the
//! state shown, and the page that states it.

use super::names::Names;
use better_erc::analysis::conduction::{Conduction, Edge};
use better_erc::model::{Board, PinId, Provenance, Subject};
use better_erc::workspace::Selection;
use better_erc::workspace::query::WayState;
use ve_diagram::Row;

/// The most characters on a line of a step. A diagram cuts a wider row at 240 points, which are 36 characters of its
/// digits.
const LINE_CHARS_MAX: usize = 34;

/// A way inside a part that its circuit describes
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inside {
    /// `switch, 278 mΩ, closed while VPWR has its supply`
    pub words: String,
    /// Whether it conducts in the state shown; `None` when that state does not have the way, as with its board taken off
    pub now: Option<WayState>,
    /// The pages that state it, and that it is an estimate where only a block diagram shows it
    pub page: String,
}

/// The way that a step takes inside its part; `None` for a way that no circuit gave
pub(super) fn way(on: &Selection, names: &Names<'_>, edge: &Edge) -> Option<Inside> {
    let circuit = names.circuit;
    let conduction = &circuit.analyses.conduction;
    let (_, inner) = conduction.inner_of(edge)?;
    let item = |pin| {
        let origin = circuit.origin(Subject::Pin(circuit.board, pin));
        names.selected.snapshot.item(origin)
    };
    let pins = item(edge.pins.0).zip(item(edge.pins.1));
    let now = pins.and_then(|(a, b)| on.way_inside((&a, &b), inner));
    Some(Inside {
        words: words(circuit.on(), conduction, edge)?,
        now: now.map(|way| way.conducts),
        page: page(&inner.source()),
    })
}

/// The pages of a way in words
fn page(source: &Provenance) -> String {
    match source {
        Provenance::Assumed { rule } => format!("{rule}: an estimate"),
        Provenance::Datasheet { doc } if doc.is_empty() => "the part file names none".to_owned(),
        Provenance::Datasheet { doc } => doc.clone(),
        other => other.to_string(),
    }
}

/// `switch, 278 mΩ, closed while VPWR has its supply`; `None` for a way that no circuit gave
fn words(board: &Board, conduction: &Conduction, edge: &Edge) -> Option<String> {
    let (_, inner) = conduction.inner_of(edge)?;
    let label = |pin: PinId| match board.pin(pin).name.as_str() {
        "" | "~" => board.pin(pin).number.clone(),
        name => name.to_owned(),
    };
    Some(inner.words(&label))
}

/// The rows of a step for the way inside its part. Each text is there whole, on as many rows as it needs.
pub(super) fn rows(inside: &Inside) -> Vec<Row> {
    let now = match &inside.now {
        Some(WayState::Closed) => "conducts".to_owned(),
        Some(WayState::Open(why)) => format!("open: {why}"),
        Some(WayState::NotKnown(why)) => format!("not known: {why}"),
        None => "not known: the state shown does not have this way".to_owned(),
    };
    let texts = [
        ("inside", &inside.words, "The way inside the chip"),
        ("now", &now, "Whether it conducts in the state shown"),
        ("page", &inside.page, "Where the datasheet states it"),
    ];
    let rows = texts.into_iter().flat_map(|(label, text, help)| {
        let help = format!("{help}: {text}");
        let lines = lines(text, LINE_CHARS_MAX).into_iter().enumerate();
        lines.map(move |(i, line)| {
            let label = if i == 0 { label } else { "" };
            Row::new(label, line).tooltip(help.clone())
        })
    });
    rows.collect()
}

/// A text on lines of at most `chars_max` characters, broken between words, and in a word only when it is longer
fn lines(text: &str, chars_max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut len = 0;
    for word in text.split_whitespace() {
        let letters: Vec<char> = word.chars().collect();
        for (i, piece) in letters.chunks(chars_max).enumerate() {
            let is_joined = i == 0 && len > 0 && len + 1 + piece.len() <= chars_max;
            if is_joined {
                line.push(' ');
                len += 1;
            } else if len > 0 {
                out.push(std::mem::take(&mut line));
                len = 0;
            }
            line.extend(piece);
            len += piece.len();
        }
    }
    if len > 0 {
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(now: Option<WayState>) -> Inside {
        Inside {
            words: "switch, 278 mΩ, closed while EN is high and VPWR has its supply".to_owned(),
            now,
            page: "DS1 p. 5".to_owned(),
        }
    }

    /// The rows under one label, joined to the text again
    fn text(rows: &[Row], label: &str) -> String {
        let from = rows.iter().position(|r| &*r.label == label).unwrap();
        let more = rows[from + 1..].iter().take_while(|r| r.label.is_empty());
        let own = std::iter::once(&rows[from]).chain(more);
        own.map(|r| &*r.value).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_condition_is_whole_on_lines_that_fit() {
        let way = inside(Some(WayState::Closed));
        let rows = rows(&way);
        assert_eq!(text(&rows, "inside"), way.words);
        let is_short = |r: &Row| r.value.chars().count() <= LINE_CHARS_MAX;
        assert!(rows.iter().all(is_short), "{rows:?}");
        assert_eq!(text(&rows, "now"), "conducts");
        assert_eq!(text(&rows, "page"), "DS1 p. 5");
    }

    #[test]
    fn a_way_says_why_it_does_not_conduct_or_is_not_known() {
        let now = |state| text(&rows(&inside(state)), "now");
        let open = WayState::Open("EN is not high".to_owned());
        assert_eq!(now(Some(open)), "open: EN is not high");
        let unsure = WayState::NotKnown("U1.3 drives it".to_owned());
        assert_eq!(now(Some(unsure)), "not known: U1.3 drives it");
        assert!(now(None).starts_with("not known: "));
    }

    #[test]
    fn a_block_diagram_is_an_estimate() {
        let rule = "a block diagram shows it, DS1 p. 5".to_owned();
        let shown = page(&Provenance::Assumed { rule });
        assert_eq!(shown, "a block diagram shows it, DS1 p. 5: an estimate");
        let doc = "DS1 p. 5".to_owned();
        assert_eq!(page(&Provenance::Datasheet { doc }), "DS1 p. 5");
    }

    #[test]
    fn a_word_longer_than_a_line_is_broken_and_nothing_is_lost() {
        assert_eq!(lines("ab cd efghijk l", 5), ["ab cd", "efghi", "jk l"]);
        assert_eq!(lines("", 5), Vec::<String>::new());
    }
}
