//! The facts of an entry that follow from its circuit, in the keys that the checks read: a fact is written once, in the
//! circuit, and a key that states it beside the circuit is refused. What was only read from a block diagram is no
//! certain fact, so it fills in nothing and refuses nothing.

use circuit_model::circuit::Object;
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::{Body, Resistor};
use circuit_model::value::{Condition, Off};
use erc_model::part_circuit::PartCircuit;
use erc_model::part_data::{Behaviour, InnerPull, PartData, PinData, PullSide};
use std::collections::{BTreeMap, BTreeSet};

const DISCHARGE: &str = "output_discharge";

/// Whether a pin or node is a ground by its name
fn is_ground(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    name.contains("GND") || name.starts_with("VSS")
}

/// Fills in what follows from `circuit`. Gives the key and the message of each fact that `data` states as well.
pub fn fill(circuit: &PartCircuit, data: &mut PartData) -> Vec<(String, String)> {
    let mut found = Facts::new(circuit, data);
    for object in &circuit.flat().objects {
        found.element(object);
    }
    let mut refused = Vec::new();
    let mut twice = |key: String, by: &str| {
        refused.push((key, format!("{by} says it already: a fact is written once")));
    };
    for pin in &data.pins {
        let name = pin.names.first().map_or("", String::as_str);
        let has = |pins: &BTreeSet<&str>| pin.names.iter().any(|n| pins.contains(n.as_str()));
        if pin.pull.is_some() {
            twice(
                format!("pin.{name}.pull"),
                "a pull of a part with a circuit is a resistor in it, which",
            );
        }
        if pin.dead_battery_rd.is_some() && has(&found.rd_seen) {
            twice(
                format!("pin.{name}.dead_battery_rd"),
                "a resistor of the circuit",
            );
        }
        if pin.fail_safe.is_some() && has(&found.to_supply) {
            twice(format!("pin.{name}.fail_safe"), "a diode of the circuit");
        }
    }
    let stated = [
        ("reverse_blocked", data.reverse_blocked.is_some()),
        ("load_disconnect", data.load_disconnect.is_some()),
    ];
    for (key, is_stated) in stated {
        if is_stated && found.has_switch {
            twice(key.to_owned(), "the switch of the circuit");
        }
    }
    let discharge = found.discharge;
    if data.figures.contains_key(DISCHARGE) && !discharge.is_empty() {
        twice(
            format!("figures.{DISCHARGE}"),
            "the discharge resistor of the circuit",
        );
    }
    if !refused.is_empty() {
        return refused;
    }
    if let ([figure], false) = (&discharge[..], data.figures.contains_key(DISCHARGE)) {
        data.figures.insert(DISCHARGE.to_owned(), figure.clone());
    }
    if data.reverse_blocked.is_none() && !found.has_diode {
        data.reverse_blocked = found.blocks.map(|doc| Behaviour { is: true, doc });
    }
    let (pulls, rd, to_supply) = (found.pulls, found.rd, found.to_supply);
    for (pin, pull) in pulls {
        let doc = pull.doc.clone();
        with_pin(data, pin, &doc, |p| p.pull = Some(pull.clone()));
    }
    for (pin, doc) in rd {
        with_pin(data, pin, doc, |p| p.dead_battery_rd = Some(true));
    }
    for pin in to_supply {
        with_pin(data, pin, "", |p| p.fail_safe = Some(false));
    }
    data.pins.retain(|p| !p.names.is_empty());
    refused
}

/// Changes what the entry says of one pin, which then has a table of its own
fn with_pin(data: &mut PartData, name: &str, doc: &str, change: impl FnOnce(&mut PinData)) {
    let shared = data.pins.iter_mut();
    let shared = shared
        .filter(|p| p.names.iter().any(|n| n == name))
        .find(|p| !p.names.is_empty());
    let mut own = match shared {
        Some(shared) if shared.names.len() == 1 => return change(shared),
        Some(shared) => {
            shared.names.retain(|n| n != name);
            shared.clone()
        }
        None => PinData {
            doc: doc.to_owned(),
            ..PinData::default()
        },
    };
    own.names = vec![name.to_owned()];
    change(&mut own);
    data.pins.push(own);
}

/// What the elements say
struct Facts<'c> {
    circuit: &'c PartCircuit,
    /// The pins at each node
    pins: BTreeMap<ObjectId, Vec<&'c str>>,
    /// The nodes that carry a supply of the part
    supplies: BTreeSet<ObjectId>,
    has_switch: bool,
    /// A switch has a diode while it is off, so whether it blocks depends on the way
    has_diode: bool,
    /// The page that says a switch blocks both ways
    blocks: Option<String>,
    pulls: BTreeMap<&'c str, InnerPull>,
    /// Pins that show Rd whenever the part has no supply, with the page
    rd: BTreeMap<&'c str, &'c str>,
    /// Those and the pins that show it only with another pin joined to them
    rd_seen: BTreeSet<&'c str>,
    to_supply: BTreeSet<&'c str>,
    discharge: Vec<erc_model::part_data::Figure>,
}

impl<'c> Facts<'c> {
    fn new(circuit: &'c PartCircuit, data: &PartData) -> Facts<'c> {
        let pins = circuit.pins_by_node();
        let mut supplies = BTreeSet::new();
        for object in &circuit.flat().objects {
            if let Body::Pin(pin) = &object.body {
                let is_supply = data
                    .pins
                    .iter()
                    .any(|p| p.supply.as_ref() == Some(&object.name));
                if is_supply || pin.undervoltage.is_some() {
                    supplies.extend(pin.node.id());
                }
            }
            object.body.clone().walk(&mut Powered(&mut supplies));
        }
        Facts {
            circuit,
            pins,
            supplies,
            has_switch: false,
            has_diode: false,
            blocks: None,
            pulls: BTreeMap::new(),
            rd: BTreeMap::new(),
            rd_seen: BTreeSet::new(),
            to_supply: BTreeSet::new(),
            discharge: Vec::new(),
        }
    }

    fn at(&self, node: &Ref) -> &[&'c str] {
        let pins = node.id().and_then(|id| self.pins.get(&id));
        pins.map_or(&[], Vec::as_slice)
    }

    fn is_ground(&self, node: &Ref) -> bool {
        is_ground(self.circuit.name_of(node)) || self.at(node).iter().any(|pin| is_ground(pin))
    }

    fn is_supply(&self, node: &Ref) -> bool {
        node.id().is_some_and(|id| self.supplies.contains(&id))
    }

    fn element(&mut self, object: &'c Object) {
        if object.from_figure {
            return;
        }
        match &object.body {
            Body::Switch(switch) => {
                // A switch at ground or inside the part carries no power through it
                let passes = |node| !self.at(node).is_empty() && !self.is_ground(node);
                if !passes(&switch.a) || !passes(&switch.b) {
                    return;
                }
                match &switch.off {
                    Some(Off::Blocks) => {
                        self.has_switch = true;
                        self.blocks.get_or_insert_with(|| object.doc.clone());
                    }
                    Some(Off::DiodeFrom { from_figure, .. }) => {
                        self.has_switch |= !from_figure;
                        self.has_diode = true;
                    }
                    None => self.has_diode = true,
                }
            }
            Body::Fet(_) | Body::Bjt(_) => self.has_diode = true,
            Body::Resistor(resistor) => {
                for (pin, other) in [(&resistor.a, &resistor.b), (&resistor.b, &resistor.a)] {
                    self.resistor(object, resistor, pin, other);
                }
            }
            Body::Diode(diode) if self.is_supply(&diode.cathode) && diode.on.is_none() => {
                let pins = self.at(&diode.anode).to_vec();
                self.to_supply.extend(pins);
            }
            _ => {}
        }
    }

    /// Whether a resistor from `node` to ground with this condition is there while the part is off: a pin of it has the
    /// level that opens the switch at the same node. Without such a switch a low pin is taken for an enable.
    fn discharges(&self, on: &Condition, node: &Ref) -> bool {
        let id = node.id();
        let objects = self.circuit.flat().objects.iter();
        let closes: Vec<&Condition> = objects
            .filter_map(|object| match &object.body {
                Body::Switch(s) if id.is_some() && (s.a.id() == id || s.b.id() == id) => {
                    s.on.as_ref()
                }
                _ => None,
            })
            .filter(|c| !c.low.is_empty() || !c.high.is_empty())
            .collect();
        if closes.is_empty() {
            return !on.low.is_empty();
        }
        let shares = |one: &[Ref], other: &[Ref]| {
            let mut one = one.iter().filter_map(Ref::id);
            one.any(|pin| other.iter().any(|r| r.id() == Some(pin)))
        };
        let mut closes = closes.into_iter();
        closes.any(|c| shares(&c.high, &on.low) || shares(&c.low, &on.high))
    }

    /// A resistor from the pins at `pin` to a supply or to ground
    fn resistor(&mut self, object: &'c Object, resistor: &Resistor, pin: &Ref, other: &Ref) {
        let (up, down) = (self.is_supply(other), self.is_ground(other));
        if !(up || down) || self.is_ground(pin) || (up && self.is_supply(pin)) {
            return;
        }
        let always = Condition::default();
        let on = resistor.on.as_ref().unwrap_or(&always);
        let ohms = resistor.ohms.as_ref();
        let ohms = ohms.and_then(|ohms| self.circuit.figure(object, &ohms.limits));
        let pins = self.at(pin).to_vec();
        // What an inner node switches, such as a register bit, is no pull that the part always has
        let mut nodes = on.high.iter().chain(&on.low);
        let is_by_pins = nodes.all(|node| !self.at(node).is_empty());
        if !on.unpowered.is_empty() {
            if down {
                self.rd_seen.extend(&pins);
                if on.joined.is_empty() {
                    self.rd
                        .extend(pins.iter().map(|p| (*p, object.doc.as_str())));
                }
            }
        } else if down && self.discharges(on, pin) {
            self.discharge.extend(ohms.filter(|_| !pins.is_empty()));
        } else if on.joined.is_empty() && is_by_pins {
            let side = if up { PullSide::Up } else { PullSide::Down };
            let doc = object.doc.clone();
            let pull = InnerPull { side, ohms, doc };
            for pin in pins {
                self.pulls.entry(pin).or_insert_with(|| pull.clone());
            }
        }
    }
}

/// Collects the nodes whose supply a condition asks for
struct Powered<'s>(&'s mut BTreeSet<ObjectId>);

impl circuit_model::kinds::Fields for Powered<'_> {
    fn condition(&mut self, _: &'static str, v: &mut Option<Condition>) {
        if let Some(v) = v {
            let named = v.powered.iter().chain(&v.powered_any).chain(&v.unpowered);
            self.0.extend(named.filter_map(Ref::id));
        }
    }
}
