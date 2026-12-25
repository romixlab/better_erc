//! The structure of a netlist: subcircuits with their elements, models and parameters.

use crate::function::Function;
use crate::limits::SUBCIRCUIT_DEPTH_MAX;
use crate::lines::{Error, Line, Notes, Place};
use crate::token::{Token, Words, expression};
use circuit_model::Expr;

/// A `.model` card.
#[derive(Clone, Debug)]
pub(crate) struct ModelCard {
    pub name: String,
    /// In lower case: `d`, `npn`, `sw`.
    pub kind: String,
    pub values: Vec<(String, Expr)>,
    /// Words without a value: `pchan`.
    pub flags: Vec<String>,
}

/// A `.subckt`, or what stands outside of all.
#[derive(Debug, Default)]
pub(crate) struct Sub {
    pub name: String,
    pub place: Option<Place>,
    pub remark: String,
    pub pins: Vec<String>,
    pub parameters: Vec<(Place, String, Expr)>,
    pub elements: Vec<Line>,
    pub models: Vec<ModelCard>,
    pub functions: Vec<Function>,
    /// The subcircuit it is written in, by its place in the list.
    pub within: Option<usize>,
}

/// Sorts the lines into subcircuits. The first one is what stands outside.
pub(crate) fn structure(lines: Vec<Line>, notes: &mut Notes) -> Result<Vec<Sub>, Error> {
    let mut subs = vec![Sub::default()];
    let mut open: Vec<usize> = vec![0];
    let mut control = false;
    for line in lines {
        let card = line
            .text
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if control || card == ".control" {
            if !control {
                notes.add(
                    &line.place,
                    "the commands from .control to .endc are not read",
                );
            }
            control = card != ".endc";
            continue;
        }
        let now = open.last().copied().unwrap_or(0);
        match card.as_str() {
            ".subckt" => {
                if open.len() > SUBCIRCUIT_DEPTH_MAX {
                    let at = format!("{}:{}", line.place.file, line.place.line);
                    return Err(Error::Limit(format!(
                        "{at}: subcircuits in each other deeper than {SUBCIRCUIT_DEPTH_MAX} levels"
                    )));
                }
                open.push(subs.len());
                subs.push(subcircuit(&line, now, notes));
            }
            ".ends" => {
                if open.len() > 1 {
                    open.pop();
                } else {
                    notes.add(&line.place, ".ends without a .subckt");
                }
            }
            ".end" => break,
            _ => {
                if let Some(sub) = subs.get_mut(now) {
                    sub.card(&card, line, notes);
                }
            }
        }
    }
    for i in open.into_iter().skip(1) {
        if let Some((name, place)) = subs
            .get(i)
            .and_then(|s| s.place.as_ref().map(|p| (&s.name, p)))
        {
            notes.add(place, format!("subcircuit {name} has no .ends"));
        }
    }
    Ok(subs)
}

fn subcircuit(line: &Line, within: usize, notes: &mut Notes) -> Sub {
    let mut words = Words::of(&line.text);
    words.next();
    let mut sub = Sub {
        name: words.name().unwrap_or_default(),
        place: Some(line.place.clone()),
        remark: line.remark.clone(),
        within: Some(within),
        ..Sub::default()
    };
    if sub.name.is_empty() {
        notes.add(&line.place, "a subcircuit without a name");
        sub.name = format!("line {}", line.place.line);
    }
    while let Some(pin) = words.name() {
        if sub.pins.iter().any(|p| p.eq_ignore_ascii_case(&pin)) {
            notes.add(&line.place, format!("pin {pin} is there twice"));
        } else {
            sub.pins.push(pin);
        }
    }
    note_twice(&words, &line.place, notes);
    sub.set(line, words.pairs, notes);
    sub
}

impl Sub {
    fn set(&mut self, line: &Line, pairs: Vec<(String, Token)>, notes: &mut Notes) {
        for (name, value) in pairs {
            match value.value() {
                Ok(v) => self.parameters.push((line.place.clone(), name, v)),
                Err(e) => notes.add(&line.place, format!("parameter {name}: {e}")),
            }
        }
    }

    fn card(&mut self, card: &str, line: Line, notes: &mut Notes) {
        if !card.starts_with('.') {
            self.elements.push(line);
            return;
        }
        match card {
            ".param" | ".params" | ".csparam" => {
                let words = Words::of(line.text.get(card.len()..).unwrap_or(""));
                if !words.plain.is_empty() {
                    let rest: Vec<&str> = words.plain.iter().map(Token::text).collect();
                    notes.add(
                        &line.place,
                        format!("not understood in {card}: {}", rest.join(" ")),
                    );
                }
                note_twice(&words, &line.place, notes);
                self.set(&line, words.pairs, notes);
            }
            ".func" => match Function::read(&line) {
                Ok(f) => {
                    let mut others = self.functions.iter();
                    if others.any(|o| o.name.eq_ignore_ascii_case(&f.name)) {
                        let message =
                            format!("function {} is there twice: the first counts", f.name);
                        notes.add(&line.place, message);
                    } else {
                        self.functions.push(f);
                    }
                }
                Err(e) => notes.add(&line.place, e),
            },
            ".model" => match model(&line, notes) {
                Ok(m) => self.models.push(m),
                Err(e) => notes.add(&line.place, e),
            },
            _ => notes.add(
                &line.place,
                format!("{card} is not read: {}", shortened(&line.text)),
            ),
        }
    }
}

fn note_twice(words: &Words, place: &Place, notes: &mut Notes) {
    for name in &words.again {
        notes.add(
            place,
            format!("{name} is set twice: the first value counts"),
        );
    }
}

/// A line as a note shows it.
pub(crate) fn shortened(text: &str) -> String {
    let mut out: String = text.chars().take(80).collect();
    if out.len() < text.len() {
        out.push_str("...");
    }
    out
}

fn model(line: &Line, notes: &mut Notes) -> Result<ModelCard, String> {
    let mut words = Words::of(&line.text);
    words.next();
    let (Some(name), Some(kind)) = (words.name(), words.name()) else {
        return Err("a .model without a name and a type".into());
    };
    note_twice(&words, &line.place, notes);
    let mut values = Vec::new();
    for (n, v) in words.pairs {
        values.push((
            n.to_ascii_lowercase(),
            expression(v.text()).map_err(|e| format!("model {name}: {e}"))?,
        ));
    }
    Ok(ModelCard {
        name,
        kind: kind.to_ascii_lowercase(),
        values,
        flags: words
            .plain
            .iter()
            .map(|t| t.text().to_ascii_lowercase())
            .collect(),
    })
}
