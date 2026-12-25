//! The words of a block: what a person calls it, what kind it is, and what it does.

use super::own::Own;
use super::reduce::{Draft, Reduced, What};
use super::{At, Block, BlockKind, Boards, SupplyTag};
use crate::workspace::query::stated;
use erc_analysis::names::base;
use erc_model::class::DiodeKind;
use erc_model::{NetId, PartClass, Subject};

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
        What::Own(_) | What::Sheet(_) | What::Root(_) => None,
    };
    let sheet = match draft.what {
        What::Sheet(sheet) | What::Root(sheet) => Some((draft.board, sheet)),
        What::Function((board, part)) | What::Part((board, part)) => {
            Some((board, boards.board(board).part(part).sheet))
        }
        What::Own(_) => None,
    };
    let def = match draft.what {
        What::Own(name) => Some(own.blocks[name].def),
        _ => None,
    };
    let said_kind = def.and_then(|d| d.kind);
    let said_text = def.and_then(|d| d.text.clone());
    let mut parts: Vec<_> = draft.parts.iter().map(|p| boards.named(*p)).collect();
    parts.sort_by(|x, y| erc_model::natural_cmp(&x.name, &y.name));
    Block {
        id: draft.id.clone(),
        parent: draft.parent.map(|at| reduced.drafts[at].id.clone()),
        board: selected
            .snapshot
            .item(Subject::Board(draft.board))
            .expect("the board is of the snapshot's design"),
        kind: said_kind.unwrap_or_else(|| kind(boards, draft)),
        title: title(boards, draft),
        text: said_text.or_else(|| main.and_then(|main| text(boards, main))),
        own_name: match draft.what {
            What::Own(name) => Some(name.to_owned()),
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
        What::Own(name) => name.to_owned(),
        What::Sheet(sheet) => b.sheet(sheet).name.clone(),
        What::Root(_) => b.name.clone(),
        What::Function((board, part)) | What::Part((board, part)) => {
            let part = boards.board(board).part(part);
            match part.field("Value").and_then(stated) {
                Some(value) => format!("{} {value}", part.designator),
                None => part.designator.clone(),
            }
        }
    }
}

/// The kind of the main part; of a sheet, that of its part with the most pins
fn kind(boards: &Boards<'_>, draft: &Draft<'_>) -> BlockKind {
    if let What::Function(main) | What::Part(main) = draft.what {
        return part_kind(boards, main);
    }
    let pins = |at: &At| boards.board(at.0).part(at.1).pins.len();
    let parts = draft.parts.iter().map(|at| (part_kind(boards, *at), at));
    let ics = parts.filter(|(kind, at)| {
        !matches!(kind, BlockKind::Other | BlockKind::Connector) || boards.class(**at).is_ic()
    });
    let largest = ics.max_by_key(|(_, at)| (pins(at), std::cmp::Reverse(**at)));
    let is_connector = |at: &At| part_kind(boards, *at) == BlockKind::Connector;
    match largest {
        Some((kind, _)) => kind,
        None if draft.parts.iter().any(is_connector) => BlockKind::Connector,
        None => BlockKind::Other,
    }
}

fn part_kind(boards: &Boards<'_>, at: At) -> BlockKind {
    match boards.class(at) {
        PartClass::Mcu | PartClass::Soc | PartClass::Fpga => BlockKind::Mcu,
        PartClass::Regulator { .. } | PartClass::LoadSwitch | PartClass::Battery => {
            BlockKind::Supply
        }
        PartClass::Connector { .. } | PartClass::Mated => BlockKind::Connector,
        PartClass::Transceiver { .. } | PartClass::Translator { .. } | PartClass::Isolator => {
            BlockKind::Interface
        }
        PartClass::Memory { .. } => BlockKind::Memory,
        PartClass::Thermistor { .. } => BlockKind::Sensor,
        PartClass::Fuse { .. }
        | PartClass::Diode {
            kind: Some(DiodeKind::Tvs { .. }),
        } => BlockKind::Protection,
        class if class.is_ic() && says_sensor(boards, at) => BlockKind::Sensor,
        _ => BlockKind::Other,
    }
}

/// Whether the description of a part calls it a sensor: no part class does
fn says_sensor(boards: &Boards<'_>, (board, part): At) -> bool {
    let part = boards.board(board).part(part);
    let text = part.field("Description").unwrap_or_default().to_lowercase();
    ["sensor", "accelerometer", "gyroscope", "magnetometer"]
        .iter()
        .any(|word| text.contains(word))
}

/// `+5V to +3V3` of a converter, else the description of the part
fn text(boards: &Boards<'_>, (board, part): At) -> Option<String> {
    let circuit = boards.on[&board].circuit;
    let id = circuit.part(board, part)?;
    let name = |net: &NetId| base(&circuit.on().net(*net).name).to_owned();
    let mut converters = circuit.analyses.power_tree.of_part(id);
    let makes = converters.find_map(|c| {
        let input = c.power_input.or_else(|| c.inputs.first().copied())?;
        Some(format!("{} to {}", name(&input), name(&c.output?)))
    });
    let part = boards.board(board).part(part);
    makes.or_else(|| part.field("Description").and_then(stated))
}
