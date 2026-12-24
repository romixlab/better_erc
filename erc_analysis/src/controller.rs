//! What the circuit makes of a controller's pins: which of them its ROM bootloader uses, and what their signals end
//! at. The checks of boot pins and the view of a controller's pins ask the same questions; the pulls on a pin's net
//! are in [`crate::pull`].

use crate::class::PartClasses;
use crate::conduction::{Conduction, Limits, Mode};
use crate::graph::net_pins;
use crate::power::Power;
use erc_model::part_data::RomInterface;
use erc_model::{Board, NetId, PartClass, PartId, PinId, View};
use std::collections::{BTreeMap, BTreeSet};

/// One interface of a controller's ROM bootloader on the board
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RomPort<'d> {
    pub mcu: PartId,
    pub data: &'d RomInterface,
    /// The pins of `data.pins`, in that order
    pub pins: Vec<PinId>,
}

/// The interfaces of a controller's ROM bootloader, matched to the pins of its symbol
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RomPorts<'d> {
    /// Those whose every name is a pin of its own
    pub matched: Vec<RomPort<'d>>,
    /// Those with a name that is no pin of the symbol, or that the package joins with another pin of the bootloader
    /// (PA9 and PA11 on one pad); their `pins` are the ones found
    pub unmatched: Vec<RomPort<'d>>,
}

impl<'d> RomPorts<'d> {
    /// Matches the names of `interfaces`, the part data of `mcu`, to its pins
    pub fn of(board: &Board, mcu: PartId, interfaces: &'d [RomInterface]) -> Self {
        let named: BTreeMap<&str, Vec<PinId>> = interfaces
            .iter()
            .flat_map(|i| &i.pins)
            .map(|name| (name.as_str(), pins_named(board, mcu, name)))
            .collect();
        let found: BTreeMap<&str, PinId> = named
            .keys()
            .filter_map(|name| Some((*name, only_pin(&named, name)?)))
            .collect();
        let is_shared = |name: &str, pin: PinId| found.iter().any(|(n, p)| *n != name && *p == pin);
        let mut out = Self::default();
        for data in interfaces {
            let there: Vec<(&str, PinId)> = data
                .pins
                .iter()
                .filter_map(|name| Some((name.as_str(), *found.get(name.as_str())?)))
                .collect();
            let is_matched = there.len() == data.pins.len()
                && !there.iter().any(|(name, pin)| is_shared(name, *pin));
            let port = RomPort {
                mcu,
                data,
                pins: there.into_iter().map(|(_, pin)| pin).collect(),
            };
            if is_matched {
                out.matched.push(port);
            } else {
                out.unmatched.push(port);
            }
        }
        out
    }
}

/// The pins with `name` among the words of theirs: `PA9/UCPD1_DBCC1` and `PA11 [PA9]` for `PA9`
fn pins_named(board: &Board, part: PartId, name: &str) -> Vec<PinId> {
    let has_name = |pin: &PinId| {
        board
            .pin(*pin)
            .name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| word.eq_ignore_ascii_case(name))
    };
    let pins = board.part(part).pins.iter().copied();
    pins.filter(has_name).collect()
}

/// The one pin of a name. Where a pin that can be remapped names two GPIOs, it is that of the name with no other pin.
fn only_pin(named: &BTreeMap<&str, Vec<PinId>>, name: &str) -> Option<PinId> {
    let pins = named.get(name)?;
    if let [pin] = pins[..] {
        return Some(pin);
    }
    let taken: BTreeSet<PinId> = named
        .iter()
        .filter(|(other, _)| **other != name)
        .filter_map(|(_, pins)| match pins[..] {
            [pin] => Some(pin),
            _ => None,
        })
        .collect();
    let mut left = pins.iter().copied().filter(|p| !taken.contains(p));
    let pin = left.next()?;
    left.next().is_none().then_some(pin)
}

/// A pin that a signal ends at
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarEnd {
    pub pin: PinId,
    /// The parts the signal passes on its way, from the start
    pub over: Vec<PartId>,
}

/// What the signal of `pin` on `net` ends at: ICs, connectors, LEDs, transistors, switches, over the parts that pass
/// a logic signal; the ends on `net` itself first. A buffer on the way is what the signal goes through, not an end.
pub fn far_ends(
    view: View,
    classes: &PartClasses,
    power: &Power,
    conduction: &Conduction,
    (pin, net): (PinId, NetId),
) -> Vec<FarEnd> {
    let board = view.board;
    let paths = conduction.reach(power, net, Mode::Logic, Limits::default());
    let ways = paths
        .iter()
        .filter(|path| !power.is_power_net(path.end))
        .map(|path| (path.end, conduction.parts(path).collect()));
    let mut found: Vec<FarEnd> = Vec::new();
    for (net, over) in std::iter::once((net, Vec::new())).chain(ways) {
        for far in net_pins(board, net) {
            let part = board.pin(far).part;
            let is_end = far != pin
                && view.fitted(part)
                && ends_a_signal(classes.get(part))
                && !over.contains(&part);
            if is_end && !found.iter().any(|f| f.pin == far) {
                found.push(FarEnd {
                    pin: far,
                    over: over.clone(),
                });
            }
        }
    }
    let passed: BTreeSet<PartId> = found.iter().flat_map(|f| f.over.iter().copied()).collect();
    found.retain(|f| !passed.contains(&board.pin(f.pin).part));
    found
}

/// Parts a signal ends at. Resistors, capacitors and what else only shapes it are on its way.
fn ends_a_signal(class: PartClass) -> bool {
    class.is_ic()
        || class.is_connector()
        || class.is_led()
        || class.is_switch()
        || class.is_transistor()
        || matches!(
            class,
            PartClass::Crystal
                | PartClass::Relay
                | PartClass::SolidStateRelay
                | PartClass::Motor
                | PartClass::Solenoid
                | PartClass::TestPoint
                | PartClass::Unknown
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pins::Pins;
    use crate::value::Values;
    use erc_model::{
        EcadPinType, Fact, Facts, Field, Net, NetKind, Part, PartFlags, PinInst, Provenance,
        SheetId, Value,
    };

    /// A board drawn part by part, with the class of each
    #[derive(Default)]
    struct Sketch {
        board: Board,
        classes: PartClasses,
    }

    impl Sketch {
        fn net(&mut self, name: &str) -> NetId {
            self.board.net_by_name(name).unwrap_or_else(|| {
                self.board.nets.push(Net {
                    name: name.to_owned(),
                    kind: NetKind::Named,
                    class: Facts::default(),
                    pins: Vec::new(),
                    labels: Vec::new(),
                });
                NetId::from_index(self.board.nets.len() - 1)
            })
        }

        /// A part with pins of these names and nets, numbered from 1
        fn part(&mut self, class: PartClass, value: &str, pins: &[(&str, &str)]) -> PartId {
            let source = Provenance::Schematic {
                file: "a.kicad_sch".into(),
            };
            let part = PartId::from_index(self.board.parts.len());
            let mut ids = Vec::new();
            for (i, (name, net)) in pins.iter().enumerate() {
                let id = PinId::from_index(self.board.pins.len());
                let net = self.net(net);
                self.board.nets[net.index()].pins.push(id);
                self.board.pins.push(PinInst {
                    part,
                    number: (i + 1).to_string(),
                    name: (*name).to_owned(),
                    unit: 1,
                    etype: Facts::one(Fact::new(EcadPinType::Passive, source.clone())),
                    hidden: false,
                    net: Some(net),
                    no_connect: false,
                    alt: None,
                    function: None,
                });
                ids.push(id);
            }
            self.board.parts.push(Part {
                designator: format!("P{}", part.index() + 1),
                blank_fields: Vec::new(),
                symbol: None,
                lib_id: String::new(),
                sheet: SheetId(0),
                units: Vec::new(),
                fields: vec![Field::new("Value", Fact::new(value.into(), source.clone()))],
                value: Facts::one(Fact::new(Value::parse(value).0, source.clone())),
                flags: PartFlags::default(),
                variants: Vec::new(),
                pins: ids,
                ties: Vec::new(),
            });
            self.classes.0.push(Fact::new(class, source));
            part
        }
    }

    fn interface(name: &str, pins: &[&str]) -> RomInterface {
        RomInterface {
            name: name.to_owned(),
            pins: pins.iter().map(|p| (*p).to_owned()).collect(),
            drives_high: Vec::new(),
            doc: String::new(),
        }
    }

    #[test]
    fn a_remapped_pin_belongs_to_the_name_without_another() {
        let (a, b) = (PinId(1), PinId(2));
        let named = BTreeMap::from([("PA9", vec![a, b]), ("PA11", vec![b]), ("PC4", vec![])]);
        assert_eq!(only_pin(&named, "PA9"), Some(a));
        assert_eq!(only_pin(&named, "PA11"), Some(b));
        assert_eq!(only_pin(&named, "PC4"), None);
        let open = BTreeMap::from([("PA9", vec![a, b])]);
        assert_eq!(only_pin(&open, "PA9"), None);
    }

    #[test]
    fn an_interface_matches_with_each_name_on_a_pin_of_its_own() {
        let mut s = Sketch::default();
        let pins = [("PA2/ADC2", "TX"), ("PA3", "RX"), ("PA11 [PA9]", "DM")];
        let mcu = s.part(PartClass::Unknown, "MCU", &pins);
        let id = |i: usize| s.board.part(mcu).pins[i];
        let interfaces = [
            interface("USART2", &["PA2", "PA3"]),
            interface("USART1", &["PA9", "PA10"]),
            interface("USB", &["PA11", "PA12"]),
        ];
        let ports = RomPorts::of(&s.board, mcu, &interfaces);
        let of = |ports: &[RomPort]| -> Vec<(String, Vec<PinId>)> {
            let one = |p: &RomPort| (p.data.name.clone(), p.pins.clone());
            ports.iter().map(one).collect()
        };
        let usart2 = ("USART2".to_owned(), vec![id(0), id(1)]);
        assert_eq!(of(&ports.matched), [usart2]);
        // PA10 and PA12 are not in the symbol
        let usart1 = ("USART1".to_owned(), vec![id(2)]);
        let usb = ("USB".to_owned(), vec![id(2)]);
        assert_eq!(of(&ports.unmatched), [usart1, usb]);
        // Each name has a pin, and it is the same one
        let interfaces = [interface("I2C1", &["PA9", "PA11"])];
        let ports = RomPorts::of(&s.board, mcu, &interfaces);
        assert!(ports.matched.is_empty());
        assert_eq!(ports.unmatched[0].pins, [id(2), id(2)]);
    }

    #[test]
    fn a_signal_ends_behind_its_series_resistor() {
        let mut s = Sketch::default();
        let mcu = s.part(PartClass::Unknown, "MCU", &[("PA2", "A")]);
        let r = s.part(PartClass::Resistor, "100", &[("1", "A"), ("2", "B")]);
        let far = s.part(PartClass::Unknown, "X", &[("IN", "B")]);
        let near = s.part(PartClass::TestPoint, "TP", &[("1", "A")]);
        let view = s.board.view(None);
        let values = Values::of(view, &s.classes);
        let power = Power::of(view, &s.classes, &values);
        let conduction = Conduction::of(view, &s.classes, &values, &power, &Pins::default());
        let id = |part: PartId| s.board.part(part).pins[0];
        let start = (id(mcu), s.board.net_by_name("A").unwrap());
        let ends = far_ends(view, &s.classes, &power, &conduction, start);
        let want = [(id(near), vec![]), (id(far), vec![r])];
        let got: Vec<_> = ends.into_iter().map(|e| (e.pin, e.over)).collect();
        assert_eq!(got, want);
    }
}
