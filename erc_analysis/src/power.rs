//! Rails and grounds, the first layer of the power structure (NET-5, architecture §1.4): which nets carry power,
//! which are grounds, what voltage a rail's name gives, how grounds join into groups, and the switching nodes of
//! converters (NET-6), which are neither. The sources ([`crate::feed`]), the power tree ([`crate::power_tree`])
//! and the power states ([`crate::power_states`]) build on it.
//!
//! A net is a rail or a ground by up to three signals, each kept as a [`Fact`] with its rule:
//!
//! 1. **Its name** ([`read_name`]): `+3V3`, `3V3`, `-5V`, `+3.3V`, `12V0_IN`, `VDD_1V8`, `VCC3V3`, `VBUS`,
//!    `VBAT`, `VIN`, `+V...`, `V+`, `VEE`, `5V0_NEG` for rails; `GND`, `AGND`, `PGND`, `VSS`, `GND_ISO`,
//!    `CHASSIS`, `EARTH`, `0V` for grounds. A name with a signal word (`EN`, `PG`, `SENSE`, `FB`, `SCL`, `TX`,
//!    ...) is a signal however it mentions a voltage (`VDD_EN`, `SCL1_3V3`), and an auto-named net (`Net-(U1-VDD)`)
//!    has no name to read. A voltage behind another word (`DATA_5V`, `FAN_12V`) names a signal's level as well as a
//!    supply, so such a name makes a rail only together with what 2 lists. A net joined over linked boards is read
//!    through all its members (NET-13).
//! 2. **The drawing and the pins**: a power symbol on the net, power pins (`power_in`, `power_out`) of components on
//!    it; pins named like a ground (`GND`, `VSS`, `AGND`) make a ground of a net whose name does not decide. A
//!    net a name alone makes a rail is a signal when logic outputs drive it and no power pin takes from it (`SW_5V`
//!    from a GPIO), and a net on a regulator's bootstrap pin (`CBOOT`, `BST`) is never a rail. What backs a name
//!    like `DATA_5V`: a power symbol, a supply pin, a converter output, a bulk capacitor to ground, or a part that
//!    passes a rail on (a fuse, a ferrite, a shunt, a high-side transistor, or a jumper or switch to a connector).
//!    Without any of it the voltage stays as the level of the signal ([`Power::levels`]). A power pin alone makes no
//!    rail of a net without a name of its own where the pin type says nothing about a supply: a pin connected to
//!    nothing, the two nets of a charge pump's flying capacitor ([`Power::flying_nodes`]), and a jack's output into
//!    the AC input of a diode bridge.
//! 3. **The project** ([`NetSource`], the better_erc project file, CFG-2): a declared rail, ground or signal, and
//!    a voltage, ranked above everything the schematic implies.
//!
//! A rail's voltage comes from the project, else from its name ([`Provenance::Derived`]); both are kept in one
//! [`Facts`], so a disagreement between them is visible (RAIL-3). The voltage of a name with a negative marker
//! and no sign (`5V0_NEG`) is negative, and the rule says so (NAME-11).
//!
//! Grounds joined at DC by a net tie, jumper, 0 Ω resistor, ferrite or inductor form one [`GroundGroup`]; every
//! fitted part with pins on two different grounds is a [`GroundLink`], DC or not (an R or C to chassis), which is
//! what GND-3 and GND-7 judge.

use crate::class::PartClasses;
use crate::feed::MAX_FEED_OHMS;
use crate::graph::{net_pins, part_chains, part_nets};
use crate::value::Values;
use erc_model::class::{BjtPolarity, Channel, RegulatorKind};
use erc_model::system::JOIN;
use erc_model::{
    Board, EcadPinType, Fact, Facts, Net, NetId, NetKind, PartClass, PartId, PinInst, Provenance,
    View,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What says a net is a rail or a ground
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PowerSignal {
    /// The net name ([`read_name`])
    Name,
    /// A power symbol on the net
    PowerSymbol,
    /// Power pins (`power_in`, `power_out`) of components on the net
    PowerPin,
    /// Pins named like a ground (`GND`, `VSS`) on the net
    GroundPin,
    /// The project file declares it
    Project,
}

/// What a rail feeds, as far as its name tells
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RailKind {
    Supply,
    /// An analog supply (`VDDA`, `AVDD`, `+3V3A`, `3V3_ANA`): RAIL-19
    Analog,
    /// A reference (`VREF`, `AREF`)
    Reference,
    /// USB VBUS
    Usb,
    /// A battery (`VBAT`)
    Battery,
}

/// What kind of ground
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GroundKind {
    Signal,
    Analog,
    Digital,
    Power,
    /// An isolated side's ground (`GND_ISO`, `ISO_GND`)
    Isolated,
    /// Chassis, shield, frame
    Chassis,
    /// Protective earth
    Earth,
}

/// A rail
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rail {
    pub kind: RailKind,
    /// Every signal that makes the net a rail, with its rule
    pub signals: Vec<Fact<PowerSignal>>,
    /// The voltage from each source (the project, the name), volts; [`Facts::resolve`] gives the one to use
    pub voltage: Facts<f64>,
    /// The range the rail moves in (min, max volts), when the project states one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Fact<(f64, f64)>>,
}

impl Rail {
    /// The resolved voltage, volts
    pub fn volts(&self) -> Option<f64> {
        self.voltage.get().copied()
    }

    pub fn has(&self, signal: PowerSignal) -> bool {
        self.signals.iter().any(|s| s.value == signal)
    }
}

/// A ground net
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ground {
    pub kind: GroundKind,
    pub signals: Vec<Fact<PowerSignal>>,
}

/// Grounds joined at DC (net ties, jumpers, 0 Ω, ferrites, inductors): one return network
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GroundGroup {
    pub grounds: BTreeSet<NetId>,
    /// The parts that join them
    pub ties: BTreeSet<PartId>,
}

/// How a part joins two grounds
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Joint {
    NetTie,
    Jumper,
    ZeroOhm,
    Ferrite,
    Inductor,
    Resistor,
    Capacitor,
    /// Another part (an IC with AGND and DGND pins, a connector): the grounds meet inside or beyond it
    Part,
}

impl Joint {
    /// Joins its nets at DC (one ground group)
    pub fn dc(self) -> bool {
        matches!(
            self,
            Joint::NetTie | Joint::Jumper | Joint::ZeroOhm | Joint::Ferrite | Joint::Inductor
        )
    }
}

/// A fitted part with pins on two or more different grounds
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundLink {
    pub part: PartId,
    pub grounds: BTreeSet<NetId>,
    pub joint: Joint,
}

/// The power structure of a board as one variant mounts it (Need::Rails, Need::RailVoltages)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Power {
    pub rails: BTreeMap<NetId, Rail>,
    pub grounds: BTreeMap<NetId, Ground>,
    pub ground_groups: Vec<GroundGroup>,
    pub ground_links: Vec<GroundLink>,
    /// Converter switching nodes (NET-6): neither rail nor ground
    pub switching_nodes: BTreeSet<NetId>,
    /// The nets of charge pumps' flying capacitors (`C1P`, `C1N`): neither rail nor ground, whatever the pin types say
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub flying_nodes: BTreeSet<NetId>,
    /// The level a signal's name states (`DATA_5V`, `UART_TX_3V3`), volts
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<NetId, Fact<f64>>,
}

/// What the project file declares about a net
#[derive(Clone, Debug, PartialEq)]
pub struct NetDecl {
    pub role: Fact<DeclaredRole>,
    /// The value to compute with, volts
    pub voltage: Option<Fact<f64>>,
    /// The range the net moves in (min, max volts)
    pub range: Option<Fact<(f64, f64)>>,
}

/// A net's role as the project declares it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclaredRole {
    Rail(RailKind),
    Ground(GroundKind),
    /// Not power, whatever the name says
    Signal,
}

/// Net facts ranked above the schematic: the project file (CFG-2) plugs in here
pub trait NetSource {
    fn net(&self, board: &Board, net: NetId) -> Option<NetDecl>;
}

/// How rails are read from names
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerOptions {
    /// Read a voltage only from `+xVy` (`+3V3`, `+12V0`: a `+`, the volts, `V`, the decimals), as the first
    /// better_erc did; NAME-7 asks whether a design has any. Off by default: the whole grammar of [`read_name`].
    pub strict: bool,
}

const BY_NAME: &str = "net name";
const BY_SYMBOL: &str = "power symbol on the net";
const BY_POWER_PIN: &str = "power pin on the net";
const BY_GROUND_PIN: &str = "ground-named pin on the net";
const LEVEL_BY_NAME: &str = "signal level from the net name";
const VOLTAGE_BY_NAME: &str = "voltage from the net name";
const VOLTAGE_BY_NEG: &str = "voltage from the net name, negative by its NEG marker";

/// The least capacitance of a bulk capacitor that is not polarized, F: a chosen value
pub(crate) const BULK_FARADS_MIN: f64 = 4.7e-6;

fn derived(rule: impl Into<String>) -> Provenance {
    Provenance::Derived { rule: rule.into() }
}

/// What the drawing and the pins of a net say about it
struct Drawn<'b> {
    pins: Vec<&'b PinInst>,
    /// A power symbol names the net
    symbol: bool,
    /// Power pins of components are on it
    power_pins: bool,
    /// Most power pins on it are named like a ground
    ground_pins: bool,
    /// Ground-named pins alone, connected to nothing: neither a ground nor, by the pin type, a rail
    lone_ground: bool,
    /// The pins are connected to nothing
    unconnected: bool,
}

impl<'b> Drawn<'b> {
    fn of(board: &'b Board, id: NetId) -> Drawn<'b> {
        let net = board.net(id);
        let symbol = net.labels.iter().any(|l| {
            let l = board.label(*l);
            l.kind.is_power() && l.text != "PWR_FLAG"
        });
        let pins: Vec<&PinInst> = net_pins(board, id).map(|p| board.pin(p)).collect();
        let power_pins = pins.iter().filter(|p| is_power_pin(p)).count();
        let ground_named = pins
            .iter()
            .filter(|p| ground_pin_word(p.function_text()).is_some())
            .count();
        let unconnected = net.kind == NetKind::Unconnected;
        Drawn {
            symbol,
            power_pins: power_pins > 0,
            // A pin alone (`unconnected-(J3-Shield-Pad6)`) is no ground
            ground_pins: !unconnected && ground_named > 0 && ground_named * 2 > power_pins,
            lone_ground: unconnected && ground_named > 0 && ground_named == pins.len(),
            unconnected,
            pins,
        }
    }
}

/// An end of a high-side transistor's switch
#[derive(Clone, Copy, PartialEq, Eq)]
enum SwitchEnd {
    /// The source of a MOSFET, the emitter of a BJT
    Source,
    /// The drain of a MOSFET, the collector of a BJT
    Drain,
}

/// What the schematic makes of a net
enum Reading {
    Signal,
    Ground(Ground),
    Rail(Rail),
    /// A rail by a name like `DATA_5V` alone: one only when the net backs it ([`Power::backing`])
    Unbacked(Rail),
}

/// Reads a net by its name, its drawing and its pins, the project file aside
fn read_net(
    full: &str,
    name: &NetName,
    on: &Drawn,
    classes: &PartClasses,
    strict: bool,
) -> Reading {
    let fact = |s, rule: &str| Fact::new(s, derived(rule));
    let is_regulator = |p: &&PinInst| classes.get(p.part).is_regulator();
    // A regulator's bootstrap node rides on its switching node: no rail, whatever its name or pins say
    if on
        .pins
        .iter()
        .any(|p| is_regulator(p) && is_bootstrap_pin(p.function_text()))
    {
        return Reading::Signal;
    }
    match name.role {
        // A sense or enable line: only a power symbol makes it power
        NameRole::Signal if !on.symbol => return Reading::Signal,
        NameRole::Ground(kind) => {
            let mut signals = vec![fact(PowerSignal::Name, BY_NAME)];
            if on.symbol {
                signals.push(fact(PowerSignal::PowerSymbol, BY_SYMBOL));
            }
            if on.ground_pins {
                signals.push(fact(PowerSignal::GroundPin, BY_GROUND_PIN));
            }
            return Reading::Ground(Ground { kind, signals });
        }
        NameRole::Signal | NameRole::Rail(_) | NameRole::None => {}
    }
    let by_name = matches!(name.role, NameRole::Rail(_));
    if !on.symbol && !on.power_pins {
        // `VIO_S`, `VBUS_SP`: a sense or set-point net named after its rail, power only with more on the net
        if name.sense && !on.pins.iter().any(is_regulator) {
            return Reading::Signal;
        }
        // `SW_5V` from a GPIO, `USB_VBUS` from a hub's PRTPWR: a rail by its name alone, but logic outputs drive it
        // and no power pin takes from it
        if by_name && logic_driven(&on.pins, classes) {
            return Reading::Signal;
        }
    }
    if name.role == NameRole::None && on.ground_pins {
        return Reading::Ground(Ground {
            kind: GroundKind::Signal,
            signals: vec![fact(PowerSignal::GroundPin, BY_GROUND_PIN)],
        });
    }
    let mut signals = Vec::new();
    if by_name {
        signals.push(fact(PowerSignal::Name, BY_NAME));
    }
    if on.symbol {
        signals.push(fact(PowerSignal::PowerSymbol, BY_SYMBOL));
    }
    if on.power_pins && name.role != NameRole::Signal {
        signals.push(fact(PowerSignal::PowerPin, BY_POWER_PIN));
    }
    if signals.is_empty() {
        return Reading::Signal;
    }
    let mut voltage = Facts::default();
    if let Some(v) = name.voltage_fact(full, strict) {
        voltage.set(v);
    }
    let rail = Rail {
        kind: match name.role {
            NameRole::Rail(kind) => kind,
            _ => RailKind::Supply,
        },
        signals,
        voltage,
        range: None,
    };
    if name.behind_word && !on.symbol && !on.power_pins {
        Reading::Unbacked(rail)
    } else {
        Reading::Rail(rail)
    }
}

fn is_power_pin(pin: &PinInst) -> bool {
    matches!(
        pin.etype.get(),
        Some(EcadPinType::PowerIn | EcadPinType::PowerOut)
    )
}

/// Whether a pin's type lets it drive a signal
fn is_driver(pin: &PinInst) -> bool {
    use EcadPinType as T;
    matches!(
        pin.etype.get(),
        Some(T::Output | T::Bidirectional | T::TriState | T::OpenCollector | T::OpenEmitter)
    )
}

/// Whether a pin takes or makes a supply by its name: `VDD`, `+5V`, `VREF`, and `OUT` of a regulator or load switch
fn is_supply_pin(pin: &PinInst, class: PartClass) -> bool {
    let makes = class.is_regulator() || class == PartClass::LoadSwitch;
    if !makes && is_driver(pin) {
        return false;
    }
    pin.function_text().split('/').any(|name| {
        if crate::feed::is_output_name(name) {
            return makes;
        }
        let read = read_name(name, false);
        matches!(read.role, NameRole::Rail(_)) && !read.behind_word
    })
}

/// Which end of a high-side transistor's switch a pin is by its name, and the number of its channel (`S1` of a dual
/// MOSFET, none for `S`); `None` for other pins and parts. The switch passes a rail on.
fn switch_end(class: PartClass, name: &str) -> Option<(SwitchEnd, String)> {
    let name = name.to_uppercase();
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let end = match (class, stem) {
        (
            PartClass::Mosfet {
                channel: Some(Channel::P),
            },
            "S" | "SOURCE",
        )
        | (
            PartClass::Bjt {
                polarity: Some(BjtPolarity::Pnp),
            },
            "E" | "EMITTER",
        ) => SwitchEnd::Source,
        (
            PartClass::Mosfet {
                channel: Some(Channel::P),
            },
            "D" | "DRAIN",
        )
        | (
            PartClass::Bjt {
                polarity: Some(BjtPolarity::Pnp),
            },
            "C" | "COLLECTOR",
        ) => SwitchEnd::Drain,
        _ => return None,
    };
    Some((end, name[stem.len()..].to_owned()))
}

/// What the names of a charge pump's two pins for one flying capacitor share: `C1` of `C1P` and `C1N`, `CP` of `CP+`
/// and `CP-`; `None` for other pins
fn flying_stem(name: &str) -> Option<String> {
    let name = name.to_uppercase();
    let stem = name.strip_suffix(['+', '-', 'P', 'N', 'M', 'A', 'B', 'H', 'L'])?;
    let base = stem.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_');
    matches!(base, "C" | "CP" | "CAP" | "CF" | "CFLY" | "FLY" | "CPUMP").then(|| stem.to_owned())
}

/// Whether a net is one end of a flying capacitor: a capacitor joins it to the other pin of the same pair on the
/// same part
fn is_flying(board: &Board, classes: &PartClasses, net: NetId, pins: &[&PinInst]) -> bool {
    let joined = |far: NetId| {
        pins.iter()
            .any(|p| classes.get(p.part).is_capacitor() && part_nets(board, p.part).contains(&far))
    };
    pins.iter().any(|pin| {
        let stem = flying_stem(&pin.name);
        stem.is_some()
            && board.part(pin.part).pins.iter().any(|other| {
                let other = board.pin(*other);
                other.name != pin.name
                    && flying_stem(&other.name) == stem
                    && other.net.is_some_and(|far| far != net && joined(far))
            })
    })
}

/// Whether the power pins among `pins` are all a connector's and lead into the AC input of a diode bridge: the
/// supply starts behind the bridge
fn feeds_bridge(board: &Board, classes: &PartClasses, pins: &[&PinInst]) -> bool {
    let from_connector = pins
        .iter()
        .filter(|p| is_power_pin(p))
        .all(|p| classes.get(p.part).is_connector());
    from_connector
        && pins.iter().any(|pin| {
            let names = |name: &str| {
                let mut all = board.part(pin.part).pins.iter();
                all.any(|p| board.pin(*p).name == name)
            };
            matches!(classes.get(pin.part), PartClass::Diode { .. })
                && !matches!(pin.name.as_str(), "+" | "-")
                && names("+")
                && names("-")
        })
}

/// Whether two pins are the two ends of one channel; a pin without a number is common to all channels
fn is_channel(class: PartClass, a: &str, b: &str) -> bool {
    switch_end(class, a)
        .zip(switch_end(class, b))
        .is_some_and(|((end_a, a), (end_b, b))| {
            end_a != end_b && (a == b || a.is_empty() || b.is_empty())
        })
}

/// Whether a net leads to a connector and to no IC: behind a jumper or switch from a rail it feeds a load, while one
/// on an IC's pin sets a level
fn feeds_out(board: &Board, classes: &PartClasses, net: NetId) -> bool {
    let on = |is: fn(PartClass) -> bool| {
        net_pins(board, net).any(|p| is(classes.get(board.pin(p).part)))
    };
    on(PartClass::is_connector) && !on(PartClass::is_ic) && !on(PartClass::is_programmable)
}

impl Power {
    /// Rails, grounds, ground groups and switching nodes of `view` from the schematic alone
    pub fn of(view: View, classes: &PartClasses, values: &Values) -> Power {
        Power::with(view, classes, values, PowerOptions::default(), &[])
    }

    /// [`Power::of`] with options and net sources (the project file) ranked above the schematic
    pub fn with(
        view: View,
        classes: &PartClasses,
        values: &Values,
        opts: PowerOptions,
        sources: &[&dyn NetSource],
    ) -> Power {
        let board = view.board;
        let mut power = Power::default();
        let mut unbacked = Vec::new();
        for (i, net) in board.nets.iter().enumerate() {
            let id = NetId::from_index(i);
            let name = net_name_of(net, opts.strict);
            let on = Drawn::of(board, id);
            if on.lone_ground {
                continue;
            }
            // The project decides first
            if let Some(decl) = sources.iter().find_map(|s| s.net(board, id)) {
                power.declare(id, &decl, name.voltage_fact(&net.name, opts.strict));
                continue;
            }
            // Only the pins speak for the net, and what they are on says that it is no supply
            if name.role == NameRole::None && !on.symbol {
                if is_flying(board, classes, id, &on.pins) {
                    power.flying_nodes.insert(id);
                    continue;
                }
                if on.power_pins && (on.unconnected || feeds_bridge(board, classes, &on.pins)) {
                    continue;
                }
            }
            match read_net(&net.name, &name, &on, classes, opts.strict) {
                Reading::Signal => {}
                Reading::Ground(ground) => {
                    power.grounds.insert(id, ground);
                }
                Reading::Rail(rail) => {
                    power.rails.insert(id, rail);
                }
                Reading::Unbacked(rail) => unbacked.push((id, rail)),
            }
        }
        power.add_backed(board, classes, values, unbacked);
        power.switching_nodes = power.find_switching_nodes(board, classes);
        for net in &power.switching_nodes {
            power.rails.remove(net);
        }
        power.find_ground_links(view, classes, values);
        power.read_levels(board, opts.strict);
        power
    }

    /// Adds a net as the project declares it, with the voltage its name gives
    fn declare(&mut self, id: NetId, decl: &NetDecl, by_name: Option<Fact<f64>>) {
        let signals = vec![decl.role.clone().map(|_| PowerSignal::Project)];
        match decl.role.value {
            DeclaredRole::Signal => {}
            DeclaredRole::Ground(kind) => {
                self.grounds.insert(id, Ground { kind, signals });
            }
            DeclaredRole::Rail(kind) => {
                let mut voltage = Facts::default();
                for fact in decl.voltage.iter().cloned().chain(by_name) {
                    voltage.set(fact);
                }
                let range = decl.range.clone();
                self.rails.insert(
                    id,
                    Rail {
                        kind,
                        signals,
                        voltage,
                        range,
                    },
                );
            }
        }
    }

    /// Adds the rails among `unbacked` that their nets back; one may back the next (a fuse, then a ferrite)
    fn add_backed(
        &mut self,
        board: &Board,
        classes: &PartClasses,
        values: &Values,
        mut unbacked: Vec<(NetId, Rail)>,
    ) {
        loop {
            let mut left = Vec::new();
            let before = unbacked.len();
            for (id, mut rail) in unbacked {
                if let Some(why) = self.backing(board, classes, values, id) {
                    let rule = format!("{BY_NAME}, with {why} on the net");
                    rail.signals = vec![Fact::new(PowerSignal::Name, derived(rule))];
                    self.rails.insert(id, rail);
                } else {
                    left.push((id, rail));
                }
            }
            if left.len() == before {
                return;
            }
            unbacked = left;
        }
    }

    /// What on a net without power pins says that it is a supply, for a name that alone does not
    fn backing(
        &self,
        board: &Board,
        classes: &PartClasses,
        values: &Values,
        net: NetId,
    ) -> Option<&'static str> {
        net_pins(board, net).find_map(|id| {
            let pin = board.pin(id);
            let class = classes.get(pin.part);
            if is_supply_pin(pin, class) {
                return Some("a supply pin");
            }
            let mut far = part_nets(board, pin.part);
            far.remove(&net);
            let from_rail = far.iter().any(|n| self.is_rail(*n));
            let value = values.get(pin.part).value;
            match class {
                PartClass::Capacitor { polarized } => {
                    let bulk = polarized || value.is_some_and(|f| f >= BULK_FARADS_MIN);
                    (bulk && far.iter().any(|n| self.is_ground(*n))).then_some("a bulk capacitor")
                }
                PartClass::Inductor if far.iter().any(|n| is_switched(board, classes, *n)) => {
                    Some("a converter output")
                }
                PartClass::Inductor
                | PartClass::FerriteBead
                | PartClass::Fuse { .. }
                | PartClass::NetTie => from_rail.then_some("a part that passes a rail on"),
                // An array has other resistors, whose rails say nothing about this net
                PartClass::Resistor => {
                    (from_rail && far.len() == 1 && value.is_some_and(|ohms| ohms <= MAX_FEED_OHMS))
                        .then_some("a part that passes a rail on")
                }
                PartClass::Jumper | PartClass::Switch { .. } => {
                    (from_rail && far.len() <= 2 && feeds_out(board, classes, net))
                        .then_some("a part that passes a rail on")
                }
                PartClass::Diode { .. } => (from_rail
                    && !class.is_led()
                    && board.part(pin.part).pins.len() == 2
                    && matches!(pin.name.as_str(), "K" | "C" | "CATHODE"))
                .then_some("a diode from a rail"),
                _ => {
                    let from_rail = board
                        .part(pin.part)
                        .pins
                        .iter()
                        .map(|p| board.pin(*p))
                        .filter(|p| is_channel(class, &pin.name, &p.name))
                        .filter_map(|p| p.net)
                        .any(|n| n != net && self.is_rail(n));
                    from_rail.then_some("a switch from a rail")
                }
            }
        })
    }

    /// The levels that the names of signals state, once the rails and grounds are known
    fn read_levels(&mut self, board: &Board, strict: bool) {
        for (i, net) in board.nets.iter().enumerate() {
            let id = NetId::from_index(i);
            if self.is_power_net(id) || self.switching_nodes.contains(&id) {
                continue;
            }
            if let Some(level) = net_name_of(net, strict).level {
                self.levels
                    .insert(id, Fact::new(level, derived(LEVEL_BY_NAME)));
            }
        }
    }

    /// Whether a net is a rail or a ground
    pub fn is_power_net(&self, net: NetId) -> bool {
        self.rails.contains_key(&net) || self.grounds.contains_key(&net)
    }

    pub fn is_rail(&self, net: NetId) -> bool {
        self.rails.contains_key(&net)
    }

    pub fn is_ground(&self, net: NetId) -> bool {
        self.grounds.contains_key(&net)
    }

    /// The resolved voltage of a rail, volts; 0 for a ground
    pub fn volts(&self, net: NetId) -> Option<f64> {
        if self.is_ground(net) {
            return Some(0.0);
        }
        self.rails.get(&net)?.volts()
    }

    /// The ground group a ground is in
    pub fn ground_group(&self, net: NetId) -> Option<&GroundGroup> {
        self.ground_groups.iter().find(|g| g.grounds.contains(&net))
    }

    /// Rails with a voltage, of all rails: the coverage of Need::RailVoltages
    pub fn voltage_coverage(&self) -> (usize, usize) {
        (
            self.rails.values().filter(|r| r.volts().is_some()).count(),
            self.rails.len(),
        )
    }

    fn find_switching_nodes(&self, board: &Board, classes: &PartClasses) -> BTreeSet<NetId> {
        let ic = |p: PartId| classes.get(p).is_ic();
        let inductor = |p: PartId| classes.get(p) == PartClass::Inductor;
        let mut nodes = BTreeSet::new();
        for chain in part_chains(board, &[&ic, &inductor], &|_| false) {
            let [ic, l] = chain[..] else { continue };
            let l_nets = part_nets(board, l);
            let ic_nets = switched_nets(board, ic, classes.get(ic));
            let switching = ic_nets.into_iter().find(|n| {
                let name = &board.net(*n).name;
                l_nets.contains(n)
                    && !self.grounds.contains_key(n)
                    && (!self.rails.get(n).is_some_and(|r| r.has(PowerSignal::Name))
                        || name.contains("LX")
                        || name.contains("SW"))
            });
            let Some(switching) = switching else {
                continue;
            };
            let Some(other) = l_nets.iter().find(|n| **n != switching) else {
                continue;
            };
            let rf = |n: NetId| board.net(n).name.contains("RF");
            if !rf(switching) && !rf(*other) {
                nodes.insert(switching);
            }
        }
        nodes
    }

    fn find_ground_links(&mut self, view: View, classes: &PartClasses, values: &Values) {
        let board = view.board;
        let mut groups: BTreeMap<NetId, NetId> = self.grounds.keys().map(|n| (*n, *n)).collect();
        fn root(groups: &mut BTreeMap<NetId, NetId>, n: NetId) -> NetId {
            let mut r = n;
            while groups[&r] != r {
                r = groups[&r];
            }
            groups.insert(n, r);
            r
        }
        let mut ties: BTreeMap<NetId, BTreeSet<PartId>> = BTreeMap::new();
        for p in view.fitted_components() {
            let grounds: BTreeSet<NetId> = part_nets(board, p)
                .into_iter()
                .filter(|n| self.grounds.contains_key(n))
                .collect();
            if grounds.len() < 2 {
                continue;
            }
            let class = classes.get(p);
            let joint = match class {
                PartClass::NetTie => Joint::NetTie,
                PartClass::Jumper => Joint::Jumper,
                PartClass::FerriteBead => Joint::Ferrite,
                PartClass::Inductor => Joint::Inductor,
                PartClass::Resistor if values.get(p).value == Some(0.0) => Joint::ZeroOhm,
                PartClass::Resistor => Joint::Resistor,
                PartClass::Capacitor { .. } => Joint::Capacitor,
                _ => Joint::Part,
            };
            if joint.dc() {
                let mut it = grounds.iter();
                let first = *it.next().expect("two grounds");
                for g in it {
                    let (a, b) = (root(&mut groups, first), root(&mut groups, *g));
                    groups.insert(a.max(b), a.min(b));
                }
            }
            self.ground_links.push(GroundLink {
                part: p,
                grounds,
                joint,
            });
        }
        let mut by_root: BTreeMap<NetId, GroundGroup> = BTreeMap::new();
        let nets: Vec<NetId> = groups.keys().copied().collect();
        for n in nets {
            let r = root(&mut groups, n);
            by_root.entry(r).or_default().grounds.insert(n);
        }
        for link in &self.ground_links {
            if link.joint.dc() {
                let first = *link.grounds.iter().next().expect("two grounds");
                let r = root(&mut groups, first);
                ties.entry(r).or_default().insert(link.part);
            }
        }
        for (r, g) in &mut by_root {
            g.ties = ties.remove(r).unwrap_or_default();
        }
        self.ground_groups = by_root.into_values().collect();
    }
}

/// Whether a pin's name says that a converter switches it: `SW`, `SW2`, `LXA`, `VLXSMPS`, `PH`, `PHASE`
fn is_switch_pin(name: &str) -> bool {
    let is = |w: &str| {
        matches!(
            w,
            "SW" | "VSW" | "SWITCH" | "LX" | "VLX" | "VLXSMPS" | "PH" | "PHASE"
        )
    };
    name.to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .any(|w| is(w) || w.strip_suffix(['A', 'B', 'C', 'D']).is_some_and(is))
}

/// The nets an IC may switch: those on its switch pins ([`is_switch_pin`]), and on a switching regulator's pins named
/// as its output (`OUT` of a buck with an external inductor) or not named at all. An inductor on any other pin is a
/// filter: at a supply input, an internal regulator's output, a CAN or CC line.
fn switched_nets(board: &Board, part: PartId, class: PartClass) -> BTreeSet<NetId> {
    let switcher = class.is_regulator()
        && class
            != PartClass::Regulator {
                kind: Some(RegulatorKind::Ldo),
            };
    board
        .part(part)
        .pins
        .iter()
        .map(|p| board.pin(*p))
        .filter(|p| {
            let input = matches!(
                p.etype.get(),
                Some(EcadPinType::PowerIn | EcadPinType::Input)
            );
            let text = p.function_text();
            let nameless = text.is_empty() || text == "~" || text == p.number;
            // `PH3` of an MCU is a port
            let port = class.is_programmable() && text.starts_with("PH");
            is_switch_pin(text) && !port
                || switcher && !input && (nameless || crate::feed::is_output_name(text))
        })
        .filter_map(|p| p.net)
        .collect()
}

/// Whether an IC on `net` switches it as a converter does
fn is_switched(board: &Board, classes: &PartClasses, net: NetId) -> bool {
    net_pins(board, net)
        .map(|p| board.pin(p).part)
        .filter(|p| classes.get(*p).is_ic())
        .any(|p| switched_nets(board, p, classes.get(p)).contains(&net))
}

/// Whether logic outputs alone drive a net: an output, bidirectional, tri-state, open-collector or open-emitter pin
/// of an IC is on it, and no such pin of a regulator or load switch (its open-drain flags aside), nor one of a
/// generic IC named like a supply output ([`supply_output_name`]): any of those may feed a rail through it
pub fn logic_driven(pins: &[&PinInst], classes: &PartClasses) -> bool {
    let mut logic = false;
    for p in pins {
        if !is_driver(p) {
            continue;
        }
        let class = classes.get(p.part);
        // An open-drain pin of a regulator or load switch is a flag (`FLT`, `PG`), no output
        if p.etype.get() == Some(&EcadPinType::OpenCollector)
            && !supply_output_name(p.function_text())
        {
            logic |= class.is_ic();
            continue;
        }
        if class.is_regulator()
            || class == PartClass::LoadSwitch
            || class == PartClass::Ic && supply_output_name(p.function_text())
        {
            return false;
        }
        logic |= class.is_ic();
    }
    logic
}

/// A pin name a supply output goes by: `OUT`, `VOUT`, `VO`, `OUT2`, or a rail's name (`+5V`, `VDD_OUT`); a regulator
/// of an unknown library is a generic IC, and its output may be typed `output`
fn supply_output_name(name: &str) -> bool {
    name.split('/').any(|alt| {
        let alt = alt.trim().to_uppercase();
        matches!(
            alt.trim_end_matches(|c: char| c.is_ascii_digit()),
            "OUT" | "VO" | "VOUT"
        ) || matches!(read_name(&alt, false).role, NameRole::Rail(_))
    })
}

/// Pin names of a regulator's bootstrap capacitor or resistor: `CB`, `BST`, `BOOT`, `BOOST`, `CBOOT`, `RBOOT`, with
/// a channel number (`BST1`) or an overbar
pub fn is_bootstrap_pin(name: &str) -> bool {
    let name = name.to_uppercase().replace("~{", "").replace('}', "");
    matches!(
        name.trim_end_matches(|c: char| c.is_ascii_digit()),
        "CB" | "CBOOT" | "RBOOT" | "BST" | "BOOT" | "BOOST"
    )
}

/// What a net name says
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NetName {
    pub role: NameRole,
    /// Volts, signed; for a ground none
    pub voltage: Option<f64>,
    /// A negative marker (`NEG`, `VEE`, `V-`, `VNEG`) in the name
    pub negative: bool,
    /// The sign was taken from the negative marker, not written (`5V0_NEG`)
    pub sign_from_marker: bool,
    /// A rail name ending in a sense or set-point suffix (`VIO_S`, `VBUS_SP`): [`SENSE_SUFFIXES`]
    pub sense: bool,
    /// A rail name whose only sign of power is a voltage behind another word (`DATA_5V`, `FAN_12V`), a signal's
    /// level as well as a supply, or `PWR` beside a switch's word (`PWR_SWITCH`), a button's signal as well as a
    /// switched supply
    pub behind_word: bool,
    /// The level the name states if the net is a signal (`DATA_5V`, `UART_TX_3V3`), volts
    pub level: Option<f64>,
}

impl NetName {
    /// The voltage as a fact; on a joined net its rule says which member gave it
    fn voltage_fact(&self, full: &str, strict: bool) -> Option<Fact<f64>> {
        let volts = self.voltage?;
        let rule = self.voltage_rule();
        let rule = match named_voltages(full, strict).first() {
            Some((member, _)) if full.contains(JOIN) => format!("{rule}: {member}"),
            _ => rule.to_owned(),
        };
        Some(Fact::new(volts, derived(rule)))
    }

    fn voltage_rule(&self) -> &'static str {
        if self.sign_from_marker {
            VOLTAGE_BY_NEG
        } else {
            VOLTAGE_BY_NAME
        }
    }
}

/// What a name makes a net
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NameRole {
    /// The name says nothing about power
    #[default]
    None,
    Rail(RailKind),
    Ground(GroundKind),
    /// A signal by a signal word (`VDD_EN`, `SCL_3V3`)
    Signal,
}

/// Words that make a name a signal even with a voltage or a power word in it
const SIGNAL_WORDS: &[&str] = &[
    "EN",
    "ENA",
    "ENABLE",
    "NEN",
    "PG",
    "PGOOD",
    "PWRGD",
    "PWROK",
    "POK",
    "OK",
    "SENSE",
    "SNS",
    "FB",
    "DET",
    "DETECT",
    "MON",
    "ADC",
    "CTRL",
    "CTL",
    "SEL",
    "INT",
    "IRQ",
    "ALERT",
    "FAULT",
    "NFAULT",
    "SCL",
    "SDA",
    "SCK",
    "SCLK",
    "MOSI",
    "MISO",
    "CS",
    "TX",
    "RX",
    "TXD",
    "RXD",
    "CLK",
    "DIV",
    "GATE",
    "DRV",
    "LED",
    "STAT",
    "STATUS",
    "CHG",
    "ON",
    "OFF",
    "RST",
    "RESET",
    "IN_DET",
    "DISCH",
    "DISCHARGE",
    "BST",
    "BOOT",
];

/// The signal words of a line that carries data, where a voltage behind them is the line's level (`UART_TX_3V3`); behind
/// the others it is the rail they are about (`EN_5V`, `PG_3V3`)
const LINE_WORDS: &[&str] = &[
    "SCL", "SDA", "SCK", "SCLK", "MOSI", "MISO", "CS", "TX", "RX", "TXD", "RXD", "CLK",
];

/// Words before a voltage that say supply themselves (`LDO_3V3`)
const SUPPLY_WORDS: &[&str] = &[
    "V", "LDO", "BUCK", "BOOST", "DCDC", "REG", "SUPPLY", "RAIL", "PSU",
];

/// Words that make `PWR` or `POWER` the name of a switch (`PWR_SWITCH`, `POWER_BTN`)
const SWITCH_WORDS: &[&str] = &["SW", "SWITCH", "BTN", "BUTTON", "KEY"];

/// Suffixes that name a copy of a rail rather than the rail (`VIO_S` its sense divider, `VIO_SP` a set point):
/// such a name makes a rail only together with a power pin, power symbol or regulator on the net
const SENSE_SUFFIXES: &[&str] = &["S", "SP"];

/// Power words a rail name starts a token with
const POWER_WORDS: &[(&str, RailKind)] = &[
    ("VDDA", RailKind::Analog),
    ("VCCA", RailKind::Analog),
    ("AVDD", RailKind::Analog),
    ("AVCC", RailKind::Analog),
    ("VREF", RailKind::Reference),
    ("AREF", RailKind::Reference),
    ("VBUS", RailKind::Usb),
    ("VBAT", RailKind::Battery),
    ("VBATT", RailKind::Battery),
    ("BATT", RailKind::Battery),
    ("BAT", RailKind::Battery),
    ("VDD", RailKind::Supply),
    ("VCC", RailKind::Supply),
    ("DVDD", RailKind::Supply),
    ("IOVDD", RailKind::Supply),
    ("PVDD", RailKind::Supply),
    ("VIN", RailKind::Supply),
    ("PVIN", RailKind::Supply),
    ("VSYS", RailKind::Supply),
    ("VOUT", RailKind::Supply),
    ("VIO", RailKind::Supply),
    ("VPP", RailKind::Supply),
    ("VMOT", RailKind::Supply),
    ("VPWR", RailKind::Supply),
    ("VSUP", RailKind::Supply),
    ("VSUPPLY", RailKind::Supply),
    ("VEE", RailKind::Supply),
    ("VNEG", RailKind::Supply),
    ("VPOS", RailKind::Supply),
    ("PWR", RailKind::Supply),
    ("POWER", RailKind::Supply),
    ("V+", RailKind::Supply),
    ("V-", RailKind::Supply),
    ("+V", RailKind::Supply),
];

/// Words that name the way back of a supply (`VIN_RTN`, `24V_RETURN`): no rail, and no ground by the name alone, as
/// a transistor, a shunt or an isolation barrier may be between it and the ground. `RET` is left out: `VDD_RET` is a
/// retention supply.
const RETURN_WORDS: &[&str] = &["RTN", "RETURN"];

/// The ground word a token is, with its kind
fn ground_word(t: &str) -> Option<GroundKind> {
    Some(match t {
        "AGND" | "GNDA" | "VSSA" | "AVSS" | "AGND1" => GroundKind::Analog,
        "DGND" | "GNDD" | "DVSS" => GroundKind::Digital,
        "PGND" | "GNDPWR" | "PWRGND" => GroundKind::Power,
        "GNDISO" | "ISOGND" | "IGND" => GroundKind::Isolated,
        "CHASSIS" | "SHIELD" | "SHLD" | "FRAME" | "CGND" | "GNDCHASSIS" => GroundKind::Chassis,
        "EARTH" | "PE" => GroundKind::Earth,
        "GND" | "VSS" | "0V" | "SGND" | "GNDREF" => GroundKind::Signal,
        _ if t.starts_with("GND") && t[3..].chars().all(|c| c.is_ascii_digit()) => {
            GroundKind::Signal
        }
        _ if t.starts_with("VSS") && t[3..].chars().all(|c| c.is_ascii_alphanumeric()) => {
            GroundKind::Signal
        }
        _ => return None,
    })
}

/// A voltage token: `3V3`, `+3V3`, `-5V`, `+5V`, `12V0`, `3.3V`, `+3.3V`, `3P3V`. Strict: only `+` with the RKM
/// decimals (`+3V3`, `+12V0`). Returns the signed volts and whether a sign was written.
pub fn voltage_token(t: &str, strict: bool) -> Option<(f64, bool)> {
    let (sign, body) = match t.as_bytes().first()? {
        b'+' => (Some(1.0), &t[1..]),
        b'-' => (Some(-1.0), &t[1..]),
        _ => (None, t),
    };
    if strict && sign != Some(1.0) {
        return None;
    }
    let b = body.as_bytes();
    let whole = b.iter().take_while(|c| c.is_ascii_digit()).count();
    if whole == 0 {
        return None;
    }
    let rest = &body[whole..];
    let v: f64 = if let Some(frac) = rest.strip_prefix('V') {
        // `3V3`, `5V`
        if !frac.chars().all(|c| c.is_ascii_digit()) || strict && frac.is_empty() {
            return None;
        }
        format!(
            "{}.{}",
            &body[..whole],
            if frac.is_empty() { "0" } else { frac }
        )
        .parse()
        .ok()?
    } else if !strict
        && let Some(r) = rest.strip_prefix(['.', 'P'])
        && let Some(frac) = r.strip_suffix('V')
        && !frac.is_empty()
        && frac.chars().all(|c| c.is_ascii_digit())
    {
        // `3.3V`, `3P3V`
        format!("{}.{}", &body[..whole], frac).parse().ok()?
    } else {
        return None;
    };
    Some((v * sign.unwrap_or(1.0), sign.is_some()))
}

/// A name KiCad gives a net nobody named: `Net-(R1-Pad2)`, `unconnected-(J3-Shield-Pad6)`. Its words are a part's
/// and a pin's, never a rail's or a ground's.
pub fn is_auto_name(full: &str) -> bool {
    let full = erc_model::system::primary_name(full);
    let leaf = full.rsplit('/').next().unwrap_or(full);
    leaf.starts_with("Net-(") || leaf.starts_with("unconnected-(")
}

/// The ground a pin name states, for the ground-pin rule: `GND`, `VSS`, `AGND`, `PGND`; a shield, chassis or earth
/// pin is left out (a connector shell goes to ground through an RC on purpose, it does not make its net a ground)
pub fn ground_pin_word(name: &str) -> Option<GroundKind> {
    match read_name(name, false).role {
        NameRole::Ground(GroundKind::Chassis | GroundKind::Earth) => None,
        NameRole::Ground(k) => Some(k),
        _ => None,
    }
}

/// Reads a net's name; a name KiCad made up reads as nothing
fn net_name_of(net: &Net, strict: bool) -> NetName {
    if matches!(net.kind, NetKind::Auto | NetKind::Unconnected) {
        NetName::default()
    } else {
        read_name(&net.name, strict)
    }
}

/// Reads a net name by the power name grammar (architecture §1.4); the sheet path (`/Power/`) is left out, and a
/// KiCad auto name ([`is_auto_name`]) reads as nothing. A joined net of linked boards (NET-13) takes its role from the
/// first member that says one and its voltage from the first that names one, the host's first
/// (`/VIN = sub/+12V` is 12 V); [`named_voltages`] gives them all.
pub fn read_name(full: &str, strict: bool) -> NetName {
    let mut members = full.split(JOIN).map(|m| read_member(m, strict));
    let mut out = members.next().unwrap_or_default();
    for member in members {
        let is_rail = matches!(member.role, NameRole::Rail(_));
        if out.role == NameRole::None {
            out = NetName {
                level: out.level.or(member.level),
                ..member
            };
            continue;
        }
        out.level = out.level.or(member.level);
        if matches!(out.role, NameRole::Rail(_)) && is_rail {
            out.sense &= member.sense;
            out.behind_word &= member.behind_word;
        }
        if out.voltage.is_none() && !matches!(out.role, NameRole::Ground(_)) {
            out.voltage = member.voltage;
            out.sign_from_marker = member.sign_from_marker;
        }
    }
    out
}

/// Every member of a joined net whose name states a voltage, with it, the host's first; of a net of one board its
/// name alone. The first is the one [`read_name`] goes by.
pub fn named_voltages(full: &str, strict: bool) -> Vec<(&str, f64)> {
    full.split(JOIN)
        .filter_map(|m| Some((m, read_member(m, strict).voltage?)))
        .collect()
}

/// Reads the name of one board's net
fn read_member(full: &str, strict: bool) -> NetName {
    if is_auto_name(full) {
        return NetName::default();
    }
    let base = full.rsplit('/').next().unwrap_or(full).to_uppercase();
    // `~{...}` overbars are not part of the word
    let base = base.replace("~{", "").replace('}', "");
    let tokens: Vec<&str> = base.split(['_', ' ']).filter(|t| !t.is_empty()).collect();
    let mut out = NetName::default();
    if tokens.is_empty() {
        return out;
    }
    // `SCL1`, `EN2`: a signal word with its number
    let word = |t: &str| t.trim_end_matches(|c: char| c.is_ascii_digit()).to_owned();
    let last_voltage = match tokens[..] {
        [_, .., last] => voltage_token(last, strict).map(|(v, _)| v),
        _ => None,
    };
    let mut signal_words = tokens
        .iter()
        .map(|t| word(t))
        .filter(|w| SIGNAL_WORDS.contains(&w.as_str()))
        .peekable();
    if signal_words.peek().is_some() {
        out.role = NameRole::Signal;
        if signal_words.all(|w| LINE_WORDS.contains(&w.as_str())) {
            out.level = last_voltage;
        }
        return out;
    }
    out.negative = tokens
        .iter()
        .any(|t| matches!(*t, "NEG" | "VEE" | "VNEG" | "V-" | "N") || t.starts_with("VEE"));
    if let Some(kind) = tokens.iter().find_map(|t| ground_word(t)) {
        // `GND_ISO`, `ISO_GND`: an isolated ground
        let kind = if kind == GroundKind::Signal && tokens.contains(&"ISO") {
            GroundKind::Isolated
        } else {
            kind
        };
        out.role = NameRole::Ground(kind);
        return out;
    }
    if tokens
        .iter()
        .any(|t| RETURN_WORDS.contains(&t.trim_end_matches(|c: char| c.is_ascii_digit())))
    {
        return NetName::default();
    }
    let mut role = None;
    let mut voltage = None;
    // Whether anything but a voltage behind another word says supply
    let mut says_supply = tokens
        .iter()
        .any(|t| SUPPLY_WORDS.contains(&word(t).as_str()));
    let names_switch = tokens
        .iter()
        .any(|t| SWITCH_WORDS.contains(&word(t).as_str()));
    for (i, t) in tokens.iter().enumerate() {
        if let Some(v) = voltage_token(t, strict) {
            says_supply |= i == 0 || v.1;
            voltage.get_or_insert(v);
            role.get_or_insert(RailKind::Supply);
            continue;
        }
        // A power word, alone or with a voltage or a number glued on (`VCC3V3`, `VDD1V8`, `VIN1`); `VDD` and
        // `VCC` also with letters (`VDDIO`, `VCCINT`, `VDDCORE`); `+V...` only with its `+`
        let matched = POWER_WORDS.iter().find_map(|(w, kind)| {
            let rest = if w.starts_with('+') || w.ends_with(['+', '-']) {
                t.strip_prefix(w)?
            } else {
                t.trim_start_matches('+').strip_prefix(w)?
            };
            let glued = voltage_token(rest, strict);
            let letters = matches!(*w, "VDD" | "VCC" | "AVDD" | "DVDD" | "PVDD")
                && rest.chars().all(|c| c.is_ascii_alphanumeric());
            (rest.is_empty()
                || glued.is_some()
                || rest.chars().all(|c| c.is_ascii_digit())
                || letters
                || *w == "+V")
                .then_some((*w, *kind, glued))
        });
        if let Some((power_word, kind, glued)) = matched {
            says_supply |= !(names_switch && matches!(power_word, "PWR" | "POWER"));
            if let Some(v) = glued {
                voltage.get_or_insert(v);
            }
            // The kind of a specific word wins over a plain supply
            if role.is_none_or(|r| r == RailKind::Supply) {
                role = Some(kind);
            }
            continue;
        }
        // `3V3A`: an analog rail by its suffix
        if let Some(v) = t.strip_suffix('A').and_then(|s| voltage_token(s, strict)) {
            says_supply |= i == 0 || v.1;
            voltage.get_or_insert(v);
            role = Some(RailKind::Analog);
        }
    }
    if let Some(mut kind) = role {
        if tokens
            .iter()
            .any(|t| matches!(*t, "A" | "ANA" | "ANALOG" | "AVDD"))
            && kind == RailKind::Supply
        {
            kind = RailKind::Analog;
        }
        out.role = NameRole::Rail(kind);
        out.behind_word = !says_supply;
        // `SW_5V` switches a 5 V rail, at a level its name does not state
        if out.behind_word && !tokens.iter().any(|t| word(t) == "SW") {
            out.level = last_voltage;
        }
        out.sense = tokens.len() > 1 && tokens.last().is_some_and(|t| SENSE_SUFFIXES.contains(t));
        if let Some((v, signed)) = voltage {
            if !signed && out.negative && v > 0.0 {
                out.voltage = Some(-v);
                out.sign_from_marker = true;
            } else {
                out.voltage = Some(v);
            }
        }
    }
    out
}

/// The voltage a rail name gives, volts, signed (`+3V3` is 3.3, `VDD_1V8` 1.8, `-5V` -5, `5V0_NEG` -5). Strict:
/// only from `+xVy`.
pub fn name_voltage(name: &str, strict: bool) -> Option<f64> {
    read_name(name, strict).voltage
}

/// [`name_voltage`] as a fact; on a joined net of linked boards its rule names the member that gives it
pub fn name_voltage_fact(name: &str, strict: bool) -> Option<Fact<f64>> {
    read_name(name, strict).voltage_fact(name, strict)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(n: &str) -> NameRole {
        read_name(n, false).role
    }

    #[test]
    fn switch_pins() {
        for n in [
            "SW", "sw2", "LXA", "LX2", "VLXSMPS", "PH", "PHASE", "SW/BOOT",
        ] {
            assert!(is_switch_pin(n), "{n}");
        }
        for n in [
            "VPHY", "VPLL", "CANH", "C_CC", "VIN", "SWDIO", "SWCLK", "SWO", "EN", "",
        ] {
            assert!(!is_switch_pin(n), "{n}");
        }
    }

    #[test]
    fn voltages_in_names() {
        let strict = |n| name_voltage(n, true);
        assert_eq!(strict("+3V3"), Some(3.3));
        assert_eq!(strict("/VDD_+1V25"), Some(1.25));
        assert_eq!(strict("+12V0_IN"), Some(12.0));
        assert_eq!(strict("3V3"), None, "only with the +");
        assert_eq!(strict("+5V"), None, "no decimals");
        let loose = |n| name_voltage(n, false);
        assert_eq!(loose("VDD_1V8"), Some(1.8));
        assert_eq!(loose("VDD_12V5"), Some(12.5));
        assert_eq!(loose("+3.3V"), Some(3.3));
        assert_eq!(loose("+5V"), Some(5.0));
        assert_eq!(loose("-5V"), Some(-5.0));
        assert_eq!(loose("-12V0"), Some(-12.0));
        assert_eq!(loose("5V0_NEG"), Some(-5.0));
        assert_eq!(loose("VCC3V3"), Some(3.3));
        assert_eq!(loose("3P3V"), Some(3.3));
        assert_eq!(loose("/Power/+3V3_LDO"), Some(3.3));
        assert_eq!(loose("VBUS"), None);
        assert_eq!(loose("SCL1_3V3"), None, "a signal");
        assert!(read_name("5V0_NEG", false).sign_from_marker);
        assert!(!read_name("-5V0", false).sign_from_marker);
    }

    #[test]
    fn a_voltage_behind_another_word_is_a_level_as_well() {
        for (n, level) in [
            ("DATA_5V", Some(5.0)),
            ("/IO/DATA_N_3V3", Some(3.3)),
            ("FAN_12V", Some(12.0)),
            ("SW_5V", None),
            ("DUT_3V3_HDR", None),
        ] {
            let name = read_name(n, false);
            assert!(name.behind_word, "{n}");
            assert_eq!(name.level, level, "{n}");
        }
        for n in [
            "+3V3", "3V3_LDO", "LDO_3V3", "VDD_1V8", "SYS_+5V", "VCC3V3", "USB_VBUS", "V_5V",
            "12V0_IN", "3V3A",
        ] {
            assert!(!read_name(n, false).behind_word, "{n}");
        }
        let level = |n| read_name(n, false).level;
        assert_eq!(level("UART_TX_3V3"), Some(3.3));
        assert_eq!(level("SCL1_1V8"), Some(1.8));
        for n in [
            "EN_5V",
            "PG_3V3",
            "24V_EN",
            "TX_EN_3V3",
            "5V_TX",
            "TX",
            "+5V",
        ] {
            assert_eq!(level(n), None, "{n}");
        }
    }

    #[test]
    fn a_joined_net_reads_through_its_members() {
        let read = |n| read_name(n, false);
        let vin = read("/VIN = sub/+12V");
        assert_eq!(vin.role, NameRole::Rail(RailKind::Supply));
        assert_eq!(vin.voltage, Some(12.0));
        assert_eq!(
            name_voltage("+5V = sub/+12V", false),
            Some(5.0),
            "the first"
        );
        assert_eq!(name_voltage("/VEE = sub/5V0_NEG", false), Some(-5.0));
        assert_eq!(
            read("/P1 = sub/GND").role,
            NameRole::Ground(GroundKind::Signal)
        );
        assert_eq!(read("GND = sub/+12V").voltage, None, "a ground");
        assert_eq!(
            read("/P1 = sub/VBAT").role,
            NameRole::Rail(RailKind::Battery)
        );
        assert_eq!(read("/PWR_EN = sub/P1").role, NameRole::Signal);
        assert!(!read("/AUX_5V = sub/+5V").behind_word, "+5V says supply");
        assert!(read("/AUX_5V = sub/IO_5V").behind_word);
        assert_eq!(read("Net-(J1-Pin_1) = sub/+3V3").voltage, Some(3.3));
        assert_eq!(
            named_voltages("/VIN = a/+5V = a/P2 = b/+12V", false),
            [("a/+5V", 5.0), ("b/+12V", 12.0)]
        );
        let rule = |n: &str| match read_name(n, false).voltage_fact(n, false).unwrap().source {
            Provenance::Derived { rule } => rule,
            other => panic!("{other:?}"),
        };
        assert_eq!(rule("+5V"), "voltage from the net name");
        assert_eq!(
            rule("/VIN = sub/+12V"),
            "voltage from the net name: sub/+12V"
        );
    }

    /// A test schematic of the analyses with its power structure
    fn power_of(schematic: &str) -> (Board, Power) {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../test_schematics/analyses");
        let board = erc_kicad::project::read(
            &erc_model::DirFiles(dir.into()),
            schematic,
            &erc_model::ImportOptions::default(),
        )
        .unwrap()
        .design
        .boards
        .remove(0);
        let classes = PartClasses::of(&board);
        let view = board.view(None);
        let power = Power::of(view, &classes, &Values::of(view, &classes));
        (board, power)
    }

    fn sorted_names(board: &Board, nets: Vec<&NetId>) -> Vec<String> {
        let mut names: Vec<String> = nets.iter().map(|n| board.net(**n).name.clone()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_power_pin_alone_is_not_always_a_rail() {
        let (board, power) = power_of("net-5_power_pins_without_a_rail.kicad_sch");
        // Not the pump nets of M1, the jack's outputs into bridge D1, the open output of U2 or the button's net. The
        // pins of U1 are named like a pump's but no capacitor joins them, `FEED` leaves a jack for a load, and a chip
        // takes its supply from `PWR_SW`.
        assert_eq!(
            sorted_names(&board, power.rails.keys().collect()),
            ["+3V3", "/FEED", "/LONE_N", "/LONE_P", "/PWR_SW"]
        );
        assert_eq!(
            sorted_names(&board, power.flying_nodes.iter().collect()),
            ["/PUMP_N", "/PUMP_P"]
        );
    }

    #[test]
    fn the_power_word_of_a_switch() {
        for n in ["PWR_SWITCH", "/Panel/POWER_BTN", "PWR_SW1", "PWR_KEY"] {
            assert!(read_name(n, false).behind_word, "{n}");
        }
        for n in ["PWR", "+5V_PWR_SW", "VBUS_SW", "PWR_IN", "VBAT_SWITCH"] {
            let name = read_name(n, false);
            assert!(matches!(name.role, NameRole::Rail(_)), "{n}");
            assert!(!name.behind_word, "{n}");
        }
    }

    #[test]
    fn flying_capacitor_pins() {
        for (a, b) in [("C1P", "C1N"), ("CP+", "CP-"), ("CFLY_H", "CFLY_L")] {
            assert!(flying_stem(a).is_some(), "{a}");
            assert_eq!(flying_stem(a), flying_stem(b), "{a} {b}");
        }
        assert_ne!(flying_stem("C1P"), flying_stem("C2N"));
        for n in ["VCC", "VBAT", "COMP", "SCL", "CS"] {
            assert_eq!(flying_stem(n), None, "{n}");
        }
    }

    #[test]
    fn signals_and_rails_of_like_names() {
        let (board, power) = power_of("net-5_voltage_behind_a_word.kicad_sch");
        let names = |nets| sorted_names(&board, nets);
        assert_eq!(
            names(power.rails.keys().collect()),
            [
                "+5V",
                "/AUX_5V",
                "/BULK_5V",
                "/FAN_5V",
                "/FUSED_5V",
                "/HDR_5V",
                "/LAMP_5V",
                "/LOGIC_5V",
                "/MOD_3V3",
                "/MOTOR_5V"
            ]
        );
        // `SW_5V` states no level. The second channel of Q1 has no rail, and JP2 sets a level for U4
        assert_eq!(
            names(power.levels.keys().collect()),
            [
                "/DATA_5V",
                "/HEATER_5V",
                "/PULLED_5V",
                "/SPARE_5V",
                "/STRAP_5V",
                "/UART_TX_3V3",
                "/VALVE_5V"
            ]
        );
    }

    #[test]
    fn ends_of_one_channel() {
        let p = PartClass::Mosfet {
            channel: Some(Channel::P),
        };
        for (a, b) in [("D", "S"), ("S1", "D1"), ("D2", "S"), ("Drain", "Source")] {
            assert!(is_channel(p, a, b), "{a} {b}");
        }
        for (a, b) in [("D1", "S2"), ("D1", "D2"), ("D", "G"), ("S", "S")] {
            assert!(!is_channel(p, a, b), "{a} {b}");
        }
        let n = PartClass::Mosfet {
            channel: Some(Channel::N),
        };
        assert!(!is_channel(n, "D", "S"));
    }

    #[test]
    fn auto_names_read_as_nothing() {
        for n in [
            "unconnected-(J3-Shield-Pad6)",
            "Net-(U1-GND)",
            "Net-(R1-Pad2)",
            "/Power/Net-(C3-Pad1)",
            "unconnected-(U2-VDD-Pad1)",
        ] {
            assert!(is_auto_name(n), "{n}");
            assert_eq!(role(n), NameRole::None, "{n}");
        }
        assert!(!is_auto_name("NET_1"));
        assert_eq!(role("SHIELD"), NameRole::Ground(GroundKind::Chassis));
    }

    #[test]
    fn ground_pin_words() {
        assert_eq!(ground_pin_word("GND"), Some(GroundKind::Signal));
        assert_eq!(ground_pin_word("AGND"), Some(GroundKind::Analog));
        assert_eq!(ground_pin_word("VSS"), Some(GroundKind::Signal));
        assert_eq!(
            ground_pin_word("Shield"),
            None,
            "a shell pin makes no ground"
        );
        assert_eq!(ground_pin_word("EARTH"), None);
        assert_eq!(ground_pin_word("VDD"), None);
    }

    #[test]
    fn roles_by_name() {
        assert_eq!(role("+3V3"), NameRole::Rail(RailKind::Supply));
        assert_eq!(role("VBUS"), NameRole::Rail(RailKind::Usb));
        assert_eq!(role("/USB/VBUS"), NameRole::Rail(RailKind::Usb));
        assert_eq!(role("VBAT"), NameRole::Rail(RailKind::Battery));
        assert_eq!(role("VDDA"), NameRole::Rail(RailKind::Analog));
        assert_eq!(role("+3V3A"), NameRole::Rail(RailKind::Analog));
        assert_eq!(role("3V3_ANA"), NameRole::Rail(RailKind::Analog));
        assert_eq!(role("VREF"), NameRole::Rail(RailKind::Reference));
        assert_eq!(role("+VIN"), NameRole::Rail(RailKind::Supply));
        assert_eq!(role("+VDC"), NameRole::Rail(RailKind::Supply));
        assert_eq!(role("V+"), NameRole::Rail(RailKind::Supply));
        assert_eq!(role("VIN1"), NameRole::Rail(RailKind::Supply));
        assert_eq!(
            role("VEE"),
            NameRole::Rail(RailKind::Supply),
            "a negative rail, no ground"
        );
        assert!(read_name("VEE", false).negative);
        assert_eq!(role("GND"), NameRole::Ground(GroundKind::Signal));
        assert_eq!(role("AGND"), NameRole::Ground(GroundKind::Analog));
        assert_eq!(role("PGND"), NameRole::Ground(GroundKind::Power));
        assert_eq!(role("GND_ISO"), NameRole::Ground(GroundKind::Isolated));
        assert_eq!(role("ISO_GND"), NameRole::Ground(GroundKind::Isolated));
        assert_eq!(role("CHASSIS"), NameRole::Ground(GroundKind::Chassis));
        assert_eq!(role("VSS"), NameRole::Ground(GroundKind::Signal));
        assert_eq!(role("GND2"), NameRole::Ground(GroundKind::Signal));
        assert_eq!(role("VDD_EN"), NameRole::Signal);
        assert_eq!(role("PWR_EN"), NameRole::Signal);
        assert_eq!(role("SCL1_3V3"), NameRole::Signal);
        assert_eq!(role("PGND_SNS"), NameRole::Signal);
        assert_eq!(
            role("ISO_5V"),
            NameRole::Rail(RailKind::Supply),
            "ISO is no ground by itself"
        );
        assert_eq!(role("/MCU/SWDIO"), NameRole::None);
        assert_eq!(role("VDDIO"), NameRole::Rail(RailKind::Supply));
        assert_eq!(role("VCCINT_1V0"), NameRole::Rail(RailKind::Supply));
        assert_eq!(role("VSYNC"), NameRole::None, "+V only with its +");
        assert_eq!(role("VINT"), NameRole::None);
        assert_eq!(role("VIO_DISCH"), NameRole::Signal, "a discharge control");
        assert_eq!(role("/Power/5V0_BST"), NameRole::Signal, "a bootstrap node");
        assert_eq!(role("BOOT_3V3"), NameRole::Signal);
        assert_eq!(
            role("+12V_BOOST"),
            NameRole::Rail(RailKind::Supply),
            "a boost converter's output"
        );
    }

    #[test]
    fn a_supply_return_is_no_rail() {
        for n in ["/Power/VIN_RTN", "24V_RTN", "+12V_RETURN", "VBUS_RTN1"] {
            assert_eq!(read_name(n, false), NetName::default(), "{n}");
        }
        assert_eq!(role("GND_RTN"), NameRole::Ground(GroundKind::Signal));
        assert_eq!(role("VIN_RTN_SENSE"), NameRole::Signal);
        assert_eq!(
            role("VDD_RET"),
            NameRole::Rail(RailKind::Supply),
            "a retention supply"
        );
    }

    #[test]
    fn bootstrap_pins() {
        for n in [
            "CB", "CBOOT", "RBOOT", "BST", "BST1", "boot", "BOOST", "~{BOOT}",
        ] {
            assert!(is_bootstrap_pin(n), "{n}");
        }
        for n in ["BOOT0/PB8", "VBOOST", "SW", "CBYP"] {
            assert!(!is_bootstrap_pin(n), "{n}");
        }
    }

    #[test]
    fn supply_output_names() {
        for n in ["OUT", "VOUT", "VO", "OUT2", "+5V", "VDD_OUT", "SW/OUT"] {
            assert!(supply_output_name(n), "{n}");
        }
        for n in ["PRTPWR1/BC_EN1", "Y", "PA10", "QG", "OUTA_EN"] {
            assert!(!supply_output_name(n), "{n}");
        }
    }

    #[test]
    fn sense_suffixes() {
        for n in ["/MCU/VIO_S", "VBUS_PLUG_S", "VIO_SP"] {
            let name = read_name(n, false);
            assert!(name.sense, "{n}");
            assert!(matches!(name.role, NameRole::Rail(_)), "{n}");
        }
        for n in ["VIO", "+3V3", "VBUS_PLUG", "S", "+5V_SW"] {
            assert!(!read_name(n, false).sense, "{n}");
        }
    }
}
