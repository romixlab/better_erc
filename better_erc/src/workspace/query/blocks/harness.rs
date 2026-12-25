//! The nets between two blocks as one line (VIEW-61): interfaces the analyses know, buses by name, the supplies, and
//! the other signals together. A connector pair of two linked boards is a harness too.
//!
//! A net that reaches more than two blocks runs from one of them, the controller or the driver, to each other one: a
//! line between every two would hide what is on it.

use super::reduce::Reduced;
use super::{
    At, BlockId, Boards, Harness, HarnessFlow, HarnessId, HarnessKind, HarnessLine, SupplyTag,
};
use crate::lookup::NetPower;
use crate::workspace::Circuit;
use crate::workspace::query::Named;
use erc_analysis::bundle::{Flow, Relation, bus_name, key};
use erc_analysis::buses::MemberRole;
use erc_analysis::names::base;
use erc_model::{BoardId, BoardLink, EcadPinType, NetId, PartId, PinId, Subject, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

/// The least nets with a run of numbers that are a bus
const BUS_NETS_MIN: usize = 3;

/// The lines of a harness while they are collected, by the blocks at its ends, its kind and its name
type Bundles = BTreeMap<(usize, usize, HarnessKind, String), Vec<HarnessLine>>;

/// The harnesses between the closed blocks
pub(super) fn harnesses(boards: &Boards<'_>, reduced: &Reduced<'_>) -> Vec<Harness> {
    let mut bundles = Bundles::new();
    for board in boards.on.keys() {
        on_board(boards, reduced, *board, &mut bundles);
    }
    let mut bundles = with_buses(bundles);
    for link in &boards.selected.snapshot.design.links {
        linked(boards, reduced, link, &mut bundles);
    }
    let id = |at: usize| reduced.drafts[at].id.clone();
    bundles
        .into_iter()
        .map(|((a, b, kind, name), lines)| harness(id(a), id(b), kind, name, lines))
        .collect()
}

fn harness(
    a: BlockId,
    b: BlockId,
    kind: HarnessKind,
    name: String,
    mut lines: Vec<HarnessLine>,
) -> Harness {
    lines.sort_by(|x, y| natural_cmp(&x.net.name, &y.net.name));
    let id = HarnessId(format!("{a} | {b} | {} {name}", kind.name()));
    let name = match (kind, &lines[..]) {
        (HarnessKind::Signals | HarnessKind::Supply, [one]) => base(&one.net.name).to_owned(),
        (HarnessKind::Signals, _) => format!("{} signals", lines.len()),
        (HarnessKind::Supply, _) => format!("{} supplies", lines.len()),
        _ if name.is_empty() => kind.name().to_owned(),
        _ => name,
    };
    Harness {
        id,
        a,
        b,
        kind,
        name,
        flow: together(lines.iter().map(|l| l.flow)),
        lines,
    }
}

/// What a net is known to be on
struct Known {
    kind: HarnessKind,
    /// Empty for an interface without a name
    name: String,
    signal: String,
    controller: Option<At>,
}

/// The nets of the recognised interfaces, by the ids of the circuit
fn known(circuit: &Circuit) -> BTreeMap<NetId, Known> {
    let at = |part: PartId| match circuit.origin(Subject::Part(circuit.board, part)) {
        Subject::Part(board, part) => Some((board, part)),
        _ => None,
    };
    let mut out = BTreeMap::new();
    for bus in &circuit.analyses.i2c.buses {
        for (net, signal) in [(bus.scl, "SCL"), (bus.sda, "SDA")] {
            let line = Known {
                kind: HarnessKind::I2c,
                name: base(&bus.name).to_owned(),
                signal: signal.to_owned(),
                controller: None,
            };
            out.entry(net).or_insert(line);
        }
    }
    for interface in &circuit.analyses.interfaces.interfaces {
        let mut members = interface.members.iter();
        let controller = members.find(|m| m.role == MemberRole::Controller);
        let controller = controller.and_then(|m| at(m.part));
        for line in &interface.lines {
            let known = Known {
                kind: HarnessKind::Interface(interface.kind),
                name: interface.name.clone().unwrap_or_default(),
                signal: line.signal.clone(),
                controller,
            };
            out.entry(line.net).or_insert(known);
        }
    }
    out
}

/// The pins of a net in one block
#[derive(Default)]
struct End {
    pins: Vec<PinId>,
    drives: bool,
    listens: bool,
    /// A pin that does both
    talks: bool,
    /// A pin of a controller
    controls: bool,
}

impl End {
    fn add(&mut self, id: PinId, etype: Option<EcadPinType>) {
        self.pins.push(id);
        match etype.map(Flow::of) {
            Some(Flow::Out) => self.drives = true,
            Some(Flow::In) => self.listens = true,
            Some(Flow::Both) => {
                let both = [EcadPinType::Bidirectional, EcadPinType::TriState];
                self.talks |= etype.is_some_and(|t| both.contains(&t));
            }
            None => {}
        }
    }

    fn only_drives(&self) -> bool {
        self.drives && !self.listens && !self.talks
    }

    fn only_listens(&self) -> bool {
        self.listens && !self.drives && !self.talks
    }
}

fn flow(a: &End, b: &End) -> HarnessFlow {
    let to = |x: &End, y: &End| {
        (x.only_drives() && !y.only_drives()) || (y.only_listens() && !x.only_listens())
    };
    if to(a, b) {
        HarnessFlow::AToB
    } else if to(b, a) {
        HarnessFlow::BToA
    } else if a.talks || b.talks {
        HarnessFlow::Both
    } else {
        HarnessFlow::Unknown
    }
}

/// The flow of lines side by side; one that is not known does not count
fn together(flows: impl Iterator<Item = HarnessFlow>) -> HarnessFlow {
    let known = flows.filter(|f| *f != HarnessFlow::Unknown);
    known
        .reduce(|x, y| if x == y { x } else { HarnessFlow::Both })
        .unwrap_or_default()
}

fn turned(flow: HarnessFlow) -> HarnessFlow {
    match flow {
        HarnessFlow::AToB => HarnessFlow::BToA,
        HarnessFlow::BToA => HarnessFlow::AToB,
        other => other,
    }
}

/// The closed blocks on a net of a board, with its pins there
fn ends(
    boards: &Boards<'_>,
    reduced: &Reduced<'_>,
    board: BoardId,
    net: NetId,
) -> BTreeMap<usize, End> {
    let b = boards.board(board);
    let mut out: BTreeMap<usize, End> = BTreeMap::new();
    for id in &b.net(net).pins {
        let pin = b.pin(*id);
        if let Some(at) = reduced.shown.get(&(board, pin.part)) {
            let end = out.entry(*at).or_default();
            end.add(*id, pin.etype.get().copied());
            end.controls |= boards.class((board, pin.part)).is_programmable();
        }
    }
    out
}

fn on_board(boards: &Boards<'_>, reduced: &Reduced<'_>, board: BoardId, bundles: &mut Bundles) {
    let circuit = boards.on[&board].circuit;
    let known = known(circuit);
    for index in 0..boards.board(board).nets.len() {
        let net = NetId::from_index(index);
        let ends = ends(boards, reduced, board, net);
        let Some(joined) = circuit.net(board, net).filter(|_| ends.len() > 1) else {
            continue;
        };
        let carries = carries(circuit, joined);
        if carries == NetPower::Ground {
            continue;
        }
        let known = known.get(&joined).filter(|_| !carries.is_power());
        let hub = match known.and_then(|k| reduced.shown.get(&k.controller?)) {
            Some(at) if ends.contains_key(at) => *at,
            _ if carries.is_power() => source(boards, reduced, board, joined, &ends),
            _ => driver(&ends),
        };
        let (kind, name, signal) = match known {
            Some(k) => (k.kind, k.name.clone(), Some(k.signal.clone())),
            None if carries.is_power() => (HarnessKind::Supply, String::new(), None),
            None => (HarnessKind::Signals, String::new(), None),
        };
        for other in ends.keys().filter(|at| **at != hub) {
            let (a, b) = (hub.min(*other), hub.max(*other));
            let line = HarnessLine {
                net: net_named(boards, board, net),
                far: None,
                members: members(boards, circuit, joined),
                signal: signal.clone(),
                carries,
                flow: match kind {
                    HarnessKind::Supply if hub == a => HarnessFlow::AToB,
                    HarnessKind::Supply => HarnessFlow::BToA,
                    _ => flow(&ends[&a], &ends[&b]),
                },
                a: pins(boards, board, &ends[&a].pins),
                b: pins(boards, board, &ends[&b].pins),
            };
            bundles
                .entry((a, b, kind, name.clone()))
                .or_default()
                .push(line);
        }
    }
}

fn carries(circuit: &Circuit, net: NetId) -> NetPower {
    let power = &circuit.analyses.power;
    if power.is_ground(net) {
        NetPower::Ground
    } else if power.is_power_net(net) {
        NetPower::Rail {
            volts: circuit.analyses.power_tree.volts(net),
        }
    } else {
        NetPower::Signal
    }
}

fn net_named(boards: &Boards<'_>, board: BoardId, net: NetId) -> Named {
    let name = &boards.board(board).net(net).name;
    boards.selected.item_named(Subject::Net(board, net), name)
}

fn members(boards: &Boards<'_>, circuit: &Circuit, net: NetId) -> Vec<crate::workspace::ItemRef> {
    let members = circuit.members(net).iter();
    members
        .filter_map(|(board, net)| boards.selected.snapshot.item(Subject::Net(*board, *net)))
        .collect()
}

fn pins(boards: &Boards<'_>, board: BoardId, ids: &[PinId]) -> Vec<Named> {
    let b = boards.board(board);
    let named = ids.iter().map(|id| {
        let subject = Subject::Pin(board, *id);
        boards.selected.item_named(subject, &b.pin_name(*id))
    });
    named.collect()
}

/// The block a signal runs from: the only one that drives it, else the only controller, else the one with the most pins
/// on it
fn driver(ends: &BTreeMap<usize, End>) -> usize {
    let mut drivers = ends.iter().filter(|(_, e)| e.only_drives());
    if let (Some((at, _)), None) = (drivers.next(), drivers.next()) {
        return *at;
    }
    let mut controllers = ends.iter().filter(|(_, e)| e.controls);
    if let (Some((at, _)), None) = (controllers.next(), controllers.next()) {
        return *at;
    }
    most_pins(ends)
}

fn most_pins(ends: &BTreeMap<usize, End>) -> usize {
    let most = ends
        .iter()
        .max_by_key(|(at, e)| (e.pins.len(), std::cmp::Reverse(**at)));
    *most.expect("a net between blocks has an end").0
}

/// The parts of a board that bring a rail of its circuit up: converters, connectors and batteries
fn makers(circuit: &Circuit, board: BoardId, net: NetId) -> BTreeSet<At> {
    let analyses = &circuit.analyses;
    let converters = analyses.power_tree.converters.iter();
    let converters = converters.filter(|c| c.output == Some(net)).map(|c| c.part);
    let sources = analyses.power_states.sources.iter();
    let sources = sources.filter(|s| s.nets.contains(&net)).map(|s| s.part);
    let parts = converters.chain(sources).filter_map(|part| {
        match circuit.origin(Subject::Part(circuit.board, part)) {
            Subject::Part(on, part) if on == board => Some((on, part)),
            _ => None,
        }
    });
    parts.collect()
}

/// The block a rail runs from: the first that makes it, else the one with the most pins on it
fn source(
    boards: &Boards<'_>,
    reduced: &Reduced<'_>,
    board: BoardId,
    net: NetId,
    ends: &BTreeMap<usize, End>,
) -> usize {
    let makers = makers(boards.on[&board].circuit, board, net);
    let mut blocks = makers.iter().filter_map(|m| reduced.shown.get(m));
    let found = blocks.find(|at| ends.contains_key(at));
    found.copied().unwrap_or_else(|| most_pins(ends))
}

/// The rails at each closed block, by its place among the drafts
pub(super) fn supplies(
    boards: &Boards<'_>,
    reduced: &Reduced<'_>,
) -> BTreeMap<usize, Vec<SupplyTag>> {
    let mut out: BTreeMap<usize, Vec<SupplyTag>> = BTreeMap::new();
    for (board, on) in &boards.on {
        for index in 0..boards.board(*board).nets.len() {
            let net = NetId::from_index(index);
            let Some(joined) = on.circuit.net(*board, net) else {
                continue;
            };
            let NetPower::Rail { volts } = carries(on.circuit, joined) else {
                continue;
            };
            let makers = makers(on.circuit, *board, joined);
            let makers = makers.iter().filter_map(|m| reduced.shown.get(m));
            let makers: BTreeSet<usize> = makers.copied().collect();
            for at in ends(boards, reduced, *board, net).into_keys() {
                out.entry(at).or_default().push(SupplyTag {
                    net: net_named(boards, *board, net),
                    volts,
                    is_source: makers.contains(&at),
                });
            }
        }
    }
    for tags in out.values_mut() {
        tags.sort_by(|x, y| {
            let by_role = y.is_source.cmp(&x.is_source);
            by_role.then_with(|| natural_cmp(&x.net.name, &y.net.name))
        });
    }
    out
}

/// Takes the nets with a run of numbers out of the other signals: a bus each
fn with_buses(bundles: Bundles) -> Bundles {
    let mut out = Bundles::new();
    for ((a, b, kind, name), lines) in bundles {
        if kind != HarnessKind::Signals {
            out.entry((a, b, kind, name)).or_default().extend(lines);
            continue;
        }
        let mut runs: BTreeMap<Option<String>, Vec<HarnessLine>> = BTreeMap::new();
        for line in lines {
            let stem = key(Relation::Index, base(&line.net.name));
            runs.entry(stem).or_default().push(line);
        }
        for (stem, lines) in runs {
            let place = if stem.is_some() && lines.len() >= BUS_NETS_MIN {
                let names: Vec<&str> = lines.iter().map(|l| base(&l.net.name)).collect();
                (a, b, HarnessKind::Bus, bus_name(&names))
            } else {
                (a, b, HarnessKind::Signals, String::new())
            };
            out.entry(place).or_default().extend(lines);
        }
    }
    out
}

/// A connector pair of two boards as a harness, with every net that goes over it
fn linked(boards: &Boards<'_>, reduced: &Reduced<'_>, link: &BoardLink, bundles: &mut Bundles) {
    let block = |at: &At| reduced.shown.get(at).copied();
    let (Some(host), Some(far)) = (block(&link.a), block(&link.b)) else {
        return;
    };
    let design = &boards.selected.snapshot.design;
    let circuit = boards.on[&link.a.0].circuit;
    let mut by_nets: BTreeMap<(NetId, NetId), [Vec<PinId>; 2]> = BTreeMap::new();
    for (a, b) in link.pairs(design) {
        let nets = (
            design.board(link.a.0).pin(a).net,
            design.board(link.b.0).pin(b).net,
        );
        if let (Some(on_host), Some(on_far)) = nets {
            let pins = by_nets.entry((on_host, on_far)).or_default();
            pins[0].push(a);
            pins[1].push(b);
        }
    }
    let known = known(circuit);
    let is_turned = host > far;
    let lines = by_nets.into_iter().filter_map(|((on_host, on_far), at)| {
        let joined = circuit.net(link.a.0, on_host)?;
        let ends = at.map(|pins| {
            let mut end = End::default();
            end.pins = pins;
            end
        });
        let mut line = HarnessLine {
            net: net_named(boards, link.a.0, on_host),
            far: Some(net_named(boards, link.b.0, on_far)),
            members: members(boards, circuit, joined),
            signal: known.get(&joined).map(|k| k.signal.clone()),
            carries: carries(circuit, joined),
            flow: flow(&ends[0], &ends[1]),
            a: pins(boards, link.a.0, &ends[0].pins),
            b: pins(boards, link.b.0, &ends[1].pins),
        };
        if is_turned {
            std::mem::swap(&mut line.a, &mut line.b);
            line.flow = turned(line.flow);
            line.far = Some(std::mem::replace(&mut line.net, line.far.take()?));
        }
        Some(line)
    });
    let lines: Vec<HarnessLine> = lines.collect();
    let [a, b] = if is_turned {
        [link.b, link.a]
    } else {
        [link.a, link.b]
    };
    let name = |(board, part): At| design.board(board).part(part).designator.clone();
    let name = format!("{} to {}", name(a), name(b));
    if !lines.is_empty() {
        let place = (host.min(far), host.max(far), HarnessKind::Link, name);
        bundles.entry(place).or_default().extend(lines);
    }
}
