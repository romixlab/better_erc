//! What the analyses know of the nets of a circuit: the interface and signal of each, also behind a part that passes
//! it on, and the control pins on the others.
//!
//! The nets on both sides of a series resistor, a choke, a level shifter or an isolator are one interface with one
//! name: that of the side with the controller.

use super::super::HarnessKind;
use crate::workspace::Circuit;
use erc_analysis::bundle::Flow;
use erc_analysis::buses::{Interface, InterfaceKind, MemberRole};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::i2c::Node;
use erc_analysis::names::{base, pair_halves};
use erc_analysis::pins::PinUse;
use erc_model::system::JOIN;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The largest series resistor a signal keeps its name through, Ω
const SERIES_OHMS_MAX: f64 = 1000.0;
/// How many parts in a row a signal keeps its name through
const PASSAGES_MAX: usize = 4;

/// An interface with every net it runs on
pub(super) struct Group {
    pub kind: HarnessKind,
    /// Empty for an interface without a name
    pub name: String,
    /// The part that starts the transfers, or the connector that such a part is behind
    pub host: Option<PartId>,
    /// Whether no other part can be the host: only then does a signal's name tell its direction
    pub is_only_host: bool,
}

/// What a net is known to be on
pub(super) struct Known {
    /// Its place in [`Index::groups`]
    pub group: usize,
    pub signal: String,
    /// The differential pair it is a half of
    pub pair: Option<String>,
    /// The part between it and the net nearer to the host
    pub via: Option<PartId>,
}

/// What a control pin is for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Control {
    pub word: &'static str,
    /// Whether its part reads the signal, else it gives it
    pub is_input: bool,
}

/// A control signal of a net that is on no interface
#[derive(Clone, Copy, Debug)]
pub(super) struct Controlled {
    pub control: Control,
    /// The part between the net and the control pin; `None` for a pin on the net itself
    pub via: Option<PartId>,
}

/// What is known of the nets of a circuit, by the circuit's ids
pub(super) struct Index {
    pub groups: Vec<Group>,
    pub nets: BTreeMap<NetId, Known>,
    pub controls: BTreeMap<NetId, Controlled>,
}

/// An interface as one analysis gives it, on one side of what passes it on
struct Source {
    kind: HarnessKind,
    name: String,
    lines: Vec<(NetId, String)>,
    controllers: BTreeSet<PartId>,
    connectors: BTreeSet<PartId>,
    has_devices: bool,
    /// Programmable parts of which none is known to be the controller, such as two that share a flash
    is_contested: bool,
}

/// A part that passes a signal on to another net
#[derive(Clone, Copy)]
struct Passage {
    to: NetId,
    part: PartId,
    /// Only a differential pair passes: a coupling capacitor or a transformer
    pairs_only: bool,
}

impl Index {
    pub fn of(circuit: &Circuit) -> Index {
        let mut sources = i2c(circuit);
        let buses = sources.len();
        sources.extend(interfaces(circuit));
        let mut own = owners(&sources);
        let pairs = pairs(circuit, &own);
        sources.extend(pairs);
        own = owners(&sources);

        let passages = passages(circuit, &sources, &own);
        let mut roots: Vec<usize> = (0..sources.len()).collect();
        for segment in &circuit.analyses.i2c.same_bus_segments {
            let mut segment = segment.iter().filter(|i| **i < buses);
            if let Some(first) = segment.next() {
                segment.for_each(|other| join(&mut roots, *first, *other));
            }
        }
        for (net, passages) in &passages {
            for passage in passages {
                if let (Some((a, _)), Some((b, _))) = (own.get(net), own.get(&passage.to))
                    && is_joined(&sources[*a], &sources[*b], passage.pairs_only)
                {
                    join(&mut roots, *a, *b);
                }
            }
        }
        let (groups, leads, group_of) = grouped(&sources, &mut roots);
        let spread = Spread {
            circuit,
            sources: &sources,
            own: &own,
            passages: &passages,
            groups: &groups,
            group_of: &group_of,
        };
        let nets = spread.nets(&leads);
        let controls = controls(circuit, &nets, &passages);
        Index {
            groups,
            nets,
            controls,
        }
    }
}

fn i2c(circuit: &Circuit) -> Vec<Source> {
    let analyses = &circuit.analyses;
    let source = |bus: &erc_analysis::i2c::I2cBus| {
        let mut source = Source {
            kind: HarnessKind::I2c,
            name: base(&bus.name).to_owned(),
            lines: vec![(bus.scl, "SCL".to_owned()), (bus.sda, "SDA".to_owned())],
            controllers: BTreeSet::new(),
            connectors: BTreeSet::new(),
            has_devices: false,
            is_contested: false,
        };
        for node in &bus.nodes {
            match node {
                Node::Device(part) if analyses.classes.get(*part).is_programmable() => {
                    source.controllers.insert(*part);
                }
                Node::Device(_) => source.has_devices = true,
                Node::Connector(part) => {
                    source.connectors.insert(*part);
                }
                _ => {}
            }
        }
        source
    };
    analyses.i2c.buses.iter().map(source).collect()
}

fn interfaces(circuit: &Circuit) -> impl Iterator<Item = Source> {
    let interfaces = circuit.analyses.interfaces.interfaces.iter();
    interfaces.map(|interface| {
        let of = |role: MemberRole| {
            let members = interface.members.iter().filter(move |m| m.role == role);
            members.map(|m| m.part)
        };
        let classes = &circuit.analyses.classes;
        let mut members = interface.members.iter();
        let is_programmed = members.any(|m| classes.get(m.part).is_programmable());
        let is_turned = is_named_by_device(circuit, interface);
        let lines = interface.lines.iter().map(|line| {
            let signal = match is_turned {
                true => far_signal(&line.signal),
                false => &line.signal,
            };
            (line.net, signal.to_owned())
        });
        Source {
            kind: HarnessKind::Interface(interface.kind),
            name: interface.name.clone().unwrap_or_default(),
            lines: lines.collect(),
            controllers: of(MemberRole::Controller).collect(),
            connectors: of(MemberRole::Connector).collect(),
            has_devices: of(MemberRole::Device).next().is_some()
                || of(MemberRole::Transceiver).next().is_some(),
            is_contested: of(MemberRole::Controller).next().is_none() && is_programmed,
        }
    })
}

/// Whether the net names of a UART are those of the device: its `TX` is what the controller receives. The pins of
/// the device tell, with an input for what the controller sends.
fn is_named_by_device(circuit: &Circuit, interface: &Interface) -> bool {
    if interface.kind != InterfaceKind::Uart {
        return false;
    }
    let board = circuit.on();
    let classes = &circuit.analyses.classes;
    let devices = interface.members.iter().filter(|m| {
        let class = classes.get(m.part);
        m.role == MemberRole::Device && class.is_ic() && !class.is_programmable()
    });
    // What only passes the signal on has inputs and outputs on either side
    let devices = devices.filter(|m| {
        let class = classes.get(m.part);
        !class.is_translator() && class != PartClass::Isolator
    });
    let devices: BTreeSet<PartId> = devices.map(|m| m.part).collect();
    let mut votes = 0;
    for line in &interface.lines {
        let sends = match line.signal.as_str() {
            "TX" | "RTS" => true,
            "RX" | "CTS" => false,
            _ => continue,
        };
        let pins = board.net(line.net).pins.iter().map(|pin| board.pin(*pin));
        for pin in pins.filter(|pin| devices.contains(&pin.part)) {
            votes += match pin.etype.get().copied().map(Flow::of) {
                Some(Flow::In) if sends => -1,
                Some(Flow::Out) if !sends => -1,
                Some(Flow::In | Flow::Out) => 1,
                Some(Flow::Both) | None => 0,
            };
        }
    }
    votes > 0
}

/// A UART signal as the other end calls it
fn far_signal(signal: &str) -> &str {
    match signal {
        "TX" => "RX",
        "RX" => "TX",
        "RTS" => "CTS",
        "CTS" => "RTS",
        other => other,
    }
}

/// The differential pairs among the signals that no interface has
fn pairs(circuit: &Circuit, own: &BTreeMap<NetId, (usize, usize)>) -> Vec<Source> {
    let power = &circuit.analyses.power;
    // Every half ends in one of these; the others only cost time
    let may_be_half = |name: &str| {
        let ends = ['P', 'N', 'M', 'H', 'L', '+', '-'];
        name.split(JOIN)
            .any(|n| n.to_ascii_uppercase().ends_with(ends))
    };
    let nets = circuit.design.board(circuit.board).nets.iter().enumerate();
    let candidates: Vec<(NetId, &str)> = nets
        .map(|(i, net)| (NetId::from_index(i), net))
        .filter(|(id, net)| net.pins.len() > 1 && !power.is_power_net(*id) && !own.contains_key(id))
        .map(|(id, net)| (id, net.name.as_str()))
        .filter(|(_, name)| may_be_half(name))
        .collect();
    let names: Vec<&str> = candidates.iter().map(|(_, name)| *name).collect();
    let (pairs, _) = pair_halves(&names);
    let source = |pair: erc_analysis::names::Pair| Source {
        kind: HarnessKind::Pair,
        lines: vec![
            (candidates[pair.pos].0, format!("{}+", pair.base)),
            (candidates[pair.neg].0, format!("{}-", pair.base)),
        ],
        name: pair.base,
        controllers: BTreeSet::new(),
        connectors: BTreeSet::new(),
        has_devices: false,
        is_contested: false,
    };
    pairs.into_iter().map(source).collect()
}

/// The source and the line in it that has each net, the first one
fn owners(sources: &[Source]) -> BTreeMap<NetId, (usize, usize)> {
    let mut out = BTreeMap::new();
    for (i, source) in sources.iter().enumerate() {
        for (line, (net, _)) in source.lines.iter().enumerate() {
            out.entry(*net).or_insert((i, line));
        }
    }
    out
}

/// The parts that pass a signal on, by the net on either side of them
fn passages(
    circuit: &Circuit,
    sources: &[Source],
    own: &BTreeMap<NetId, (usize, usize)>,
) -> BTreeMap<NetId, Vec<Passage>> {
    let power = &circuit.analyses.power;
    // A termination resistor is between two signals of one interface, and passes neither on
    let is_across = |edge: &Edge| match (own.get(&edge.a), own.get(&edge.b)) {
        (Some((a, x)), Some((b, y))) => {
            a == b && sources[*a].lines[*x].1 != sources[*b].lines[*y].1
        }
        _ => false,
    };
    let mut out: BTreeMap<NetId, Vec<Passage>> = BTreeMap::new();
    for edge in &circuit.analyses.conduction.edges {
        let is_power = power.is_power_net(edge.a) || power.is_power_net(edge.b);
        let Some(pairs_only) = passes(circuit, edge).filter(|_| !is_power) else {
            continue;
        };
        if edge.a == edge.b || is_across(edge) {
            continue;
        }
        for net in [edge.a, edge.b] {
            out.entry(net).or_default().push(Passage {
                to: edge.far(net),
                part: edge.part,
                pairs_only,
            });
        }
    }
    for (part, [a, b]) in choked(circuit, sources, own) {
        for (net, to) in [(a, b), (b, a)] {
            out.entry(net).or_default().push(Passage {
                to,
                part,
                pairs_only: true,
            });
        }
    }
    out
}

/// The nets on both sides of the chokes whose windings the symbol does not tell: one half of a pair in, the
/// same half out
fn choked(
    circuit: &Circuit,
    sources: &[Source],
    own: &BTreeMap<NetId, (usize, usize)>,
) -> Vec<(PartId, [NetId; 2])> {
    let analyses = &circuit.analyses;
    let board = circuit.on();
    let edges = analyses.conduction.edges.iter();
    let known: BTreeSet<PartId> = edges.map(|e| e.part).collect();
    let mut out = Vec::new();
    for index in 0..board.parts.len() {
        let part = PartId::from_index(index);
        let class = analyses.classes.get(part);
        let is_choke = matches!(class, PartClass::Inductor | PartClass::FerriteBead);
        if !is_choke || known.contains(&part) {
            continue;
        }
        let pins = board.part(part).pins.iter();
        let nets: BTreeSet<NetId> = pins.filter_map(|p| board.pin(*p).net).collect();
        for half in ['+', '-'] {
            let ends = nets.iter().filter_map(|net| {
                let (source, line) = own.get(net)?;
                let signal = &sources[*source].lines[*line].1;
                signal.ends_with(half).then_some((*net, *source))
            });
            if let [(a, on), (b, other)] = ends.collect::<Vec<_>>()[..]
                && on != other
            {
                out.push((part, [a, b]));
            }
        }
    }
    out
}

/// Whether a part passes a signal on as the same one: `Some(true)` when it does so for a differential pair only
pub(super) fn passes(circuit: &Circuit, edge: &Edge) -> Option<bool> {
    let analyses = &circuit.analyses;
    let same = match edge.element {
        Element::Resistor(ohms) => ohms.is_some_and(|r| r <= SERIES_OHMS_MAX),
        Element::Inductor
        | Element::Ferrite
        | Element::Short
        | Element::Fuse
        | Element::Buffered
        | Element::Isolated => true,
        // A mux and an analog switch choose between signals
        Element::PassGate => analyses.classes.get(edge.part).is_translator(),
        // A level shifter has its gate on a rail; a transistor that a signal turns on is a switch
        Element::Transistor { control } => control.is_some_and(|gate| analyses.power.is_rail(gate)),
        Element::Capacitor(_) | Element::Coupled => return Some(true),
        Element::Diode
        | Element::Zener
        | Element::Clamp
        | Element::BodyDiode
        | Element::Switch
        | Element::Inner => false,
    };
    same.then_some(false)
}

/// Whether two interfaces with a passage between them are one
fn is_joined(a: &Source, b: &Source, pairs_only: bool) -> bool {
    let family = |kind: HarnessKind| match kind {
        HarnessKind::Interface(InterfaceKind::Qspi) => HarnessKind::Interface(InterfaceKind::Spi),
        other => other,
    };
    let is_same = family(a.kind) == family(b.kind)
        || a.kind == HarnessKind::Pair
        || b.kind == HarnessKind::Pair;
    is_same && (!pairs_only || (has_pairs(a.kind) && has_pairs(b.kind)))
}

fn has_pairs(kind: HarnessKind) -> bool {
    use InterfaceKind::{HighSpeed, Mipi, Usb};
    matches!(
        kind,
        HarnessKind::Pair | HarnessKind::Interface(HighSpeed | Mipi | Usb)
    )
}

fn root(roots: &mut [usize], mut i: usize) -> usize {
    while roots[i] != i {
        roots[i] = roots[roots[i]];
        i = roots[i];
    }
    i
}

fn join(roots: &mut [usize], a: usize, b: usize) {
    let (a, b) = (root(roots, a), root(roots, b));
    roots[a.max(b)] = a.min(b);
}

/// The groups of joined sources, the source that names each, and the group of each source
fn grouped(sources: &[Source], roots: &mut [usize]) -> (Vec<Group>, Vec<usize>, Vec<usize>) {
    let mut sets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..sources.len() {
        let root = root(roots, i);
        sets.entry(root).or_default().push(i);
    }
    let mut groups = Vec::new();
    let mut leads = Vec::new();
    let mut group_of = vec![0; sources.len()];
    for set in sets.into_values() {
        for i in &set {
            group_of[*i] = groups.len();
        }
        let rank = |i: &usize| {
            let source = &sources[*i];
            let is_pair = source.kind == HarnessKind::Pair;
            (source.controllers.is_empty(), is_pair, *i)
        };
        let lead = set.iter().copied().min_by_key(rank);
        let lead = lead.expect("a set of sources has a member");
        let (host, is_only_host) = host(sources, &set, lead);
        groups.push(Group {
            kind: sources[lead].kind,
            name: sources[lead].name.clone(),
            host,
            is_only_host,
        });
        leads.push(lead);
    }
    (groups, leads, group_of)
}

/// The part a group of sources is run from, and whether no other can be it
fn host(sources: &[Source], set: &[usize], lead: usize) -> (Option<PartId>, bool) {
    let of = |parts: fn(&Source) -> &BTreeSet<PartId>| -> BTreeSet<PartId> {
        let all = set.iter().flat_map(|i| parts(&sources[*i]));
        all.copied().collect()
    };
    let controllers = of(|s| &s.controllers);
    let connectors = of(|s| &s.connectors);
    let only = |parts: &BTreeSet<PartId>| parts.first().copied().filter(|_| parts.len() == 1);
    let kind = sources[lead].kind;
    // The probe on the connector runs a debug port, never the controller on the board
    if kind == HarnessKind::Interface(InterfaceKind::Debug)
        && let Some(connector) = only(&connectors)
    {
        return (Some(connector), true);
    }
    if let Some(first) = sources[lead].controllers.first() {
        return (Some(*first), controllers.len() == 1);
    }
    if set.iter().any(|i| sources[*i].is_contested) {
        return (None, false);
    }
    // Neither end of these is the host by what else is on them
    let is_equal = matches!(
        kind,
        HarnessKind::Interface(InterfaceKind::Uart | InterfaceKind::Usb)
    );
    let has_devices = set.iter().any(|i| sources[*i].has_devices);
    let behind = only(&connectors).filter(|_| has_devices && !is_equal);
    (behind, behind.is_some())
}

/// Takes the names of the lines from the host on over the passages
struct Spread<'a> {
    circuit: &'a Circuit,
    sources: &'a [Source],
    own: &'a BTreeMap<NetId, (usize, usize)>,
    passages: &'a BTreeMap<NetId, Vec<Passage>>,
    groups: &'a [Group],
    group_of: &'a [usize],
}

impl Spread<'_> {
    fn nets(&self, leads: &[usize]) -> BTreeMap<NetId, Known> {
        let board = self.circuit.design.board(self.circuit.board);
        let at_host = |source: usize, net: NetId| {
            let host = self.groups[self.group_of[source]].host;
            let mut pins = board.net(net).pins.iter();
            host.is_some_and(|host| pins.any(|pin| board.pin(*pin).part == host))
        };
        let is_lead = |source: usize| leads[self.group_of[source]] == source;
        // The nets at the host first, then the others of the source that names the group, then what is left
        let rounds: [&dyn Fn(usize, NetId) -> bool; 3] =
            [&at_host, &|source, _| is_lead(source), &|_, _| true];
        let mut out = BTreeMap::new();
        for takes in rounds {
            let mut queue = VecDeque::new();
            for (net, (source, line)) in self.own {
                if out.contains_key(net) || !takes(*source, *net) {
                    continue;
                }
                let signal = &self.sources[*source].lines[*line].1;
                out.insert(*net, self.known(self.group_of[*source], signal, None));
                queue.push_back((*net, 0));
            }
            self.on(&mut out, queue);
        }
        out
    }

    fn on(&self, out: &mut BTreeMap<NetId, Known>, mut queue: VecDeque<(NetId, usize)>) {
        while let Some((net, steps)) = queue.pop_front() {
            if steps == PASSAGES_MAX {
                continue;
            }
            let (group, signal) = (out[&net].group, out[&net].signal.clone());
            for passage in self.passages.get(&net).into_iter().flatten() {
                let owner = self.own.get(&passage.to);
                let is_other = owner.is_some_and(|(source, _)| self.group_of[*source] != group);
                let is_kept_off = passage.pairs_only && !has_pairs(self.groups[group].kind);
                if is_other || is_kept_off || out.contains_key(&passage.to) {
                    continue;
                }
                out.insert(passage.to, self.known(group, &signal, Some(passage.part)));
                queue.push_back((passage.to, steps + 1));
            }
        }
    }

    fn known(&self, group: usize, signal: &str, via: Option<PartId>) -> Known {
        Known {
            group,
            signal: signal.to_owned(),
            pair: pair_of(self.groups[group].kind, signal),
            via,
        }
    }
}

/// What the pair is called that a signal is a half of
fn pair_of(kind: HarnessKind, signal: &str) -> Option<String> {
    let pair = match (kind, signal) {
        (HarnessKind::Interface(InterfaceKind::Can), "CAN_H" | "CAN_L") => "CAN",
        (HarnessKind::Interface(InterfaceKind::Rs485), "A" | "B") => "A/B",
        (HarnessKind::Interface(InterfaceKind::Rs485), "Y" | "Z") => "Y/Z",
        _ => signal.strip_suffix(['+', '-'])?,
    };
    Some(pair.to_owned())
}

/// What the pins of the nets without an interface control, also one passage away
fn controls(
    circuit: &Circuit,
    known: &BTreeMap<NetId, Known>,
    passages: &BTreeMap<NetId, Vec<Passage>>,
) -> BTreeMap<NetId, Controlled> {
    let board = circuit.design.board(circuit.board);
    let mut direct: BTreeMap<NetId, Control> = BTreeMap::new();
    for (i, net) in board.nets.iter().enumerate() {
        let id = NetId::from_index(i);
        if known.contains_key(&id) || circuit.analyses.power.is_power_net(id) {
            continue;
        }
        let pins = net.pins.iter().filter_map(|pin| control(circuit, *pin));
        if let Some(control) = pins.min_by_key(|c| !c.is_input) {
            direct.insert(id, control);
        }
    }
    let mut out: BTreeMap<NetId, Controlled> = BTreeMap::new();
    for (net, control) in &direct {
        let control = *control;
        out.insert(*net, Controlled { control, via: None });
        for passage in passages.get(net).into_iter().flatten() {
            let is_free = !passage.pairs_only
                && !direct.contains_key(&passage.to)
                && !known.contains_key(&passage.to);
            if is_free {
                let via = Some(passage.part);
                let behind = Controlled { control, via };
                out.entry(passage.to).or_insert(behind);
            }
        }
    }
    out
}

/// What a pin of the circuit controls, as the pin model says; `None` for a pin that carries data
pub(super) fn control(circuit: &Circuit, pin: PinId) -> Option<Control> {
    let analyses = &circuit.analyses;
    let of_board = circuit.design.board(circuit.board).pin(pin);
    let (word, is_input) = match analyses.pins.what(pin)? {
        PinUse::Reset { .. } => ("RST", true),
        PinUse::Strap if of_board.name.to_ascii_uppercase().contains("BOOT") => ("BOOT", true),
        // Another function on a pin of a controller is one it can have, not one it has
        _ if analyses.classes.get(of_board.part).is_programmable() => return None,
        PinUse::Enable { .. } => ("EN", true),
        PinUse::OutputEnable { .. } => ("OE", true),
        PinUse::ChipSelect { .. } => ("CS", true),
        PinUse::WriteProtect { .. } => ("WP", true),
        PinUse::Hold { .. } => ("HOLD", true),
        PinUse::Standby { .. } => ("STBY", true),
        PinUse::Mode => ("MODE", true),
        PinUse::Direction => ("DIR", true),
        PinUse::PowerGood => ("PG", false),
        PinUse::Interrupt => ("INT", false),
        _ => return None,
    };
    Some(Control { word, is_input })
}
