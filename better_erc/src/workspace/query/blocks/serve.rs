//! Which part a block is made around, and which of them every other part serves.
//!
//! Main parts are the ICs, connectors, switches and what else a person sees as a thing of its own, a transistor that
//! switches a rail, and a protection IC with several channels. Each other part goes to one of them, by the first rule
//! that fits:
//!
//! 1. what drives the gate of a switched rail goes to that switch
//! 2. protection (TVS, fuse, common-mode choke) goes to the connector it protects
//! 3. a part on supplies only goes to the part its role names; a decoupling capacitor to the IC on its sheet that
//!    takes the rail, the nearest as drawn; the rest to what makes the rail or brings it in
//! 4. a part on signals goes to the part its role names, else to the one it shares most signals with, itself or through
//!    parts that serve it
//! 5. a few parts in a row between supplies (a power LED with its resistor) go where the rail comes from
//!
//! What is left has a [`LeftoverReason`].

use super::{At, Boards, LeftoverReason};
use crate::workspace::Circuit;
use erc_analysis::class::designator_prefix;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::{Control, Feed};
use erc_model::class::DiodeKind;
use erc_model::geometry::DrawnSymbol;
use erc_model::layout::Pt;
use erc_model::{Board, BoardId, NetId, PartClass, PartId, PinId, SheetId, Subject, natural_cmp};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// A net with more pins than this ties nothing to one part: it goes everywhere
const NET_PINS_MAX: usize = 24;

/// How many parts away from a main part another one is still taken along
const STEPS_MAX: usize = 12;

/// How many series parts away from a protection part its connector is looked for
const PROTECTED_STEPS_MAX: usize = 3;

/// Two ICs whose distances to a capacitor differ by less are equally near: two steps of the usual grid, nm
const NEARER_NM_MIN: i64 = 2_540_000;

/// The least protected lines of a protection IC that is a function of its own
const PROTECTED_LINES_MIN: usize = 2;

/// The roles of a capacitor that keeps a rail up, and is not there for one IC
const RESERVES: [PassiveRole; 4] = [
    PassiveRole::Bulk,
    PassiveRole::InputBulk,
    PassiveRole::Hold,
    PassiveRole::BatteryDirect,
];

/// Whom each part serves: itself for a main part, or why it is in no block
pub(super) type Served = BTreeMap<At, Result<At, LeftoverReason>>;

/// Whether a block is made around every part of this class
fn is_main(class: PartClass, pins: usize) -> bool {
    const UNKNOWN_PINS_MIN: usize = 4;
    class.is_ic()
        || class.is_switch()
        || is_port(class)
        || matches!(
            class,
            PartClass::Relay
                | PartClass::SolidStateRelay
                | PartClass::Motor
                | PartClass::Solenoid
                | PartClass::Transformer
        )
        || (class == PartClass::Unknown && pins >= UNKNOWN_PINS_MIN)
}

/// Whether what is outside the board comes in at a part of this class
fn is_port(class: PartClass) -> bool {
    class.is_connector() || matches!(class, PartClass::Mated | PartClass::Battery)
}

/// The most parts a rail is followed back through to what makes it
const PASSED_MAX: usize = 8;

/// Why a part is in no function and no box of its own, whatever its nets
pub(super) fn left_out(boards: &Boards<'_>, at: At) -> Option<LeftoverReason> {
    let (board, id) = at;
    if boards.class(at).is_mechanical() {
        return Some(LeftoverReason::Mechanical);
    }
    if !boards.board(board).is_component(id) {
        return Some(LeftoverReason::NotOnBoard);
    }
    // An enclosure or a light pipe: nothing can connect to it, whatever its reference says
    if boards.board(board).part(id).pins.is_empty() {
        return Some(LeftoverReason::Mechanical);
    }
    let circuit = boards.on[&board].circuit;
    let part = circuit.part(board, id)?;
    (!circuit.on().fitted(part, circuit.variant)).then_some(LeftoverReason::NotFitted)
}

pub(super) fn is_power(boards: &Boards<'_>, board: BoardId, net: NetId) -> bool {
    let circuit = boards.on[&board].circuit;
    let power = &circuit.analyses.power;
    circuit
        .net(board, net)
        .is_some_and(|n| power.is_power_net(n))
}

/// The transistors that switch a rail, each with the rail it gives power to, by the circuit
pub(super) fn switched(circuit: &Circuit) -> impl Iterator<Item = &Feed> {
    let analyses = &circuit.analyses;
    let feeds = &analyses.power_states.feeds;
    let gate = |feed: &Feed| feed.enable.and_then(|pin| circuit.on().pin(pin).net);
    feeds.iter().filter(move |feed| {
        let is_controlled = matches!(
            feed.control.value,
            Control::Driven { .. } | Control::Rails { .. }
        );
        // Back to back, the net between the two is an end of both
        let is_between = || {
            let mut together = feeds.iter().filter(|f| gate(f) == gate(feed));
            together.any(|f| f.from == feed.to)
        };
        is_controlled
            && gate(feed).is_some()
            && analyses.classes.get(feed.part).is_transistor()
            && analyses.power.is_rail(feed.to)
            && !is_between()
    })
}

/// The parts a rail comes from, by the circuit, also through a ferrite or another part that passes it on. Empty where
/// nothing says where it comes from.
pub(super) fn makers(circuit: &Circuit, net: NetId) -> BTreeSet<PartId> {
    let feeds = &circuit.analyses.power_states.feeds;
    let mut seen = BTreeSet::from([net]);
    let mut nets = vec![net];
    for _ in 0..PASSED_MAX {
        let found: BTreeSet<PartId> = nets.iter().flat_map(|n| makers_on(circuit, *n)).collect();
        if !found.is_empty() {
            return found;
        }
        let mut before = Vec::new();
        for feed in feeds.iter().filter(|f| nets.contains(&f.to)) {
            if seen.insert(feed.from) {
                before.push(feed.from);
            }
        }
        nets = before;
    }
    BTreeSet::new()
}

/// The parts that bring up a rail they are on: converters, switches, connectors and batteries. A connector on a rail
/// that a switch gives power to takes it.
fn makers_on(circuit: &Circuit, net: NetId) -> BTreeSet<PartId> {
    let analyses = &circuit.analyses;
    let converters = analyses.power_tree.converters.iter();
    let mut out: BTreeSet<PartId> = converters
        .filter(|c| c.output == Some(net))
        .map(|c| c.part)
        .collect();
    let switches = switched(circuit).filter(|feed| feed.to == net);
    let switches: Vec<PartId> = switches.map(|feed| feed.part).collect();
    let brings =
        |part: PartId| switches.is_empty() || analyses.classes.get(part) == PartClass::Battery;
    let sources = analyses.power_states.sources.iter();
    let sources = sources.filter(|s| s.nets.contains(&net) && brings(s.part));
    out.extend(sources.map(|s| s.part));
    out.extend(switches);
    out
}

/// Finds whom each part serves, always on its own board
pub(super) fn served(boards: &Boards<'_>) -> Served {
    let mut by_board: BTreeMap<BoardId, Vec<PartId>> = BTreeMap::new();
    for (board, part) in boards.parts() {
        by_board.entry(board).or_default().push(part);
    }
    let mut out = Served::new();
    for (board, parts) in by_board {
        let found = OnBoard::new(boards, board).served(&parts);
        let found = found.into_iter();
        out.extend(found.map(|(part, main)| ((board, part), main.map(|main| (board, main)))));
    }
    out
}

/// Whom the parts of one board serve
type Found = BTreeMap<PartId, Result<PartId, LeftoverReason>>;

/// A board with what the rules read of it
struct OnBoard<'b> {
    boards: &'b Boards<'b>,
    id: BoardId,
    board: &'b Board,
    circuit: &'b Circuit,
    /// The symbols as drawn, by their UUID; empty for a source without a drawing
    symbols: BTreeMap<&'b str, &'b DrawnSymbol>,
    /// The link each part makes between two nets that are no ground
    links: BTreeMap<PartId, &'b Link>,
}

/// What a net carries
#[derive(Clone, Copy, PartialEq, Eq)]
enum Carries {
    Signal,
    /// With the net of the circuit
    Rail(NetId),
    Ground,
}

/// Transistors that switch a rail together, by the net of their gates
#[derive(Default)]
struct Switch {
    parts: BTreeSet<PartId>,
    /// The nets it takes power from, and those it gives power to, by the circuit
    from: BTreeSet<NetId>,
    to: BTreeSet<NetId>,
    is_switched: bool,
    /// The IC that does nothing but drive it
    controller: Option<PartId>,
}

/// The transistors that switch rails, with the part of each that the block is made around
#[derive(Default)]
struct Switches {
    main_of: BTreeMap<PartId, PartId>,
    /// The nets of the gates, with the main part
    gates: Vec<(NetId, PartId)>,
    /// What each switch gives power to
    makes: Vec<(NetId, PartId)>,
}

/// Where a rail comes from: how many links away, and the parts that bring it up there
#[derive(Clone)]
struct Home {
    steps: usize,
    makers: Vec<PartId>,
}

type Homes = BTreeMap<NetId, Home>;

/// The places on the sheets where parts take each rail, by the net of the circuit
type Loads = BTreeMap<NetId, Vec<Place>>;

/// A part at a place of a sheet
#[derive(Clone, Copy)]
struct Place {
    part: PartId,
    sheet: SheetId,
    at: Option<Pt>,
}

/// The parts of a choice that are nearest to another one on its sheet
enum Nearest {
    /// None is on its sheet
    None,
    One(PartId),
    Several(Vec<PartId>),
}

/// What the role of a part says of whom it serves
enum ByRole {
    Main(PartId),
    /// A part whose own place is not found yet
    Later,
    Nothing,
}

impl<'b> OnBoard<'b> {
    fn new(boards: &'b Boards<'b>, id: BoardId) -> OnBoard<'b> {
        let board = boards.board(id);
        let circuit = boards.on[&id].circuit;
        let sheets = board.geometry.iter().flat_map(|g| &g.sheets);
        let symbols = sheets.flat_map(|s| &s.symbols);
        let mut on = OnBoard {
            boards,
            id,
            board,
            circuit,
            symbols: symbols.map(|s| (s.uuid.as_str(), s)).collect(),
            links: BTreeMap::new(),
        };
        let links = circuit.analyses.feeds.links.iter();
        on.links = links.filter_map(|l| Some((on.own(l.part)?, l))).collect();
        on
    }

    fn served(&self, parts: &[PartId]) -> Found {
        let mut out = Found::new();
        let switches = self.switches();
        let mut open: Vec<PartId> = Vec::new();
        for part in parts {
            if let Some(reason) = left_out(self.boards, (self.id, *part)) {
                out.insert(*part, Err(reason));
            } else if let Some(main) = switches.main_of.get(part) {
                out.insert(*part, Ok(*main));
            } else if self.is_main(*part) {
                out.insert(*part, Ok(*part));
            } else if self.class(*part) == PartClass::TestPoint {
                out.insert(*part, Err(LeftoverReason::TestPoint));
            } else {
                open.push(*part);
            }
        }
        for (gate, main) in &switches.gates {
            self.drivers(*gate, *main, &mut out);
        }
        let homes = self.homes(&switches, &out);
        let loads = self.loads(&out);
        for part in open.iter().filter(|p| self.is_protection(**p)) {
            if out.contains_key(part) {
                continue;
            }
            if let Some(port) = self.protected(*part, &homes) {
                out.insert(*part, Ok(port));
            }
        }
        for part in &open {
            if !out.contains_key(part) && self.signals(*part).is_empty() {
                let found = self.on_supplies(*part, &out, &homes, &loads);
                out.insert(*part, found);
            }
        }
        open.retain(|part| !out.contains_key(part));
        self.on_signals(&mut open, &mut out);
        self.between_supplies(&open, &homes, &mut out);
        for part in open {
            out.entry(part).or_insert_with(|| Err(self.why_none(part)));
        }
        out
    }

    // ---- the parts and nets

    fn class(&self, part: PartId) -> PartClass {
        self.boards.class((self.id, part))
    }

    fn name(&self, part: PartId) -> &str {
        &self.board.part(part).designator
    }

    /// The part of this board behind a part of the circuit
    fn own(&self, part: PartId) -> Option<PartId> {
        match self.circuit.origin(Subject::Part(self.circuit.board, part)) {
            Subject::Part(board, part) if board == self.id => Some(part),
            _ => None,
        }
    }

    /// The pin of this board behind a pin of the circuit
    fn own_pin(&self, pin: PinId) -> Option<PinId> {
        match self.circuit.origin(Subject::Pin(self.circuit.board, pin)) {
            Subject::Pin(board, pin) if board == self.id => Some(pin),
            _ => None,
        }
    }

    fn joined(&self, net: NetId) -> Option<NetId> {
        self.circuit.net(self.id, net)
    }

    /// The nets of a part, each once
    fn nets(&self, part: PartId) -> BTreeSet<NetId> {
        let pins = self.board.part(part).pins.iter();
        pins.filter_map(|p| self.board.pin(*p).net).collect()
    }

    fn carries(&self, net: NetId) -> Carries {
        let power = &self.circuit.analyses.power;
        match self.joined(net) {
            Some(net) if power.is_ground(net) => Carries::Ground,
            Some(net) if power.is_rail(net) => Carries::Rail(net),
            _ => Carries::Signal,
        }
    }

    /// The nets of a part that are neither supply nor ground
    fn signals(&self, part: PartId) -> Vec<NetId> {
        let nets = self.nets(part).into_iter();
        nets.filter(|n| self.carries(*n) == Carries::Signal)
            .collect()
    }

    /// The rails of a part, by the nets of the circuit
    fn rails(&self, part: PartId) -> Vec<NetId> {
        let nets = self.nets(part).into_iter();
        let rail = |net| match self.carries(net) {
            Carries::Rail(rail) => Some(rail),
            Carries::Signal | Carries::Ground => None,
        };
        nets.filter_map(rail).collect()
    }

    /// Whether a part is a real one, not a power symbol
    fn is_real(&self, part: PartId) -> bool {
        !self.name(part).starts_with('#')
    }

    /// The other parts on a net, each once; none on a net that goes everywhere
    fn neighbours(&self, net: NetId, part: PartId) -> BTreeSet<PartId> {
        let pins = &self.board.net(net).pins;
        let pins = pins.iter().filter(|_| pins.len() <= NET_PINS_MAX);
        let parts = pins.map(|p| self.board.pin(*p).part);
        parts
            .filter(|other| *other != part && self.is_real(*other))
            .collect()
    }

    fn has_role(&self, part: PartId, roles: &[PassiveRole]) -> bool {
        let of = &self.circuit.analyses.passive_roles;
        let part = self.circuit.part(self.id, part);
        part.is_some_and(|p| of.get(p).iter().any(|f| roles.contains(&f.value.role)))
    }

    /// The first by name, so that a tie goes the same way in every run
    fn first(&self, parts: impl IntoIterator<Item = PartId>) -> Option<PartId> {
        let by_name = |x: &PartId, y: &PartId| natural_cmp(self.name(*x), self.name(*y));
        parts.into_iter().min_by(by_name)
    }

    // ---- main parts

    fn is_main(&self, part: PartId) -> bool {
        let class = self.class(part);
        if self.is_protection(part) {
            // An array drawn as a diode is part of its connector, an IC between two of them is a thing to see
            let prefix = designator_prefix(self.name(part)).to_ascii_uppercase();
            return matches!(prefix.as_str(), "U" | "IC")
                && !class.is_fuse()
                && self.signals(part).len() >= PROTECTED_LINES_MIN;
        }
        is_main(class, self.board.part(part).pins.len()) || self.is_smart_led(part)
    }

    /// An LED with a controller inside: it has a supply pin
    fn is_smart_led(&self, part: PartId) -> bool {
        let pins = &self.circuit.analyses.pins;
        let takes_supply = |pin: &PinId| {
            let pin = self.circuit.pin(self.id, *pin);
            pin.is_some_and(|p| pins.what(p) == Some(PinUse::Supply))
        };
        self.class(part).is_led() && self.board.part(part).pins.iter().any(takes_supply)
    }

    /// Whether a part is there to keep surges, shorts and noise off the board
    fn is_protection(&self, part: PartId) -> bool {
        let tvs = |class| {
            matches!(
                class,
                PartClass::Diode {
                    kind: Some(DiodeKind::Tvs { .. })
                }
            )
        };
        let class = self.class(part);
        class.is_fuse() || tvs(class) || self.has_role(part, &[PassiveRole::CommonModeChoke])
    }

    // ---- transistors that switch a rail

    /// The transistors that pass one rail on to another while something drives their gate. Those with one gate net work
    /// together (back to back). With a controller IC they serve that one.
    fn switches(&self) -> Switches {
        let analyses = &self.circuit.analyses;
        let mut by_gate: BTreeMap<NetId, Switch> = BTreeMap::new();
        for feed in &analyses.power_states.feeds {
            let (Some(part), Some(enable)) = (self.own(feed.part), feed.enable) else {
                continue;
            };
            let gate = self.own_pin(enable).and_then(|p| self.board.pin(p).net);
            let Some(gate) = gate.filter(|_| self.class(part).is_transistor()) else {
                continue;
            };
            let switch = by_gate.entry(gate).or_default();
            switch.parts.insert(part);
            switch.from.insert(feed.from);
            switch.to.insert(feed.to);
            match &feed.control.value {
                Control::Driven { driver, .. } => {
                    switch.is_switched = true;
                    switch.controller = switch.controller.or_else(|| self.controller(*driver));
                }
                Control::Rails { .. } => switch.is_switched = true,
                Control::Always | Control::Never | Control::Unknown => {}
            }
        }
        let mut out = Switches::default();
        for (gate, switch) in by_gate {
            let ends: BTreeSet<NetId> = switch.from.union(&switch.to).copied().collect();
            let rails = ends.iter().filter(|n| analyses.power.is_rail(**n)).count();
            if !switch.is_switched || rails < 2 {
                continue;
            }
            // Two transistors in one package can have a gate each: they stay with the main part found first
            let known = switch.parts.iter().find_map(|p| out.main_of.get(p));
            let main = known.copied().or(switch.controller);
            let main = main.or_else(|| self.first(switch.parts.iter().copied()));
            let Some(main) = main else { continue };
            for part in &switch.parts {
                out.main_of.entry(*part).or_insert(main);
            }
            out.gates.push((gate, main));
            // The net between two of them is no rail that others see
            let made = switch.to.iter().filter(|n| analyses.power.is_rail(**n));
            let made = made.filter(|n| !switch.from.contains(n));
            out.makes.extend(made.map(|net| (*net, main)));
        }
        out
    }

    /// The IC of a driving pin when it is made for driving a power switch: a hot-swap or ideal-diode controller
    fn controller(&self, driver: PinId) -> Option<PartId> {
        let pin = self.board.pin(self.own_pin(driver)?);
        let class = self.class(pin.part);
        let is_power = class.is_regulator() || class == PartClass::LoadSwitch;
        let drives_gates = pin.function_text().to_uppercase().contains("GATE");
        let is_controller = class.is_ic() && !class.is_programmable();
        (is_controller && (is_power || drives_gates)).then_some(pin.part)
    }

    /// Gives the parts at a gate to its switch: the resistors and capacitors on it, and the transistor that pulls it,
    /// directly or behind one of those resistors
    fn drivers(&self, gate: NetId, main: PartId, out: &mut Found) {
        let mut nets: Vec<(NetId, bool)> = vec![(gate, true)];
        let mut seen: BTreeSet<NetId> = [gate].into();
        while let Some((net, is_gate)) = nets.pop() {
            for part in self.neighbours(net, main) {
                if out.contains_key(&part) || self.class(part) == PartClass::TestPoint {
                    continue;
                }
                let class = self.class(part);
                let pulls = class.is_transistor() && !self.is_controlled_by(part, net);
                let is_passive = !class.is_transistor() && !self.is_main(part);
                if !(pulls || is_gate && is_passive) {
                    continue;
                }
                out.insert(part, Ok(main));
                if is_passive {
                    let beyond = self.signals(part).into_iter().filter(|n| seen.insert(*n));
                    nets.extend(beyond.map(|n| (n, false)));
                }
            }
        }
    }

    /// Whether a net is on the gate or base of a transistor
    fn is_controlled_by(&self, part: PartId, net: NetId) -> bool {
        let pins = self.board.part(part).pins.iter();
        let mut on_net = pins.filter(|p| self.board.pin(**p).net == Some(net));
        on_net.any(|p| {
            let pin = self.circuit.pin(self.id, *p);
            let what = pin.and_then(|p| self.circuit.analyses.pins.what(p));
            matches!(what, Some(PinUse::Gate | PinUse::Base))
        })
    }

    // ---- where rails come from

    /// Where each rail comes from: converters and other outputs, then batteries, then switches, then connectors, which
    /// may as well take what a switch gives; behind a fuse, a bead or a diode it is what is in front of that. A rail that none of them reaches
    /// comes from the connectors on it.
    fn homes(&self, switches: &Switches, out: &Found) -> Homes {
        let analyses = &self.circuit.analyses;
        let is_main = |part: &PartId| out.get(part) == Some(&Ok(*part));
        let mut ranks: [BTreeMap<NetId, BTreeSet<PartId>>; 5] = Default::default();
        let mut add = |rank: usize, net: NetId, part: PartId| {
            if is_main(&part) {
                ranks[rank].entry(net).or_default().insert(part);
            }
        };
        for converter in &analyses.power_tree.converters {
            if let (Some(net), Some(part)) = (converter.output, self.own(converter.part)) {
                add(0, net, part);
            }
        }
        for (net, sources) in &analyses.feeds.sources {
            let gives = |kind| !matches!(kind, SourceKind::Connector | SourceKind::Battery);
            for source in sources.iter().filter(|s| gives(s.kind)) {
                if let Some(part) = self.own(source.part) {
                    add(1, *net, part);
                }
            }
        }
        for source in &analyses.power_states.sources {
            if let Some(part) = self.own(source.part) {
                let is_battery = self.class(part) == PartClass::Battery;
                for net in &source.nets {
                    add(if is_battery { 2 } else { 4 }, *net, part);
                }
            }
        }
        for (net, part) in &switches.makes {
            add(3, *net, *part);
        }
        let mut makers: BTreeMap<NetId, Vec<PartId>> = BTreeMap::new();
        for rank in ranks {
            for (net, parts) in rank {
                makers
                    .entry(net)
                    .or_insert_with(|| parts.into_iter().collect());
            }
        }
        let mut ahead: BTreeMap<NetId, Vec<NetId>> = BTreeMap::new();
        for (part, link) in &self.links {
            if !passes_power(link) || switches.main_of.contains_key(part) {
                continue;
            }
            for from in [link.a, link.b] {
                if let Some(to) = link.other(from) {
                    ahead.entry(from).or_default().push(to);
                }
            }
        }
        let mut homes = Homes::new();
        spread(&mut homes, makers, &ahead);

        let mut ports: BTreeMap<NetId, Vec<PartId>> = BTreeMap::new();
        for (part, _) in out.iter().filter(|(p, main)| **main == Ok(**p)) {
            if !is_port(self.class(*part)) {
                continue;
            }
            for net in self.nets(*part) {
                if self.carries(net) != Carries::Ground
                    && let Some(net) = self.joined(net)
                {
                    ports.entry(net).or_default().push(*part);
                }
            }
        }
        spread(&mut homes, ports, &ahead);
        homes
    }

    /// The home of a part on rails: of the rail nearest to where power comes from; in front of a diode, not behind it
    fn home(&self, part: PartId, homes: &Homes) -> Option<PartId> {
        let behind = self.links.get(&part).and_then(|l| l.forward);
        let rails = self.rails(part);
        let known = rails.iter().filter_map(|net| Some((net, homes.get(net)?)));
        let (_, home) = known.min_by_key(|(net, home)| (home.steps, behind == Some(**net)))?;
        self.one_of(part, &home.makers)
    }

    /// The nearest part of a choice on the sheet of `part`, else the first by name
    fn one_of(&self, part: PartId, choice: &[PartId]) -> Option<PartId> {
        let places: Vec<Place> = choice.iter().flat_map(|p| self.places(*p)).collect();
        match self.nearest(part, &places) {
            Nearest::One(main) => Some(main),
            Nearest::Several(mains) => self.first(mains),
            Nearest::None => self.first(choice.iter().copied()),
        }
    }

    // ---- places on the sheets

    /// Where the units of a part are drawn
    fn places(&self, part: PartId) -> Vec<Place> {
        let p = self.board.part(part);
        let units = p.units.iter().map(|u| Place {
            part,
            sheet: u.sheet,
            at: u.at.map(|placed| placed.at),
        });
        let mut places: Vec<Place> = units.collect();
        if places.is_empty() {
            places.push(Place {
                part,
                sheet: p.sheet,
                at: None,
            });
        }
        places
    }

    /// Where a pin is drawn; its symbol where the drawing does not tell more
    fn pin_place(&self, id: PinId) -> Place {
        let pin = self.board.pin(id);
        let part = self.board.part(pin.part);
        // A unit of 0 is not known: the part's own sheet has to do
        let unit = part.units.iter().find(|u| u.unit == pin.unit);
        let Some(unit) = unit.or(part.units.first()) else {
            return Place {
                part: pin.part,
                sheet: part.sheet,
                at: None,
            };
        };
        let drawn = self.symbols.get(unit.uuid.as_str());
        let drawn = drawn.and_then(|s| {
            let mut pins = s.pins.iter();
            pins.find(|p| p.numbers().contains(&pin.number))
        });
        Place {
            part: pin.part,
            sheet: unit.sheet,
            at: drawn.map(|p| p.at).or(unit.at.map(|placed| placed.at)),
        }
    }

    /// The parts of `places` nearest to `part`, along the wires' two directions
    fn nearest(&self, part: PartId, places: &[Place]) -> Nearest {
        let from = self.places(part);
        let mut near: BTreeMap<PartId, Option<i64>> = BTreeMap::new();
        for place in places {
            for own in from.iter().filter(|own| own.sheet == place.sheet) {
                let away = own.at.zip(place.at);
                let away = away.map(|(a, b)| (a.x - b.x).abs() + (a.y - b.y).abs());
                let nearest = near.entry(place.part).or_insert(away);
                *nearest = match (*nearest, away) {
                    (Some(x), Some(y)) => Some(x.min(y)),
                    (known, None) | (None, known) => known,
                };
            }
        }
        // Without a place on the sheet all are as near
        let distances: Option<Vec<i64>> = near.values().copied().collect();
        if let Some(least) = distances.and_then(|d| d.into_iter().min()) {
            near.retain(|_, away| away.is_some_and(|a| a - least < NEARER_NM_MIN));
        }
        let mut parts: Vec<PartId> = near.into_keys().collect();
        match parts.len() {
            0 => Nearest::None,
            1 => Nearest::One(parts.remove(0)),
            _ => Nearest::Several(parts),
        }
    }

    /// Where the main parts take each rail
    fn loads(&self, out: &Found) -> Loads {
        let mut loads = Loads::new();
        for (net, pins) in &self.circuit.analyses.power_tree.loads {
            let own = pins.iter().filter_map(|p| self.own_pin(*p));
            let places = own.map(|p| self.pin_place(p));
            let mains = places.filter(|p| out.get(&p.part) == Some(&Ok(p.part)));
            loads.entry(*net).or_default().extend(mains);
        }
        loads
    }

    // ---- protection

    /// The connector or battery a protection part is there for: on its lines, a few series parts away, else on its rails
    fn protected(&self, part: PartId, homes: &Homes) -> Option<PartId> {
        self.port_on_lines(part)
            .or_else(|| self.port_on_rails(part, homes))
    }

    fn port_on_lines(&self, part: PartId) -> Option<PartId> {
        let mut nets = self.signals(part);
        let mut seen: BTreeSet<NetId> = nets.iter().copied().collect();
        for _ in 0..PROTECTED_STEPS_MAX {
            let mut ports: BTreeMap<PartId, usize> = BTreeMap::new();
            let mut beyond = Vec::new();
            for net in &nets {
                for other in self.neighbours(*net, part) {
                    let class = self.class(other);
                    if is_port(class) && !self.is_left_out(other) {
                        *ports.entry(other).or_default() += 1;
                    } else if is_series(class) && !self.is_main(other) {
                        let next = self.signals(other).into_iter();
                        beyond.extend(next.filter(|n| seen.insert(*n)));
                    }
                }
            }
            if let Some(most) = ports.values().copied().max() {
                ports.retain(|_, count| *count == most);
                let ports: Vec<PartId> = ports.into_keys().collect();
                return self.one_of(part, &ports);
            }
            nets = beyond;
        }
        None
    }

    fn port_on_rails(&self, part: PartId, homes: &Homes) -> Option<PartId> {
        let rails = self.rails(part);
        let home = self.home(part, homes);
        if let Some(home) = home.filter(|p| is_port(self.class(*p))) {
            return Some(home);
        }
        // A rail made on the board and handed out: the connector beside the part
        let feeds = &self.circuit.analyses.feeds;
        let sources = rails.iter().flat_map(|net| feeds.sources_on(*net));
        let ports = sources.filter(|s| s.kind == SourceKind::Connector);
        let ports = ports.filter_map(|s| self.own_pin(s.pin));
        let places: Vec<Place> = ports.map(|p| self.pin_place(p)).collect();
        match self.nearest(part, &places) {
            Nearest::One(port) => Some(port),
            Nearest::Several(ports) => self.first(ports),
            Nearest::None => None,
        }
    }

    fn is_left_out(&self, part: PartId) -> bool {
        left_out(self.boards, (self.id, part)).is_some()
    }

    // ---- parts on supplies only

    fn on_supplies(
        &self,
        part: PartId,
        out: &Found,
        homes: &Homes,
        loads: &Loads,
    ) -> Result<PartId, LeftoverReason> {
        let is_capacitor = self.class(part).is_capacitor();
        let decouples = is_capacitor && !self.has_role(part, &RESERVES);
        let named = self.named_by_roles(part, out, homes);
        if let Some(only) = only_part(&named) {
            return Ok(only);
        }
        let rails = self.rails(part);
        let takers = rails.iter().filter_map(|net| loads.get(net)).flatten();
        let takers: Vec<Place> = takers.copied().collect();
        // The role names several parts, or none on the sheet
        for places in [&named, &takers] {
            match self.nearest(part, places) {
                Nearest::One(main) if decouples || std::ptr::eq(places, &named) => return Ok(main),
                Nearest::Several(mains) if decouples => return Err(self.equally_near(&mains)),
                Nearest::One(_) | Nearest::Several(_) | Nearest::None => {}
            }
        }
        if let Some(home) = self.home(part, homes).or_else(|| only_part(&takers)) {
            return Ok(home);
        }
        // Nothing says where the rail comes from
        match self.nearest(part, &takers) {
            Nearest::One(main) => Ok(main),
            Nearest::Several(mains) if is_capacitor => Err(self.equally_near(&mains)),
            Nearest::None | Nearest::Several(_) => self
                .on_own_ground(part, out)
                .ok_or_else(|| self.why_none(part)),
        }
    }

    fn equally_near(&self, mains: &[PartId]) -> LeftoverReason {
        let mut names: Vec<String> = mains.iter().map(|m| self.name(*m).to_owned()).collect();
        names.sort_by(|x, y| natural_cmp(x, y));
        LeftoverReason::EquallyNear(names)
    }

    /// The main parts that the roles of a part name, each where the pins are that it is for
    fn named_by_roles(&self, part: PartId, out: &Found, homes: &Homes) -> Vec<Place> {
        let roles = &self.circuit.analyses.passive_roles;
        let Some(id) = self.circuit.part(self.id, part) else {
            return Vec::new();
        };
        // The roles take a rail that a switch gives to a connector for one that comes in there
        let home = self.home(part, homes);
        let comes_in = home.is_none_or(|p| is_port(self.class(p)));
        let mut found = Vec::new();
        for fact in roles.get(id) {
            if fact.value.role == PassiveRole::InputBulk && !comes_in {
                continue;
            }
            let pins = fact.value.serves.iter().filter_map(|p| self.own_pin(*p));
            let mut places: Vec<Place> = pins.map(|p| self.pin_place(p)).collect();
            if places.is_empty()
                && let Some(named) = fact.value.part.and_then(|p| self.own(p))
            {
                places = self.places(named);
            }
            found.extend(places.into_iter().filter_map(|place| {
                let part = main_of(out, place.part)?;
                Some(Place { part, ..place })
            }));
        }
        found
    }

    /// The only main part on one of the grounds of a part, such as the connector on a shield
    fn on_own_ground(&self, part: PartId, out: &Found) -> Option<PartId> {
        let nets = self.nets(part).into_iter();
        let mut grounds = nets.filter(|n| self.carries(*n) == Carries::Ground);
        grounds.find_map(|net| {
            let pins = self.board.net(net).pins.iter();
            let mut mains = pins.filter_map(|p| {
                let part = self.board.pin(*p).part;
                (out.get(&part) == Some(&Ok(part))).then_some(part)
            });
            let first = mains.next()?;
            mains.all(|other| other == first).then_some(first)
        })
    }

    // ---- parts on signals

    /// Gives the parts on signals to main parts, those next to one first
    fn on_signals(&self, open: &mut Vec<PartId>, out: &mut Found) {
        let mut waits = true;
        for _ in 0..2 * STEPS_MAX {
            let (parts, known): (&[PartId], &Found) = (open, out);
            let main = |part: PartId| match self.by_role(part, parts, known) {
                ByRole::Main(main) => Some(main),
                ByRole::Later if waits => None,
                ByRole::Later | ByRole::Nothing => self.by_signals(part, known),
            };
            let found = parts.iter().filter_map(|p| Some((*p, main(*p)?)));
            let found: Vec<(PartId, PartId)> = found.collect();
            if found.is_empty() {
                // Two parts that wait for each other get no further by that
                if !std::mem::take(&mut waits) {
                    return;
                }
                continue;
            }
            waits = true;
            out.extend(found.into_iter().map(|(part, main)| (part, Ok(main))));
            open.retain(|part| !out.contains_key(part));
        }
    }

    /// The part that a passive serves by its role, or what that one serves
    fn by_role(&self, part: PartId, open: &[PartId], out: &Found) -> ByRole {
        let roles = &self.circuit.analyses.passive_roles;
        let Some(id) = self.circuit.part(self.id, part) else {
            return ByRole::Nothing;
        };
        let named = roles.get(id).iter().filter_map(|f| f.value.part);
        let mut is_later = false;
        for named in named.filter_map(|p| self.own(p)) {
            if let Some(main) = main_of(out, named) {
                return ByRole::Main(main);
            }
            is_later |= named != part && open.binary_search(&named).is_ok();
        }
        if is_later {
            ByRole::Later
        } else {
            ByRole::Nothing
        }
    }

    /// The main part that a part shares most signals with, itself or through what serves it; on a tie one on its sheet,
    /// then the first by name
    fn by_signals(&self, part: PartId, out: &Found) -> Option<PartId> {
        let mut shared: BTreeMap<PartId, usize> = BTreeMap::new();
        for net in self.signals(part) {
            let others = self.neighbours(net, part).into_iter();
            let mains: BTreeSet<PartId> = others.filter_map(|p| main_of(out, p)).collect();
            for main in mains {
                *shared.entry(main).or_default() += 1;
            }
        }
        let most = shared.values().copied().max()?;
        shared.retain(|_, count| *count == most);
        let sheet = self.board.part(part).sheet;
        let units = |main: &PartId| self.places(*main).iter().any(|p| p.sheet == sheet);
        if shared.keys().any(units) {
            shared.retain(|main, _| units(main));
        }
        self.first(shared.into_keys())
    }

    // ---- what is left

    /// Gives the parts in a row between supplies to where the rail comes from. A circuit of transistors that no main part
    /// is on is something else.
    fn between_supplies(&self, open: &[PartId], homes: &Homes, out: &mut Found) {
        let left: BTreeSet<PartId> = open.iter().copied().collect();
        let mut seen: BTreeSet<PartId> = BTreeSet::new();
        for start in open {
            if !seen.insert(*start) {
                continue;
            }
            let mut row = vec![*start];
            let mut next = 0;
            let mut supplies: BTreeSet<NetId> = BTreeSet::new();
            while let Some(part) = row.get(next).copied() {
                next += 1;
                for net in self.nets(part) {
                    if self.carries(net) != Carries::Signal {
                        supplies.insert(net);
                        continue;
                    }
                    let others = self.neighbours(net, part).into_iter();
                    row.extend(others.filter(|p| left.contains(p) && seen.insert(*p)));
                }
            }
            // A transistor that guards a supply against a reversed one is a link on the way of the rail
            let is_circuit =
                |p: &PartId| self.class(*p).is_transistor() && !self.links.contains_key(p);
            if row.iter().any(is_circuit) || supplies.len() < 2 {
                continue;
            }
            let nearest = |part: &&PartId| {
                let rails = self.rails(**part);
                let steps = rails.iter().filter_map(|n| Some(homes.get(n)?.steps));
                steps.min().unwrap_or(usize::MAX)
            };
            let first = row.iter().min_by_key(nearest);
            if let Some(home) = first.and_then(|p| self.home(*p, homes)) {
                out.extend(row.into_iter().map(|part| (part, Ok(home))));
            }
        }
    }

    fn why_none(&self, part: PartId) -> LeftoverReason {
        let others = |net: &NetId| {
            let mut pins = self.board.net(*net).pins.iter();
            pins.any(|p| {
                let other = self.board.pin(*p).part;
                other != part && self.is_real(other)
            })
        };
        if !self.nets(part).iter().any(others) {
            LeftoverReason::Unconnected
        } else if self.signals(part).is_empty() {
            LeftoverReason::OnlySupplies
        } else {
            LeftoverReason::ServesNothing
        }
    }
}

/// The part of all these places, when it is one
fn only_part(places: &[Place]) -> Option<PartId> {
    let first = places.first()?.part;
    places.iter().all(|p| p.part == first).then_some(first)
}

fn main_of(out: &Found, part: PartId) -> Option<PartId> {
    out.get(&part)?.as_ref().ok().copied()
}

/// Whether a signal goes on at the other end of a part of this class
fn is_series(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || class.is_fuse()
        || class.is_dc_tie()
        || matches!(class, PartClass::Inductor | PartClass::Unknown)
}

/// Whether a rail on one side of a link is the rail of the other side too
fn passes_power(link: &Link) -> bool {
    match link.kind {
        LinkKind::Resistor => link.ohms.is_some_and(|ohms| ohms <= MAX_FEED_OHMS),
        LinkKind::Ferrite
        | LinkKind::Inductor
        | LinkKind::Fuse
        | LinkKind::Diode
        | LinkKind::Switch
        | LinkKind::Jumper
        | LinkKind::NetTie
        | LinkKind::Transistor
        | LinkKind::Internal => true,
    }
}

/// Takes makers on from net to net; a net that has a home keeps it
fn spread(
    homes: &mut Homes,
    makers: BTreeMap<NetId, Vec<PartId>>,
    ahead: &BTreeMap<NetId, Vec<NetId>>,
) {
    let mut queue = VecDeque::new();
    for (net, makers) in makers {
        if let Entry::Vacant(free) = homes.entry(net) {
            free.insert(Home { steps: 0, makers });
            queue.push_back(net);
        }
    }
    while let Some(net) = queue.pop_front() {
        let mut home = homes[&net].clone();
        home.steps += 1;
        for next in ahead.get(&net).into_iter().flatten() {
            if let Entry::Vacant(free) = homes.entry(*next) {
                free.insert(home.clone());
                queue.push_back(*next);
            }
        }
    }
}
