//! Which part a block is made around, and which of them a passive, a diode or a transistor serves.

use super::{At, Boards, LeftoverReason};
use erc_model::{BoardId, NetId, PartClass, PartId, Subject};
use std::collections::BTreeMap;

/// A net with more pins than this ties nothing to one part: it goes everywhere
const NET_PINS_MAX: usize = 24;

/// How many parts away from a main part another one is still taken along
const STEPS_MAX: usize = 6;

/// Whom each part serves: itself for a main part, or why it is in no block
pub(super) type Served = BTreeMap<At, Result<At, LeftoverReason>>;

/// Whether a block is made around a part of this class
fn is_main(class: PartClass, pins: usize) -> bool {
    const UNKNOWN_PINS_MIN: usize = 4;
    class.is_ic()
        || class.is_connector()
        || class.is_switch()
        || matches!(
            class,
            PartClass::Mated
                | PartClass::Battery
                | PartClass::Relay
                | PartClass::SolidStateRelay
                | PartClass::Motor
                | PartClass::Solenoid
                | PartClass::Transformer
        )
        || (class == PartClass::Unknown && pins >= UNKNOWN_PINS_MIN)
}

/// Why a part is in no function and no box of its own, whatever its nets
pub(super) fn left_out(boards: &Boards<'_>, at: At) -> Option<LeftoverReason> {
    let (board, id) = at;
    if boards.class(at).is_mechanical() {
        return Some(LeftoverReason::Mechanical);
    }
    if !boards.board(board).is_component(id) {
        return Some(LeftoverReason::NotOnBoard);
    }
    let circuit = boards.on[&board].circuit;
    let part = circuit.part(board, id)?;
    (!circuit.on().fitted(part, circuit.variant)).then_some(LeftoverReason::NotFitted)
}

/// Finds whom each part serves: by its role where the analysis of passives has one, else by the signals they share
pub(super) fn served(boards: &Boards<'_>) -> Served {
    let mut out = Served::new();
    let mut open: Vec<At> = Vec::new();
    for at in boards.parts() {
        let pins = boards.board(at.0).part(at.1).pins.len();
        if let Some(reason) = left_out(boards, at) {
            out.insert(at, Err(reason));
        } else if is_main(boards.class(at), pins) {
            out.insert(at, Ok(at));
        } else if boards.class(at) == PartClass::TestPoint {
            out.insert(at, Err(LeftoverReason::TestPoint));
        } else {
            open.push(at);
        }
    }
    open.retain(|at| {
        let main = by_role(boards, *at).filter(|main| out.get(main) == Some(&Ok(*main)));
        if let Some(main) = main {
            out.insert(*at, Ok(main));
        }
        main.is_none()
    });
    for _ in 0..STEPS_MAX {
        let found: Vec<(At, At)> = open
            .iter()
            .filter_map(|at| Some((*at, by_signals(boards, &out, *at)?)))
            .collect();
        if found.is_empty() {
            break;
        }
        out.extend(found.into_iter().map(|(at, main)| (at, Ok(main))));
        open.retain(|at| !out.contains_key(at));
    }
    let left = open.into_iter().map(|at| (at, Err(why_none(boards, at))));
    out.extend(left);
    out
}

/// The part that a passive serves by its role, on the same board
fn by_role(boards: &Boards<'_>, (board, part): At) -> Option<At> {
    let circuit = boards.on[&board].circuit;
    let roles = &circuit.analyses.passive_roles;
    let facts = roles.get(circuit.part(board, part)?).iter();
    let mut mains = facts.filter_map(|f| {
        let subject = Subject::Part(circuit.board, f.value.part?);
        match circuit.origin(subject) {
            Subject::Part(on, main) if on == board => Some((on, main)),
            _ => None,
        }
    });
    mains.next()
}

/// The nets of a part that are neither supply nor ground
fn signals(boards: &Boards<'_>, (board, part): At) -> Vec<NetId> {
    let b = boards.board(board);
    let nets = b.part(part).pins.iter().filter_map(|p| b.pin(*p).net);
    let mut nets: Vec<NetId> = nets.filter(|n| !is_power(boards, board, *n)).collect();
    nets.sort_unstable();
    nets.dedup();
    nets
}

pub(super) fn is_power(boards: &Boards<'_>, board: BoardId, net: NetId) -> bool {
    let circuit = boards.on[&board].circuit;
    let power = &circuit.analyses.power;
    circuit
        .net(board, net)
        .is_some_and(|n| power.is_power_net(n) || power.is_ground(n))
}

/// The main part that a part shares most signals with, itself or through what serves it; the first on a tie
fn by_signals(boards: &Boards<'_>, served: &Served, at: At) -> Option<At> {
    let b = boards.board(at.0);
    let mut shared: BTreeMap<At, usize> = BTreeMap::new();
    for net in signals(boards, at) {
        let pins = &b.net(net).pins;
        if pins.len() > NET_PINS_MAX {
            continue;
        }
        let mut mains: Vec<At> = pins
            .iter()
            .map(|p| (at.0, b.pin(*p).part))
            .filter(|other| *other != at)
            .filter_map(|other| served.get(&other)?.as_ref().ok().copied())
            .collect();
        mains.sort_unstable();
        mains.dedup();
        for main in mains {
            *shared.entry(main).or_default() += 1;
        }
    }
    let most = shared.values().copied().max()?;
    let name = |part: PartId| b.part(part).designator.as_str();
    let best = shared.into_iter().filter(|(_, count)| *count == most);
    best.map(|(main, _)| main)
        .min_by(|x, y| erc_model::natural_cmp(name(x.1), name(y.1)))
}

fn why_none(boards: &Boards<'_>, at: At) -> LeftoverReason {
    let b = boards.board(at.0);
    let mut nets = b.part(at.1).pins.iter().filter_map(|p| b.pin(*p).net);
    if !nets.any(|n| b.net(n).pins.iter().any(|p| b.pin(*p).part != at.1)) {
        LeftoverReason::Unconnected
    } else if signals(boards, at).is_empty() {
        LeftoverReason::OnlySupplies
    } else {
        LeftoverReason::ServesNothing
    }
}
