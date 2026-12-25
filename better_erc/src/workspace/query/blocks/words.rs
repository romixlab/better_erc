//! The words of a block: what a person calls it, what kind it is, and what it does.
//!
//! `part` says what one part does, `connector` what comes in and goes out at one. A sheet is what its main parts are.
//! Nothing is guessed: a block of which nothing is known has no line.

mod connector;
mod part;

use super::own::Own;
use super::reduce::{Draft, Reduced, What};
use super::{At, Block, BlockKind, Boards, SupplyTag, serve};
use crate::workspace::query::stated;
use erc_analysis::power_tree::ConverterKind;
use erc_model::{BoardId, NetId, PartClass, Subject};
use part::{Known, Phrase, Switched, and_list, capital};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The most things the line of a sheet names
const PHRASES_MAX: usize = 3;

/// The most converters the line of a sheet names one by one
const SUPPLIES_MAX: usize = 3;

/// The least pins of a part of unknown class that counts as an IC
const UNKNOWN_PINS_MIN: usize = 4;

/// Puts words to a block
pub(super) fn block(
    boards: &Boards<'_>,
    own: &Own<'_>,
    reduced: &Reduced<'_>,
    draft: &Draft<'_>,
    supplies: Vec<SupplyTag>,
) -> Block {
    let selected = boards.selected;
    let main = match draft.what {
        What::Function(main) | What::Part(main) => Some(main),
        What::Own(_) | What::Sheet(_) | What::Root(_) | What::Piece(_) => None,
    };
    let sheet = match draft.what {
        What::Sheet(sheet) | What::Root(sheet) => Some((draft.board, sheet)),
        What::Function((board, part)) | What::Part((board, part)) => {
            Some((board, boards.board(board).part(part).sheet))
        }
        // Where its parts are drawn, not the part they serve
        What::Piece(_) => {
            let first = draft.parts.first();
            first.map(|(board, part)| (*board, boards.board(*board).part(*part).sheet))
        }
        What::Own(_) => None,
    };
    let def = match draft.what {
        What::Own(name) => Some(own.blocks[&name].def),
        _ => None,
    };
    let said_kind = def.and_then(|d| d.kind);
    let said_text = def.and_then(|d| d.text.clone());
    let (kind, text) = match main {
        Some(main) => match Known::of(boards, main) {
            Some(known) => match known.as_switch(&draft.parts) {
                Some(switched) => {
                    let line = capital(&known.switch_of(switched).counted(1));
                    (BlockKind::Supply, Some(line))
                }
                None => (known.kind(), known.text()),
            },
            None => (BlockKind::Other, None),
        },
        None => together(boards, draft),
    };
    let mut parts: Vec<_> = draft.parts.iter().map(|p| boards.named(*p)).collect();
    parts.sort_by(|x, y| erc_model::natural_cmp(&x.name, &y.name));
    Block {
        id: draft.id.clone(),
        parent: draft.parent.map(|at| reduced.drafts[at].id.clone()),
        board: selected
            .snapshot
            .item(Subject::Board(draft.board))
            .expect("the board is of the snapshot's design"),
        kind: said_kind.unwrap_or(kind),
        title: title(boards, draft),
        text: said_text.or(text),
        own_name: match draft.what {
            What::Own(name) => Some(name.to_string()),
            _ => None,
        },
        is_open: draft.is_open,
        can_open: draft.can_open(),
        sheet: sheet.map(|s| selected.sheet_named(s)),
        main: main.map(|m| boards.named(m)),
        alike: draft.alike.iter().map(|m| boards.named(*m)).collect(),
        parts,
        supplies,
    }
}

/// `U3 TPS62130` of a part, the name of a sheet
fn title(boards: &Boards<'_>, draft: &Draft<'_>) -> String {
    let b = boards.board(draft.board);
    match draft.what {
        What::Own(name) => name.to_string(),
        What::Sheet(sheet) => b.sheet(sheet).name.clone(),
        What::Root(_) => b.name.clone(),
        What::Piece((board, part)) => {
            format!("Parts for {}", boards.board(board).part(part).designator)
        }
        What::Function((board, part)) | What::Part((board, part)) => {
            let part = boards.board(board).part(part);
            match part.field("Value").and_then(stated) {
                Some(value) => format!("{} {value}", part.designator),
                None => part.designator.clone(),
            }
        }
    }
}

/// A part of a sheet that the line of the sheet may name
struct Held<'b, 's> {
    known: Known<'b, 's>,
    /// The rails of a transistor that switches one
    switched: Option<Switched>,
    kind: BlockKind,
    phrase: Phrase,
    tier: Tier,
    pins: usize,
}

/// How much a part says of what its sheet is for
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    /// A switch, an LED, a fuse, an ESD array: named only where nothing else is
    Discrete,
    Connector,
    Ic,
    Controller,
}

impl<'b, 's> Held<'b, 's> {
    /// `parts` are those of the block that `at` is in
    fn of(boards: &'b Boards<'s>, parts: &BTreeSet<At>, at: At) -> Option<Held<'b, 's>> {
        if serve::left_out(boards, at).is_some() {
            return None;
        }
        let known = Known::of(boards, at)?;
        let switched = known.switched(parts);
        let phrase = match switched {
            Some(switched) => known.switch_of(switched),
            None => known.phrase()?,
        };
        let kind = match switched {
            Some(_) => BlockKind::Supply,
            None => known.kind(),
        };
        let class = known.class;
        let pins = known.part().pins.len();
        let tier = match class {
            _ if class.is_programmable() => Tier::Controller,
            // The connector or the supply it protects is what the sheet is
            _ if kind == BlockKind::Protection => Tier::Discrete,
            PartClass::Battery => Tier::Ic,
            PartClass::Unknown if pins >= UNKNOWN_PINS_MIN => Tier::Ic,
            _ if class.is_ic() => Tier::Ic,
            PartClass::Connector { .. } | PartClass::Mated => Tier::Connector,
            _ => Tier::Discrete,
        };
        Some(Held {
            known,
            switched,
            kind,
            phrase,
            tier,
            pins,
        })
    }

    /// The voltages of its first input and output, for the order of the power path
    fn step(&self) -> [f64; 2] {
        let tree = &self.known.circuit.analyses.power_tree;
        let volts = |net: Option<NetId>| net.and_then(|n| tree.volts(n)).unwrap_or(0.0);
        if let Some(switched) = self.switched {
            return [switched.from, switched.to].map(|net| volts(Some(net)));
        }
        let first = self.known.converters().next();
        [
            volts(first.and_then(|c| c.power_input)),
            volts(first.and_then(|c| c.output)),
        ]
    }
}

/// The kind and the line of a block that holds several functions: a sheet, or a block of the project file. The kind
/// is that of the parts that weigh most: a controller, then the ICs by their pins, then the connectors. The line names
/// at most [`PHRASES_MAX`] things.
fn together(boards: &Boards<'_>, draft: &Draft<'_>) -> (BlockKind, Option<String>) {
    let parts = draft.parts.iter();
    let mut held: Vec<Held<'_, '_>> = parts
        .filter_map(|at| Held::of(boards, &draft.parts, *at))
        .collect();
    let highest = held.iter().map(|h| h.tier).max();
    held.retain(|h| {
        let is_beside = Some(h.tier) < highest;
        let is_plain = h.tier == Tier::Connector && !h.phrase.is_told;
        !is_beside || (h.tier > Tier::Discrete && !is_plain)
    });
    let mut kinds: BTreeMap<BlockKind, Vec<Held<'_, '_>>> = BTreeMap::new();
    for part in held {
        kinds.entry(part.kind).or_default().push(part);
    }
    let weight = |parts: &[Held<'_, '_>]| {
        let tier = parts.iter().map(|h| h.tier).max();
        (tier, parts.iter().map(|h| h.pins).sum::<usize>())
    };
    let mut kinds: Vec<(BlockKind, Vec<Held<'_, '_>>)> = kinds.into_iter().collect();
    kinds.sort_by_key(|(_, parts)| Reverse(weight(parts)));
    let Some(kind) = kinds.first().map(|(kind, _)| *kind) else {
        return (BlockKind::Other, None);
    };
    let mut phrases: Vec<String> = Vec::new();
    for (kind, parts) in kinds {
        if kind == BlockKind::Supply && parts.len() > SUPPLIES_MAX {
            phrases.push(supplies_together(&parts));
        } else {
            phrases.extend(counted(parts));
        }
    }
    phrases.truncate(PHRASES_MAX);
    let is_nested = phrases.iter().any(|p| p.contains(", "));
    let line = phrases.join(if is_nested { "; " } else { ", " });
    (kind, Some(capital(&line)).filter(|line| !line.is_empty()))
}

/// The parts of one kind, the same ones once with their count: along the power path, then from the one with the most
/// pins
fn counted(mut parts: Vec<Held<'_, '_>>) -> Vec<String> {
    parts.sort_by(|x, y| {
        let [from, to] = x.step();
        let [other_from, other_to] = y.step();
        let by_tier = y.tier.cmp(&x.tier);
        let by_path = other_from
            .total_cmp(&from)
            .then_with(|| other_to.total_cmp(&to));
        by_tier.then(by_path).then_with(|| y.pins.cmp(&x.pins))
    });
    let mut out: Vec<(Phrase, usize)> = Vec::new();
    for part in parts {
        match out.iter().position(|(phrase, _)| *phrase == part.phrase) {
            Some(at) => out[at].1 += 1,
            None => out.push((part.phrase, 1)),
        }
    }
    out.iter()
        .map(|(phrase, count)| phrase.counted(*count))
        .collect()
}

/// A rail that a supply makes or takes
struct Rail {
    net: (BoardId, NetId),
    volts: f64,
    name: Option<String>,
}

/// `5 supplies: 5 V, 3.3 V and 1.8 V from 24 V`, for more converters than a line has room for
fn supplies_together(parts: &[Held<'_, '_>]) -> String {
    let mut makes: Vec<Rail> = Vec::new();
    let mut takes: Vec<Rail> = Vec::new();
    for held in parts {
        let known = &held.known;
        let rail = |net: NetId, name: Option<String>| Rail {
            // The nets of two boards can have one number
            net: (known.at.0, net),
            volts: known.circuit.analyses.power_tree.volts(net).unwrap_or(0.0),
            name,
        };
        if let Some(Switched { from, to }) = held.switched {
            makes.push(rail(to, known.output(to)));
            takes.push(rail(from, known.rail(from)));
        }
        for converter in known.converters() {
            let is_switch = converter.kind == ConverterKind::LoadSwitch;
            makes.extend(converter.output.map(|net| match is_switch {
                true => rail(net, known.output(net)),
                false => rail(net, known.rail(net)),
            }));
            takes.extend(converter.power_input.map(|net| rail(net, known.rail(net))));
        }
    }
    takes.retain(|taken| !makes.iter().any(|made| made.net == taken.net));
    let names = |mut rails: Vec<Rail>| {
        rails.sort_by(|x, y| y.volts.total_cmp(&x.volts));
        let mut names: Vec<String> = Vec::new();
        for name in rails.into_iter().filter_map(|rail| rail.name) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        and_list(&names)
    };
    let (makes, takes) = (names(makes), names(takes));
    let mut line = format!("{} supplies", parts.len());
    if !makes.is_empty() {
        line.push_str(": ");
        line.push_str(&makes);
    }
    if !takes.is_empty() {
        line.push_str(" from ");
        line.push_str(&takes);
    }
    line
}
