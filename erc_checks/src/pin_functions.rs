//! The pin functions the project file states (CFG-13), written onto the pins before a run: `[parts.REF.functions]` for
//! one part, `[functions."PATTERN"]` for every part of a part number. A reference goes before a part number, the
//! pattern with more literal characters before the other, and both before what a pin's name says.

use crate::ctx::Config;
use crate::link::settings::of_board;
use crate::project_file::functions::PinFunctions;
use crate::project_file::nets::toml_key;
use erc_model::{
    Board, BoardId, Design, Fact, PartId, PinId, StatedFunction, VariantId, natural_cmp,
};
use erc_parts::db::{Pattern, part_numbers};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// The most pins a message lists
const PINS_LISTED_MAX: usize = 40;

/// A statement of the project file that does not fit the design
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Misfit {
    /// The key in the project file
    pub key: String,
    pub message: String,
}

/// A table of pin functions that holds for a part
struct Table<'c> {
    /// Its key in the project file
    key: String,
    /// The higher goes first
    rank: usize,
    pins: &'c PinFunctions,
}

/// The tables of `[functions]`, by part number pattern
struct Patterns<'c>(Vec<(Pattern, Table<'c>)>);

impl<'c> Patterns<'c> {
    fn of(config: &'c Config) -> Patterns<'c> {
        let read = |(text, pins): (&'c String, &'c PinFunctions)| {
            // The project file refuses a pattern that does not parse
            let pattern = Pattern::parse(text).ok()?;
            let table = Table {
                key: format!("functions.{}", toml_key(text)),
                rank: pattern.literal,
                pins,
            };
            Some((pattern, table))
        };
        Patterns(config.functions.iter().filter_map(read).collect())
    }

    /// The tables whose pattern matches a part number of the part
    fn matching(
        &self,
        board: &Board,
        variant: Option<VariantId>,
        part: PartId,
    ) -> impl Iterator<Item = &Table<'c>> {
        let numbers = part_numbers(board.view(variant), part);
        self.0
            .iter()
            .filter(move |(pattern, _)| numbers.iter().any(|n| pattern.matches(n)))
            .map(|(_, table)| table)
    }
}

/// The table of `[parts.REF.functions]` for a part of `board`
fn by_reference<'c>(
    config: &'c Config,
    board: &Board,
    is_host: bool,
    designator: &str,
) -> Option<Table<'c>> {
    let stated = config.part_settings(board, is_host, designator)?;
    let pins = &stated.functions;
    let name = erc_model::system::designator(&board.name, is_host, designator);
    (!pins.is_empty()).then(|| Table {
        key: format!("parts.{}.functions", toml_key(&name)),
        rank: usize::MAX,
        pins,
    })
}

/// The pins of a part a key means: those of that number, else those of that name, without case and overbars
pub(crate) fn pins_of(board: &Board, part: PartId, key: &str) -> Vec<PinId> {
    let pins = &board.part(part).pins;
    let with = |is_it: &dyn Fn(PinId) -> bool| -> Vec<PinId> {
        pins.iter().copied().filter(|p| is_it(*p)).collect()
    };
    let by_number = with(&|p| board.pin(p).number == key);
    if !by_number.is_empty() {
        return by_number;
    }
    let plain = |name: &str| name.replace("~{", "").replace('}', "").to_uppercase();
    let wanted = plain(key);
    with(&|p| plain(&board.pin(p).name) == wanted)
}

/// The functions stated for the pins of one part, each with its key. Two tables of the same rank, or two keys of one
/// table, that say different things of one pin are a misfit, and the first in the order of the file's keys holds.
fn stated(
    board: &Board,
    part: PartId,
    mut tables: Vec<&Table>,
    misfits: &mut Vec<Misfit>,
) -> BTreeMap<PinId, (StatedFunction, String)> {
    tables.sort_by_key(|t| std::cmp::Reverse(t.rank));
    let mut out: BTreeMap<PinId, (usize, StatedFunction, String)> = BTreeMap::new();
    for table in tables {
        for (name, function) in table.pins {
            let key = format!("{}.{}", table.key, toml_key(name));
            for pin in pins_of(board, part, name) {
                match out.get(&pin) {
                    None => {
                        out.insert(pin, (table.rank, *function, key.clone()));
                    }
                    Some((rank, other, by)) if *rank == table.rank && other != function => {
                        misfits.push(Misfit {
                            key: key.clone(),
                            message: format!(
                                "{} is {} here and {} by {by}",
                                board.pin_name(pin),
                                function.words(),
                                other.words()
                            ),
                        });
                    }
                    Some(_) => {}
                }
            }
        }
    }
    out.into_iter()
        .map(|(pin, (_, function, key))| (pin, (function, key)))
        .collect()
}

/// `1 VIN, 2 GND, 3 EN`, the first [`PINS_LISTED_MAX`]
fn listed(board: &Board, part: PartId) -> String {
    let mut pins: Vec<(&str, &str)> = board
        .part(part)
        .pins
        .iter()
        .map(|p| board.pin(*p))
        .map(|p| (p.number.as_str(), p.name.as_str()))
        .collect();
    pins.sort_by(|x, y| natural_cmp(x.0, y.0).then_with(|| x.1.cmp(y.1)));
    pins.dedup();
    let more = pins.len().saturating_sub(PINS_LISTED_MAX);
    let mut texts: Vec<String> = pins
        .iter()
        .take(PINS_LISTED_MAX)
        .map(|(number, name)| match *name {
            "" | "~" => (*number).to_owned(),
            name => format!("{number} {name}"),
        })
        .collect();
    if more > 0 {
        texts.push(format!("and {more} more"));
    }
    texts.join(", ")
}

/// The keys of `table` that none of `parts` has a pin for
fn unknown_pins(table: &Table, parts: &[(&Board, PartId)], misfits: &mut Vec<Misfit>) {
    let Some((board, first)) = parts.first() else {
        return;
    };
    for name in table.pins.keys() {
        if parts.iter().all(|(b, p)| pins_of(b, *p, name).is_empty()) {
            misfits.push(Misfit {
                key: format!("{}.{}", table.key, toml_key(name)),
                message: no_pin(board, *first, name),
            });
        }
    }
}

fn no_pin(board: &Board, part: PartId, name: &str) -> String {
    format!(
        "{} has no pin {name}; its pins: {}",
        board.part(part).designator,
        listed(board, part)
    )
}

/// The keys of `[parts.REF.holds]` that the part has no pin for
fn unknown_holds(config: &Config, board: &Board, designator: &str) -> Vec<Misfit> {
    let (Some(stated), Some(part)) = (
        config.part_settings(board, true, designator),
        board.part_by_designator(designator),
    ) else {
        return Vec::new();
    };
    let missing = stated
        .holds
        .keys()
        .filter(|name| pins_of(board, part, name).is_empty());
    missing
        .map(|name| Misfit {
            key: format!("parts.{}.holds.{}", toml_key(designator), toml_key(name)),
            message: no_pin(board, part, name),
        })
        .collect()
}

/// The base design and every variant of a board
fn variants(board: &Board) -> impl Iterator<Item = Option<VariantId>> {
    std::iter::once(None).chain((0..board.variants.len()).map(|v| Some(VariantId::from_index(v))))
}

/// What the project file states of pins that does not fit the design's own boards: a pin that is not there, or two
/// functions for one pin. A part that is not there is left to the notes of a run.
pub fn misfits(design: &Design, config: &Config) -> Vec<Misfit> {
    let mut out = Vec::new();
    let patterns = Patterns::of(config);
    if let Some(host) = design.boards.first() {
        for designator in config.parts.keys() {
            if let (Some(table), Some(part)) = (
                by_reference(config, host, true, designator),
                host.part_by_designator(designator),
            ) {
                unknown_pins(&table, &[(host, part)], &mut out);
            }
            out.extend(unknown_holds(config, host, designator));
        }
    }
    let mut matched: BTreeMap<String, Vec<(&Board, PartId)>> = BTreeMap::new();
    for (i, board) in design.boards.iter().enumerate() {
        for part in board.view(None).components() {
            let own = by_reference(config, board, i == 0, &board.part(part).designator);
            for variant in variants(board) {
                let mut tables: Vec<&Table> = patterns.matching(board, variant, part).collect();
                for table in &tables {
                    let parts = matched.entry(table.key.clone()).or_default();
                    if !parts.contains(&(board, part)) {
                        parts.push((board, part));
                    }
                }
                tables.extend(&own);
                stated(board, part, tables, &mut out);
            }
        }
    }
    for (_, table) in &patterns.0 {
        if let Some(parts) = matched.get(&table.key) {
            unknown_pins(table, parts, &mut out);
        }
    }
    out
}

/// The design with the stated functions on its pins, the part numbers read in `variant`, and notes on part numbers
/// that no part has. The design is copied only when the project file states a function.
pub fn apply<'d>(
    design: &'d Design,
    config: &Config,
    variant: Option<&str>,
) -> (Cow<'d, Design>, Vec<String>) {
    let ids = (0..design.boards.len()).map(BoardId::from_index);
    let configs: Vec<Cow<Config>> = ids.map(|id| of_board(config, design, id)).collect();
    let is_empty = |config: &Cow<Config>| {
        let by_part = config.parts.values().any(|s| !s.functions.is_empty());
        config.functions.is_empty() && !by_part
    };
    if configs.iter().all(is_empty) {
        return (Cow::Borrowed(design), Vec::new());
    }
    let patterns = Patterns::of(config);
    let mut unused: Vec<&str> = patterns.0.iter().map(|(_, t)| t.key.as_str()).collect();
    // `misfits` refuses these for the design's own boards; of a linked board the first statement holds
    let mut misfits = Vec::new();
    let mut out = design.clone();
    for (i, board) in out.boards.iter_mut().enumerate() {
        let config = &*configs[i];
        let patterns = Patterns::of(config);
        // What a linked board's own project says wrong of it is for a check of that board
        let mut of_linked = Vec::new();
        let misfits = match configs[i] {
            Cow::Borrowed(_) => &mut misfits,
            Cow::Owned(_) => &mut of_linked,
        };
        let variant = variant.and_then(|v| board.variant_by_name(v));
        let mut found = BTreeMap::new();
        for part in board.view(variant).components() {
            let own = by_reference(config, board, i == 0, &board.part(part).designator);
            let mut tables: Vec<&Table> = patterns.matching(board, variant, part).collect();
            unused.retain(|key| tables.iter().all(|t| t.key != *key));
            tables.extend(&own);
            found.extend(stated(board, part, tables, misfits));
        }
        for (pin, (function, key)) in found {
            let source = config.source(&key);
            board.pins[pin.index()].function = Some(Fact::new(function, source));
        }
    }
    let mut notes: Vec<String> = unused
        .into_iter()
        .map(|key| format!("project file {key}: no part has a part number like this"))
        .collect();
    notes.extend(
        misfits
            .into_iter()
            .map(|m| format!("project file {}: {}", m.key, m.message)),
    );
    notes.dedup();
    (Cow::Owned(out), notes)
}

#[cfg(test)]
mod tests;
