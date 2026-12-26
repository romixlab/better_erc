//! What one part does, in a few words: what the analyses and the part data know of it first, then its description. A
//! part of which nothing is known has no words.

use super::connector;
use crate::workspace::Circuit;
use crate::workspace::query::blocks::{At, BlockKind, Boards, HarnessKind, serve};
use crate::workspace::query::stated;
use erc_analysis::buses::{InterfaceKind, MemberRole};
use erc_analysis::i2c::Node;
use erc_analysis::names::base;
use erc_analysis::pins::PinUse;
use erc_analysis::power::is_auto_name;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::class::{DiodeKind, MemoryKind, RegulatorKind, TransceiverKind, TranslatorClass};
use erc_model::{NetId, Part, PartClass, PartId, Unit, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

/// The interfaces of a part in the order a line names them: those that leave the board first
const PORTS: [HarnessKind; 17] = [
    HarnessKind::Interface(InterfaceKind::Can),
    HarnessKind::Interface(InterfaceKind::Rs485),
    HarnessKind::Interface(InterfaceKind::Lin),
    HarnessKind::Interface(InterfaceKind::Usb),
    HarnessKind::Interface(InterfaceKind::Rmii),
    HarnessKind::Interface(InterfaceKind::Mdio),
    HarnessKind::Interface(InterfaceKind::HighSpeed),
    HarnessKind::Interface(InterfaceKind::Mipi),
    HarnessKind::Interface(InterfaceKind::Ddr),
    HarnessKind::Interface(InterfaceKind::Sd),
    HarnessKind::Interface(InterfaceKind::Qspi),
    HarnessKind::Interface(InterfaceKind::Spi),
    HarnessKind::I2c,
    HarnessKind::Interface(InterfaceKind::Uart),
    HarnessKind::Interface(InterfaceKind::I2s),
    HarnessKind::Interface(InterfaceKind::OneWire),
    HarnessKind::Interface(InterfaceKind::Debug),
];

const DEBUG: HarnessKind = HarnessKind::Interface(InterfaceKind::Debug);

/// How the part numbers of a controller family begin, in upper case, and what the family is called
const FAMILIES: &[(&str, &str)] = &[
    ("STM32", "STM32"),
    ("GD32", "GD32"),
    ("CH32", "CH32"),
    ("ESP32", "ESP32"),
    ("ESP8266", "ESP8266"),
    ("NRF51", "nRF51"),
    ("NRF52", "nRF52"),
    ("NRF53", "nRF53"),
    ("NRF54", "nRF54"),
    ("NRF91", "nRF91"),
    ("RP2040", "RP2040"),
    ("RP2350", "RP2350"),
    ("ATMEGA", "ATmega"),
    ("ATTINY", "ATtiny"),
    ("ATSAM", "SAM"),
    ("MIMXRT", "i.MX RT"),
    ("MSP430", "MSP430"),
    ("MSPM0", "MSPM0"),
    ("LPC", "LPC"),
    ("DSPIC", "dsPIC"),
    ("PIC1", "PIC"),
    ("PIC2", "PIC"),
    ("PIC3", "PIC"),
    ("EFM32", "EFM32"),
    ("EFR32", "EFR32"),
    ("ICE40", "iCE40"),
    ("LFE5", "ECP5"),
];

/// The words by which a description calls a part a sensor
const SENSORS: &[&str] = &[
    "sensor",
    "sensors",
    "accelerometer",
    "gyroscope",
    "magnetometer",
    "thermometer",
    "barometer",
    "imu",
];

/// What follows `sensor` in the description of a part that only works with one
const NO_SENSORS: &[&str] = &[
    "signal",
    "interface",
    "conditioner",
    "hub",
    "amplifier",
    "controller",
];

/// What the words of a sensor's description say it measures
const MEASURED: &[(&str, &str)] = &[
    ("temperature", "temperature"),
    ("thermometer", "temperature"),
    ("humidity", "humidity"),
    ("pressure", "pressure"),
    ("barometer", "pressure"),
    ("barometric", "pressure"),
    ("accelerometer", "acceleration"),
    ("acceleration", "acceleration"),
    ("imu", "acceleration"),
    ("gyroscope", "rotation"),
    ("imu", "rotation"),
    ("magnetometer", "magnetic field"),
    ("magnetic", "magnetic field"),
    ("hall", "magnetic field"),
    ("light", "light"),
    ("colour", "colour"),
    ("color", "colour"),
    ("proximity", "proximity"),
    ("distance", "distance"),
    ("flight", "distance"),
    ("motion", "motion"),
    ("gas", "gas"),
    ("current", "current"),
];

/// Parts that measure a supply and are not called a sensor
const MONITORS: &[&str] = &[
    "power monitor",
    "current monitor",
    "current shunt monitor",
    "current sense amplifier",
    "current-sense amplifier",
];

/// What a part is that has a monitor besides, when a description names it first
const HAS_MONITOR: &[&str] = &[
    "driver",
    "controller",
    "microcontroller",
    "converter",
    "regulator",
    "charger",
    "switch",
    "transceiver",
];

/// `a`, `a and b`, `a, b and c`
pub(super) fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The text with a capital at its start, unless its first word is written with one further in (`nRF52`)
pub(super) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if chars.clone().next().is_some_and(char::is_uppercase) {
        return text.to_owned();
    }
    first.to_uppercase().chain(chars).collect()
}

/// What a part is and what is known of it, so that the same parts can be counted
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Phrase {
    /// `buck`
    pub one: String,
    /// `buck converters`
    pub many: String,
    /// What follows either (` 12 V to 5 V`)
    pub tail: String,
    /// Whether it says more than what the class of the part does
    pub is_told: bool,
}

impl Phrase {
    pub fn new(one: impl Into<String>, many: impl Into<String>) -> Phrase {
        Phrase {
            one: one.into(),
            many: many.into(),
            tail: String::new(),
            is_told: false,
        }
    }

    /// Adds what is known; an empty text is nothing
    pub fn with(mut self, tail: &str) -> Phrase {
        self.tail.push_str(tail);
        self.is_told |= !tail.is_empty();
        self
    }

    /// `buck 12 V to 5 V`, `2 buck converters 12 V to 5 V`
    pub fn counted(&self, count: usize) -> String {
        match count {
            1 => format!("{}{}", self.one, self.tail),
            _ => format!("{count} {}{}", self.many, self.tail),
        }
    }
}

/// The rail a transistor takes power from, and the one it gives it to
#[derive(Clone, Copy)]
pub(super) struct Switched {
    pub from: NetId,
    pub to: NetId,
}

/// What a converter makes of an input
struct Way {
    kind: ConverterKind,
    from: Option<String>,
    to: Vec<String>,
}

/// A part with all that is known of it
#[derive(Clone, Copy)]
pub(super) struct Known<'b, 's> {
    pub boards: &'b Boards<'s>,
    pub at: At,
    pub circuit: &'s Circuit,
    /// The part in the circuit
    pub id: PartId,
    pub class: PartClass,
}

impl<'b, 's> Known<'b, 's> {
    /// `None` for a part that the circuit does not have
    pub fn of(boards: &'b Boards<'s>, at: At) -> Option<Known<'b, 's>> {
        let circuit = boards.on.get(&at.0)?.circuit;
        Some(Known {
            boards,
            at,
            circuit,
            id: circuit.part(at.0, at.1)?,
            class: boards.class(at),
        })
    }

    pub fn part(&self) -> &'s Part {
        self.boards.board(self.at.0).part(self.at.1)
    }

    /// The part's own description, else that of its library symbol
    fn description(&self) -> Option<String> {
        let part = self.part();
        let own = part.field("Description").and_then(stated);
        own.or_else(|| {
            let symbols = &self.boards.board(self.at.0).symbols;
            stated(&symbols[part.symbol?.index()].description)
        })
    }

    /// The description up to what it adds to the name of the part (`8-bit DAC` of `8-bit DAC, SPI`), as written
    fn clause(&self) -> Option<String> {
        let text = self.description()?;
        let clause = first_clause(&text);
        (!clause.is_empty()).then(|| clause.to_owned())
    }

    /// What kind of block is made around it
    pub fn kind(&self) -> BlockKind {
        if let Some(kind) = kind_of_class(self.class) {
            return kind;
        }
        if self.converters().next().is_some() {
            return BlockKind::Supply;
        }
        if matches!(self.class, PartClass::Diode { .. }) && self.protects() {
            return BlockKind::Protection;
        }
        if !self.class.is_ic() {
            return BlockKind::Other;
        }
        if self.sensor().is_some() {
            BlockKind::Sensor
        } else if self.protects() {
            BlockKind::Protection
        } else if self.class == PartClass::Ic && self.turns_an_interface() {
            BlockKind::Interface
        } else {
            BlockKind::Other
        }
    }

    /// Whether the description calls the part a protection. An IC with a protection of its own says so further on.
    fn protects(&self) -> bool {
        let clause = self.clause().unwrap_or_default().to_lowercase();
        let has = |word: &str| {
            clause
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w == word)
        };
        has("tvs") || has("protector") || (has("protection") && (has("esd") || has("surge")))
    }

    /// Whether a part turns one interface into another: a role of the analyses, else its description
    fn turns_an_interface(&self) -> bool {
        let interfaces = &self.circuit.analyses.interfaces.interfaces;
        let mut members = interfaces.iter().flat_map(|i| &i.members);
        if members.any(|m| m.part == self.id && m.role == MemberRole::Transceiver) {
            return true;
        }
        let clause = self.clause().unwrap_or_default().to_lowercase();
        let words: BTreeSet<&str> = clause.split(|c: char| !c.is_alphanumeric()).collect();
        let named = ["usb", "uart", "serial", "spi", "i2c", "ethernet", "pcie"];
        let named = named.iter().filter(|w| words.contains(*w)).count();
        words.contains("expander")
            || (words.contains("hub") && words.contains("usb"))
            || (words.contains("usb") && (words.contains("transceiver") || words.contains("uart")))
            || (named > 1 && (words.contains("bridge") || words.contains("interface")))
    }

    /// What a transistor does that a block is made around, `None` where it switches no rail. Of two back to back,
    /// another of the block's `parts` gives the rail.
    pub fn as_switch(&self, parts: &BTreeSet<At>) -> Option<Switched> {
        let own = self.switched(parts);
        own.or_else(|| {
            let others = parts.iter().filter(|_| self.class.is_transistor());
            let mut others = others.filter_map(|at| Known::of(self.boards, *at));
            others.find_map(|other| other.switched(parts))
        })
    }

    /// The rail this transistor itself gives power to, with where the block with `parts` takes it from
    pub fn switched(&self, parts: &BTreeSet<At>) -> Option<Switched> {
        if !self.class.is_transistor() {
            return None;
        }
        let feed = serve::switched(self.circuit).find(|feed| feed.part == self.id)?;
        let in_block = |part: PartId| {
            let mut ids = parts.iter().filter(|(board, _)| *board == self.at.0);
            ids.any(|(board, id)| self.circuit.part(*board, *id) == Some(part))
        };
        // The net between two back to back is an inner one
        let mut before = self.circuit.analyses.power_states.feeds.iter();
        let before = before.find(|f| f.to == feed.from && in_block(f.part));
        Some(Switched {
            from: before.map_or(feed.from, |f| f.from),
            to: feed.to,
        })
    }

    /// `switch 5 V to +5V_SW`
    pub fn switch_of(&self, switched: Switched) -> Phrase {
        let from = self.rail(switched.from);
        let from = from.map(|from| format!(" {from}")).unwrap_or_default();
        let to = self.output(switched.to);
        let to = to.map(|to| format!(" to {to}")).unwrap_or_default();
        Phrase::new("switch", "switches").with(&format!("{from}{to}"))
    }

    /// What a net that a switch gives power to is called. Its voltage is that of the input: only the name says more.
    pub fn output(&self, net: NetId) -> Option<String> {
        self.name(net).or_else(|| self.rail(net))
    }

    /// The line of the part's own block
    pub fn text(&self) -> Option<String> {
        if self.class.is_connector() || self.class == PartClass::Mated {
            return connector::Plug::of(self).text(|| self.description());
        }
        let phrase = self.phrase();
        let told = phrase.as_ref().filter(|p| p.is_told);
        let told = told.map(|p| match self.current() {
            Some(current) => format!("{}, {current}", capital(&p.counted(1))),
            None => capital(&p.counted(1)),
        });
        let plain = || phrase.as_ref().map(|p| capital(&p.counted(1)));
        told.or_else(|| self.description()).or_else(plain)
    }

    /// What the part is, to be counted with the same parts of a sheet; `None` for a passive and for a part of which
    /// nothing is known
    pub fn phrase(&self) -> Option<Phrase> {
        if let Some(converter) = self.converter() {
            return Some(converter);
        }
        match self.class {
            class if class.is_programmable() => Some(self.controller()),
            PartClass::Connector { .. } | PartClass::Mated => {
                Some(connector::Plug::of(self).phrase())
            }
            PartClass::Memory { kind } => Some(self.memory(kind)),
            PartClass::Transceiver { kind } => Some(transceiver(kind)),
            PartClass::Translator { class } => Some(self.translator(class)),
            PartClass::Isolator => Some(self.isolator()),
            PartClass::Battery => Some(self.battery()),
            PartClass::Switch { .. } => Some(self.switch()),
            PartClass::Ic
            | PartClass::AnalogSwitch
            | PartClass::Logic { .. }
            | PartClass::Unknown => self.other(),
            class => named_by_class(class),
        }
    }

    /// A sensor, else what the description calls the part
    fn other(&self) -> Option<Phrase> {
        if self.class.is_ic()
            && let Some(sensor) = self.sensor()
        {
            return Some(sensor);
        }
        let clause = self.clause();
        let clause = clause.map(|c| Phrase::new(c.clone(), format!("x {c}")));
        clause.or_else(|| {
            let is_switch = self.class == PartClass::AnalogSwitch;
            is_switch.then(|| Phrase::new("analog switch", "analog switches"))
        })
    }

    /// The interfaces the part is on by their place in [`PORTS`], each with how many there are
    pub fn ports(&self) -> BTreeMap<usize, usize> {
        let analyses = &self.circuit.analyses;
        let is_here = |node: &Node| match node {
            Node::Device(part)
            | Node::Connector(part)
            | Node::TestPoint(part)
            | Node::Unknown(part)
            | Node::Translator { part, .. } => *part == self.id,
            Node::DiscreteTranslator { .. } | Node::Tie { .. } => false,
        };
        // The analyses see through a connector pair, so neither connector is on the bus there
        let nets = match self.class {
            PartClass::Mated => self.nets(),
            _ => BTreeSet::new(),
        };
        let buses = analyses.i2c.buses.iter().filter(|b| {
            b.nodes.iter().any(is_here) || nets.contains(&b.scl) || nets.contains(&b.sda)
        });
        let interfaces = analyses.interfaces.interfaces.iter().filter(|i| {
            i.members.iter().any(|m| m.part == self.id)
                || i.lines.iter().any(|l| nets.contains(&l.net))
        });
        let kinds = buses.map(|_| HarnessKind::I2c);
        let kinds = kinds.chain(interfaces.map(|i| HarnessKind::Interface(i.kind)));
        let mut out = BTreeMap::new();
        for place in kinds.filter_map(place) {
            *out.entry(place).or_default() += 1;
        }
        out
    }

    /// ` on SPI and I2C`, or nothing
    fn on_buses(&self) -> String {
        let mut ports = self.ports();
        ports.retain(|at, _| PORTS[*at] != DEBUG);
        let names: Vec<String> = ports.keys().map(|at| port_name(*at)).collect();
        if names.is_empty() {
            return String::new();
        }
        format!(" on {}", and_list(&names))
    }

    /// `STM32 controller with 2 CAN and USB`
    fn controller(&self) -> Phrase {
        let mut ports = self.ports();
        let has = |ports: &BTreeMap<usize, usize>, kind| {
            place(HarnessKind::Interface(kind)).is_some_and(|at| ports.contains_key(&at))
        };
        // Every controller has a debug port, and a MAC manages its PHY
        if ports.len() > 1 {
            ports.retain(|at, _| PORTS[*at] != DEBUG);
        }
        if has(&ports, InterfaceKind::Rmii) {
            ports.retain(|at, _| PORTS[*at] != HarnessKind::Interface(InterfaceKind::Mdio));
        }
        let names = ports.iter().map(|(at, count)| match count {
            1 => port_name(*at),
            _ => format!("{count} {}", port_name(*at)),
        });
        let names: Vec<String> = names.collect();
        let word = match self.class {
            PartClass::Soc => "SoC",
            PartClass::Fpga => "FPGA",
            _ => "controller",
        };
        let name = match self.family() {
            Some(family) => format!("{family} {word}"),
            None => word.to_owned(),
        };
        let phrase = Phrase::new(name.clone(), format!("{name}s"));
        if names.is_empty() {
            return phrase;
        }
        phrase.with(&format!(" with {}", and_list(&names)))
    }

    /// The family a controller's value or symbol names
    fn family(&self) -> Option<&'static str> {
        let part = self.part();
        let symbol = part.lib_id.rsplit(':').next();
        let names = [part.field("Value"), symbol];
        names.into_iter().flatten().find_map(|name| {
            let name = name.to_uppercase();
            let mut families = FAMILIES.iter();
            let found = families.find(|(start, _)| name.starts_with(start));
            found.map(|(_, family)| *family)
        })
    }

    /// `128 Mbit flash on QSPI`
    fn memory(&self, kind: Option<MemoryKind>) -> Phrase {
        let (one, many) = match kind {
            Some(MemoryKind::Flash) => ("flash", "flash memories"),
            Some(MemoryKind::Eeprom) => ("EEPROM", "EEPROMs"),
            Some(MemoryKind::Sram) => ("SRAM", "SRAMs"),
            Some(MemoryKind::Dram) => ("DRAM", "DRAMs"),
            Some(MemoryKind::Fram) => ("FRAM", "FRAMs"),
            None => ("memory", "memories"),
        };
        let size = self.description().as_deref().and_then(memory_size);
        let mut phrase = match &size {
            Some(size) => Phrase::new(format!("{size} {one}"), format!("x {size} {one}")),
            None => Phrase::new(one, many),
        };
        phrase.is_told = size.is_some();
        phrase.with(&self.on_buses())
    }

    /// `temperature and humidity sensor on I2C`, by what the description says it measures
    fn sensor(&self) -> Option<Phrase> {
        if let Some(monitor) = monitor(&self.description()?) {
            return Some(Phrase::new(monitor, format!("{monitor}s")).with(&self.on_buses()));
        }
        let measured = measured(&self.description()?)?;
        let name = match &measured[..] {
            [] => "sensor".to_owned(),
            _ => format!("{} sensor", and_list(&measured)),
        };
        let mut phrase = Phrase::new(name.clone(), format!("{name}s"));
        phrase.is_told = !measured.is_empty();
        Some(phrase.with(&self.on_buses()))
    }

    /// `I2C level translator between 1.8 V and 3.3 V`
    fn translator(&self, class: Option<TranslatorClass>) -> Phrase {
        let (one, many) = match class {
            Some(TranslatorClass::Buffer) => ("bus buffer", "bus buffers"),
            _ => ("level translator", "level translators"),
        };
        self.on_i2c(one, many).with(&self.between())
    }

    /// `I2C isolator between +3V3 and +5V_ISO`
    fn isolator(&self) -> Phrase {
        self.on_i2c("isolator", "isolators").with(&self.between())
    }

    fn on_i2c(&self, one: &str, many: &str) -> Phrase {
        let i2c = place(HarnessKind::I2c);
        if !i2c.is_some_and(|at| self.ports().contains_key(&at)) {
            return Phrase::new(one, many);
        }
        let mut phrase = Phrase::new(format!("I2C {one}"), format!("I2C {many}"));
        phrase.is_told = true;
        phrase
    }

    /// The supplies of the two sides: their voltages where they differ, else their names
    fn between(&self) -> String {
        let analyses = &self.circuit.analyses;
        let board = self.circuit.on();
        let view = self.circuit.view();
        // A pass-FET translator takes its two sides as references (`VREF1`, `VREF2`)
        let is_side = |u: PinUse| {
            let is_reference = u == PinUse::Reference;
            u == PinUse::Supply || (is_reference && self.class.is_translator())
        };
        let supplies = analyses.pins.of_part(view, self.id, is_side);
        let nets: BTreeSet<NetId> = supplies
            .filter_map(|p| board.pin(p).net)
            .filter(|n| !analyses.power.is_ground(*n))
            .map(|n| self.behind_resistor(n).unwrap_or(n))
            .collect();
        let [one, other] = nets.into_iter().collect::<Vec<_>>()[..] else {
            return String::new();
        };
        let mut sides = [one, other].map(|n| analyses.power_tree.volts(n));
        sides.sort_by(|x, y| x.unwrap_or_default().total_cmp(&y.unwrap_or_default()));
        if let [Some(low), Some(high)] = sides
            && low < high
        {
            return format!(" between {} and {}", volts(low), volts(high));
        }
        let (Some(one), Some(other)) = (self.name(one), self.name(other)) else {
            return String::new();
        };
        let mut names = [one, other];
        names.sort_by(|x, y| natural_cmp(x, y));
        format!(" between {} and {}", names[0], names[1])
    }

    /// The rail that a net which is none gets its level from through one resistor
    fn behind_resistor(&self, net: NetId) -> Option<NetId> {
        let analyses = &self.circuit.analyses;
        if analyses.power.is_power_net(net) {
            return None;
        }
        let board = self.circuit.on();
        let parts = board.net(net).pins.iter().map(|p| board.pin(*p).part);
        let resistors = parts.filter(|p| analyses.classes.get(*p) == PartClass::Resistor);
        let ends = resistors.flat_map(|r| &board.part(r).pins);
        let mut nets = ends.filter_map(|p| board.pin(*p).net);
        nets.find(|n| analyses.power.is_power_net(*n) && !analyses.power.is_ground(*n))
    }

    /// `battery, 3.7 V`
    fn battery(&self) -> Phrase {
        let analyses = &self.circuit.analyses;
        let sources = analyses.power_states.sources.iter();
        let sources = sources.filter(|s| s.part == self.id);
        let mut nets = sources.flat_map(|s| &s.nets);
        let found = nets.find_map(|n| analyses.power_tree.volts(*n));
        let tail = found.map(|v| format!(", {}", volts(v)));
        Phrase::new("battery", "batteries").with(&tail.unwrap_or_default())
    }

    /// `momentary switch on RESET`, where it is on one signal with a name
    fn switch(&self) -> Phrase {
        let name = self.class.describe();
        let power = &self.circuit.analyses.power;
        let signals = self.nets().into_iter();
        let signals = signals.filter(|n| !power.is_power_net(*n) && !power.is_ground(*n));
        let mut names = signals.filter_map(|n| self.name(n));
        let tail = match (names.next(), names.next()) {
            (Some(signal), None) => format!(" on {signal}"),
            _ => String::new(),
        };
        Phrase::new(name.clone(), format!("{name}es")).with(&tail)
    }

    /// The nets of its pins in the circuit
    pub fn nets(&self) -> BTreeSet<NetId> {
        let board = self.circuit.on();
        let pins = board.part(self.id).pins.iter();
        pins.filter_map(|p| board.pin(*p).net).collect()
    }

    /// The name a person gave a net, without its sheet
    fn name(&self, net: NetId) -> Option<String> {
        let name = &self.circuit.on().net(net).name;
        (!is_auto_name(name)).then(|| base(name).to_owned())
    }

    /// The voltage of a rail, else its name
    pub fn rail(&self, net: NetId) -> Option<String> {
        let known = self.circuit.analyses.power_tree.volts(net);
        known.map(volts).or_else(|| self.name(net))
    }

    pub fn converters(&self) -> impl Iterator<Item = &'s Converter> {
        self.circuit.analyses.power_tree.of_part(self.id)
    }

    /// `buck 12 V to 5 V`, `load switch 5 V to +5V_USB`, `buck 12 V to 5 V and 3.3 V`
    fn converter(&self) -> Option<Phrase> {
        let ways = self.ways();
        let (one, many) = self.converter_name(ways.first()?.kind);
        let named: Vec<(&str, &Way)> = { ways.iter() }
            .map(|way| (self.converter_name(way.kind).0, way))
            .collect();
        Some(Phrase::new(one, many).with(&after_first(&named)))
    }

    /// The converters of the part, those of one kind and input together
    fn ways(&self) -> Vec<Way> {
        let mut ways: Vec<Way> = Vec::new();
        for converter in self.converters() {
            let kind = converter.kind;
            let from = self.input(converter);
            let to = converter.output.and_then(|net| match kind {
                // The voltage of a charger's output is that of the battery
                ConverterKind::LoadSwitch | ConverterKind::Charger => self.output(net),
                _ => self.rail(net),
            });
            let same = ways.iter().position(|w| w.kind == kind && w.from == from);
            let at = same.unwrap_or_else(|| {
                let to = Vec::new();
                ways.push(Way { kind, from, to });
                ways.len() - 1
            });
            let outputs = &mut ways[at].to;
            outputs.extend(to.filter(|t| !outputs.contains(t)));
        }
        ways
    }

    fn converter_name(&self, kind: ConverterKind) -> (&'static str, &'static str) {
        let is_ldo = matches!(
            self.class,
            PartClass::Regulator {
                kind: Some(RegulatorKind::Ldo)
            }
        );
        match kind {
            ConverterKind::Linear if is_ldo => ("LDO", "LDOs"),
            ConverterKind::Linear => ("linear regulator", "linear regulators"),
            ConverterKind::Buck => ("buck", "buck converters"),
            ConverterKind::Boost => ("boost", "boost converters"),
            ConverterKind::BuckBoost => ("buck-boost", "buck-boost converters"),
            ConverterKind::Switching => ("converter", "converters"),
            ConverterKind::Charger => ("charger", "chargers"),
            ConverterKind::LoadSwitch => ("load switch", "load switches"),
        }
    }

    /// The input the output current comes from; all of them for a part that takes one of several
    fn input(&self, converter: &Converter) -> Option<String> {
        if let Some(net) = converter.power_input {
            return self.rail(net);
        }
        let mut inputs: Vec<String> = Vec::new();
        for rail in converter.inputs.iter().filter_map(|n| self.rail(*n)) {
            if !inputs.contains(&rail) {
                inputs.push(rail);
            }
        }
        (!inputs.is_empty()).then(|| and_list(&inputs))
    }

    /// The output current the part data rates a converter for. A part with several outputs has one for each, and the
    /// figure does not say whose it is.
    fn current(&self) -> Option<String> {
        let mut converters = self.converters();
        converters.next()?;
        if converters.next().is_some() {
            return None;
        }
        let entry = self.circuit.analyses.part_data.entries.get(&self.id)?;
        let amps = entry.data.figures.get("iout_max")?.max?;
        Some(format_si(amps, Unit::Ampere))
    }
}

/// What follows the name of the first of these ways: ` 12 V to 5 V, LDO 5 V to 3.3 V`
fn after_first(ways: &[(&str, &Way)]) -> String {
    let mut tail = String::new();
    for (at, (name, way)) in ways.iter().enumerate() {
        if at > 0 {
            tail.push_str(", ");
            tail.push_str(name);
        }
        if let Some(from) = &way.from {
            tail.push_str(if way.to.is_empty() { " from " } else { " " });
            tail.push_str(from);
        }
        if !way.to.is_empty() {
            tail.push_str(" to ");
            tail.push_str(&and_list(&way.to));
        }
    }
    tail
}

/// A description up to what it adds to the name of the part
fn first_clause(text: &str) -> &str {
    let ends = [",", ";", " with "].iter().filter_map(|end| text.find(end));
    text[..ends.min().unwrap_or(text.len())].trim()
}

/// The words of a text, in lower case
fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    words.filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// What of [`MONITORS`] a description calls the part, up to what the part has besides
fn monitor(description: &str) -> Option<&'static str> {
    let text = description.to_lowercase();
    let head = text.split(" with ").next().unwrap_or_default();
    let found = MONITORS.iter().filter_map(|m| Some((head.find(m)?, *m)));
    let (at, monitor) = found.min_by_key(|(at, _)| *at)?;
    let is_besides = words(&head[..at])
        .iter()
        .any(|w| HAS_MONITOR.contains(&w.as_str()));
    (!is_besides).then_some(monitor)
}

/// The quantities a sensor measures as its description says it, `None` for a part that is no sensor. They stand up to
/// the word for the sensor, or behind it in the same clause: what follows is about how well it does it.
fn measured(description: &str) -> Option<Vec<String>> {
    let text = description.split(" with ").next().unwrap_or_default();
    let all = words(text);
    let is_one = |at: &usize| {
        let next = all.get(at + 1).map(String::as_str);
        SENSORS.contains(&all[*at].as_str()) && !next.is_some_and(|n| NO_SENSORS.contains(&n))
    };
    let last = (0..all.len()).rev().find(is_one)?;
    let of = |words: &[String]| {
        let mut measured: Vec<String> = Vec::new();
        for (word, quantity) in MEASURED {
            let is_new = !measured.iter().any(|m| m == quantity);
            if is_new && words.iter().any(|w| w == word) {
                measured.push((*quantity).to_owned());
            }
        }
        // By its field is how a sensor measures a current
        if measured.iter().any(|m| m == "current") {
            measured.retain(|m| m != "magnetic field");
        }
        measured
    };
    let before = of(&all[..=last]);
    Some(match before.is_empty() {
        true => of(&words(first_clause(description))),
        false => before,
    })
}

/// The kind of block the class of a part decides alone
fn kind_of_class(class: PartClass) -> Option<BlockKind> {
    Some(match class {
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
        _ => return None,
    })
}

/// What a part of which only the class is known is called; `None` for a passive
fn named_by_class(class: PartClass) -> Option<Phrase> {
    let (one, many) = match class {
        PartClass::Regulator { .. } => ("regulator", "regulators"),
        PartClass::LoadSwitch => ("load switch", "load switches"),
        PartClass::Opamp => ("op-amp", "op-amps"),
        PartClass::Comparator => ("comparator", "comparators"),
        PartClass::Oscillator => ("oscillator", "oscillators"),
        PartClass::Fuse { .. } => ("fuse", "fuses"),
        PartClass::Relay => ("relay", "relays"),
        PartClass::SolidStateRelay => ("solid-state relay", "solid-state relays"),
        PartClass::Motor => ("motor", "motors"),
        PartClass::Solenoid => ("solenoid", "solenoids"),
        PartClass::Transformer => ("transformer", "transformers"),
        PartClass::Thermistor { .. } => {
            let name = class.describe();
            return Some(Phrase::new(name.clone(), format!("{name}s")));
        }
        PartClass::Diode { kind: Some(kind) } => match kind {
            DiodeKind::Tvs { .. } => ("TVS diode", "TVS diodes"),
            DiodeKind::Led => ("LED", "LEDs"),
            _ => return None,
        },
        _ => return None,
    };
    Some(Phrase::new(one, many))
}

fn volts(value: f64) -> String {
    format_si(value, Unit::Volt)
}

fn place(kind: HarnessKind) -> Option<usize> {
    PORTS.iter().position(|p| *p == kind)
}

/// The name of an interface by its place in [`PORTS`], as it stands in a sentence
pub(super) fn port_name(place: usize) -> String {
    match PORTS[place] {
        HarnessKind::Interface(InterfaceKind::HighSpeed) => "high-speed pairs".to_owned(),
        kind => kind.name().to_owned(),
    }
}

/// Whether the interface at a place of [`PORTS`] is of this kind
pub(super) fn is_port(place: usize, kind: InterfaceKind) -> bool {
    PORTS[place] == HarnessKind::Interface(kind)
}

fn transceiver(kind: Option<TransceiverKind>) -> Phrase {
    let mut phrase = match kind {
        Some(TransceiverKind::EthPhy) => Phrase::new("Ethernet PHY", "Ethernet PHYs"),
        _ => {
            let name = PartClass::Transceiver { kind }.describe();
            Phrase::new(name.clone(), format!("{name}s"))
        }
    };
    phrase.is_told = kind.is_some();
    phrase
}

/// The first size a text states: `128 Mbit` of `128Mb serial flash` and of `128M-bit`, `16 KB` of `16KB FRAM`. A rate
/// (`50 Mbit/s`) is none.
fn memory_size(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let is_start = chars[at].is_ascii_digit() && (at == 0 || !chars[at - 1].is_alphanumeric());
        if !is_start {
            at += 1;
            continue;
        }
        let digits = |c: &&char| c.is_ascii_digit() || **c == '.';
        let end = at + chars[at..].iter().take_while(digits).count();
        if let Some(unit) = size_unit(&chars[end..]) {
            let number: String = chars[at..end].iter().collect();
            return Some(format!("{number} {unit}"));
        }
        at = end;
    }
    None
}

/// `Mbit` or `KB` at the start of what follows a number
fn size_unit(rest: &[char]) -> Option<String> {
    let skip = |rest: &[char]| usize::from(rest.first().is_some_and(|c| matches!(c, ' ' | '-')));
    let rest = &rest[skip(rest)..];
    let (prefix, rest) = rest.split_first()?;
    if !matches!(prefix, 'k' | 'K' | 'M' | 'G') {
        return None;
    }
    let rest = &rest[skip(rest)..];
    let word: String = rest.iter().take_while(|c| c.is_alphanumeric()).collect();
    let is_rate = rest.get(word.chars().count()) == Some(&'/');
    let is_bits = match word.as_str() {
        "b" | "bit" | "bits" | "Bit" | "Bits" => true,
        "B" | "byte" | "bytes" | "Byte" | "Bytes" => false,
        _ => return None,
    };
    if is_rate {
        return None;
    }
    let prefix = prefix.to_ascii_uppercase();
    Some(match (is_bits, prefix) {
        (true, 'K') => "kbit".to_owned(),
        (true, prefix) => format!("{prefix}bit"),
        (false, prefix) => format!("{prefix}B"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_read_as_it_is_stated() {
        for (text, size) in [
            ("128Mb serial flash memory, SPI", Some("128 Mbit")),
            ("Serial NOR flash, 128M-bit, SOIC-8", Some("128 Mbit")),
            ("2-Mbit EEPROM", Some("2 Mbit")),
            ("I2C EEPROM, 256 Kbit", Some("256 kbit")),
            ("FRAM, 16KB", Some("16 KB")),
            ("SPI flash, 104 MHz, 8 MB", Some("8 MB")),
            ("SRAM at 50 Mbit/s", None),
            ("I2C serial EEPROM 24LC256", None),
            ("Flash, 3.3 V", None),
        ] {
            assert_eq!(memory_size(text).as_deref(), size, "{text}");
        }
    }

    #[test]
    fn a_sensor_says_what_it_measures_and_not_how() {
        for (text, quantities) in [
            ("Hall-effect current sensor", Some("current")),
            ("Hall effect sensor", Some("magnetic field")),
            ("Pressure sensor, low temperature drift", Some("pressure")),
            (
                "Temperature, humidity and pressure sensor, I2C",
                Some("temperature, humidity and pressure"),
            ),
            ("Sensor temperature, low current", Some("temperature")),
            ("Digital sensor, low current", Some("")),
            ("Sensor signal conditioner", None),
            ("Three-phase gate driver", None),
        ] {
            let found = measured(text).map(|m| and_list(&m));
            assert_eq!(found.as_deref(), quantities, "{text}");
        }
    }

    #[test]
    fn a_driver_with_a_current_sense_amplifier_is_no_monitor() {
        let driver = "Three-phase gate driver, current sense amplifier, SPI";
        assert_eq!(monitor(driver), None);
        let monitors = "High-side measurement, bidirectional current and power monitor with I2C";
        assert_eq!(monitor(monitors), Some("power monitor"));
    }

    #[test]
    fn every_way_of_a_converter_has_its_name() {
        let buck = Way {
            kind: ConverterKind::Buck,
            from: None,
            to: Vec::new(),
        };
        let ldo = Way {
            kind: ConverterKind::Linear,
            from: Some("5 V".to_owned()),
            to: vec!["3.3 V".to_owned()],
        };
        let ways = [("buck", &buck), ("LDO", &ldo)];
        assert_eq!(after_first(&ways), ", LDO 5 V to 3.3 V");
    }

    #[test]
    fn a_line_starts_with_a_capital() {
        assert_eq!(capital("buck 12 V to 5 V"), "Buck 12 V to 5 V");
        assert_eq!(capital("nRF52 controller"), "nRF52 controller");
        assert_eq!(capital("2 LDOs"), "2 LDOs");
        assert_eq!(capital(""), "");
    }

    #[test]
    fn parts_are_counted_with_what_is_known_of_them() {
        let buck = Phrase::new("buck", "buck converters").with(" 12 V to 5 V");
        assert_eq!(buck.counted(1), "buck 12 V to 5 V");
        assert_eq!(buck.counted(2), "2 buck converters 12 V to 5 V");
        assert!(buck.is_told && !Phrase::new("LED", "LEDs").with("").is_told);
    }
}
