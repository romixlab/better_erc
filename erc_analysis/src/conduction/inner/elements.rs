//! The elements of a circuit as links between its nodes. A switch is a contact, and beside it the body diode that is
//! left while it is off. A buffer or an inverter is a link for the signal only.

use super::parts::element_of;
use super::ways::Reach;
use super::{ElementRef, InnerEdge, Kind, OpensAbove, Role, Seen, Stop, Way, When, logic};
use circuit_model::circuit::Object;
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::{Bjt, Body, Fet, Gate, Switch, Target};
use circuit_model::value::{BjtPolarity, Channel, Condition, FetType, Logic, Off};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// How the reason ends where a circuit does not say what is left of a contact while it is open
const OFF_NOT_KNOWN: &str = " does while it is off";

/// The links of every element; one that has none and may conduct is a stop
pub(super) fn links(seen: &Seen, stops: &mut Vec<Stop>) -> Vec<Way> {
    let mut out = Vec::new();
    let mut driving = Vec::new();
    for object in &seen.circuit.flat().objects {
        let element = element_of(object);
        match &object.body {
            Body::Switch(switch) => seen.switch(object, switch, &mut out),
            Body::Fet(fet) => seen.fet(object, fet, &mut out),
            Body::Bjt(bjt) => seen.bjt(object, bjt, &mut out, stops),
            Body::Resistor(r) => {
                let ohms = seen.figure(object, r.ohms.as_ref().map(|q| &q.limits));
                let edge = InnerEdge {
                    ohms,
                    ..plain(Kind::Resistor, seen.condition(r.on.as_ref()), element)
                };
                push(&mut out, &r.a, &r.b, edge);
            }
            Body::Inductor(l) => {
                let ohms = seen.figure(object, l.series_ohms.as_ref().map(|q| &q.limits));
                let edge = InnerEdge {
                    ohms,
                    ..plain(Kind::Resistor, seen.condition(l.on.as_ref()), element)
                };
                push(&mut out, &l.a, &l.b, edge);
            }
            Body::Diode(d) => {
                let volts = seen.figure(object, d.volts.as_ref().map(|q| &q.limits));
                let edge = InnerEdge {
                    volts,
                    ..plain(Kind::Diode, seen.condition(d.on.as_ref()), element)
                };
                push(&mut out, &d.anode, &d.cathode, edge);
            }
            Body::Zener(z) => {
                let volts = seen.figure(object, z.volts.as_ref().map(|q| &q.limits));
                let edge = InnerEdge {
                    volts,
                    ..plain(Kind::Clamp, seen.condition(z.on.as_ref()), element)
                };
                push(&mut out, &z.anode, &z.cathode, edge);
            }
            Body::Gate(gate) => {
                seen.signal(object, gate, &mut out);
                driving.push((object, [gate.supply.as_ref(), gate.ground.as_ref()]));
            }
            Body::Latch(latch) => {
                driving.push((object, [latch.supply.as_ref(), latch.ground.as_ref()]));
            }
            body => {
                if let Some(why) = stops_at(body) {
                    stops.push(Stop {
                        element,
                        why: why.to_owned(),
                        nodes: match body {
                            // Nobody knows what it joins
                            Body::Unknown { .. } => seen.order.clone(),
                            _ => terminals(object),
                        },
                    });
                }
            }
        }
    }
    // An output that comes to a pin joins it to a supply or a ground, and may let a current back in. One that only
    // drives gates inside is followed where a condition names it.
    let reach = Reach::new(&out);
    for (object, others) in driving {
        let mut nodes = logic::outputs(&object.body);
        let supplies: Vec<ObjectId> = others.into_iter().flatten().filter_map(Ref::id).collect();
        let reached = reach.from(&nodes, &seen.outer);
        // A pull-up inside joins the output to the supply of the gate, which is no pin that it drives
        let mut pins = reached.intersection(&seen.outer);
        if pins.all(|pin| supplies.contains(pin)) {
            continue;
        }
        nodes.extend(supplies);
        stops.push(Stop {
            element: element_of(object),
            why: "what flows through the output of a gate is not followed".to_owned(),
            nodes,
        });
    }
    out
}

/// When each element conducts by itself, and when each `rest` is closed, by the id in [`ElementRef::object`]
pub(super) fn conditions(seen: &Seen, links: &[Way]) -> BTreeMap<u64, When> {
    let own = links
        .iter()
        .filter(|link| !matches!(link.role, Role::Side | Role::Leak));
    let own = own.flat_map(|link| {
        let elements = link.edge.elements.iter();
        elements.map(|element| (element.object, link.edge.when.clone()))
    });
    let objects = seen.circuit.flat().objects.iter();
    let stated = objects.filter_map(|object| match &object.body {
        Body::Rest(rest) => {
            let closed = rest.closed.as_ref()?;
            Some((element_of(object).object, seen.condition(Some(closed))))
        }
        _ => None,
    });
    let mut out: BTreeMap<u64, When> = BTreeMap::new();
    for (object, when) in own.chain(stated) {
        match out.entry(object) {
            Entry::Vacant(free) => {
                free.insert(when);
            }
            Entry::Occupied(mut other) if *other.get() != when => {
                let why = "one condition for all that is inside the part";
                other.insert(When::NotKnown(why.to_owned()));
            }
            Entry::Occupied(_) => {}
        }
    }
    out
}

/// The condition of a diode that may be left while the contact of an element is open
pub(super) fn left_open(element: &ElementRef) -> When {
    When::NotKnown(format!("what the {}{OFF_NOT_KNOWN}", element.name))
}

/// Whether a way is there only because nothing says what is left while a contact is open
pub(super) fn is_left_open(when: &When) -> bool {
    match when {
        When::NotKnown(why) => why.ends_with(OFF_NOT_KNOWN),
        When::All(terms) => terms.iter().any(is_left_open),
        When::Any(terms) => !terms.is_empty() && terms.iter().all(is_left_open),
        _ => false,
    }
}

/// Why an element without links stops the reduction; `None` for what conducts nothing, or is told of elsewhere
fn stops_at(body: &Body) -> Option<&'static str> {
    match body {
        Body::Capacitor(_) => Some("a capacitor passes AC only, which is not followed"),
        Body::Coupling(_) | Body::Line(_) => Some("what it couples is not followed"),
        Body::VoltageSource(_)
        | Body::CurrentSource(_)
        | Body::ControlledSource(_)
        | Body::ExpressionSource(_)
        | Body::LaplaceSource(_) => Some("what a source drives is not followed"),
        Body::OpAmp(_) | Body::Comparator(_) => Some("what an amplifier drives is not followed"),
        Body::Unknown { .. } => Some("this version does not know its kind"),
        _ => None,
    }
}

/// The nodes that an object's terminals join
pub(super) fn terminals(object: &Object) -> Vec<ObjectId> {
    let mut out = Vec::new();
    object.body.clone().refs(&mut |target, r| {
        if matches!(target, Target::Terminal(_)) {
            out.extend(r.id());
        }
    });
    out
}

/// An edge of one element that states nothing but its condition
pub(super) fn plain(kind: Kind, when: When, element: ElementRef) -> InnerEdge {
    InnerEdge {
        kind,
        when,
        ohms: None,
        volts: None,
        passes_up_to: Vec::new(),
        opens_above: Vec::new(),
        has_other_limit: false,
        elements: vec![element],
    }
}

fn push(out: &mut Vec<Way>, a: &Ref, b: &Ref, edge: InnerEdge) {
    push_as(out, Role::Main, (a, b), edge);
}

fn push_as(out: &mut Vec<Way>, role: Role, (a, b): (&Ref, &Ref), edge: InnerEdge) {
    // The loader leaves no reference that finds nothing
    if let (Some(a), Some(b)) = (a.id(), b.id())
        && a != b
    {
        out.push(Way { a, b, edge, role });
    }
}

impl Seen<'_> {
    /// The signal through a buffer or an inverter. Another gate makes a new signal of several, which is no way.
    fn signal(&self, object: &Object, gate: &Gate, out: &mut Vec<Way>) {
        let (Logic::Buffer | Logic::Not, [input]) = (gate.logic, gate.inputs.as_slice()) else {
            return;
        };
        let when = gate
            .supply
            .as_ref()
            .map_or(When::Always, |r| self.supply(r, When::Powered));
        let kind = Kind::Buffer { both_ways: false };
        let edge = plain(kind, when, element_of(object));
        let supplies = [&gate.supply, &gate.ground].into_iter().flatten();
        let role = Role::Gate(supplies.filter_map(Ref::id).collect());
        push_as(out, role, (input, &gate.output), edge);
    }

    /// A condition on the supply at a node
    fn supply(&self, r: &Ref, make: fn(erc_model::PinId) -> When) -> When {
        self.pin(r).map_or_else(
            |why| When::NotKnown(format!("{why}, whose supply counts")),
            make,
        )
    }

    fn switch(&self, object: &Object, switch: &Switch, out: &mut Vec<Way>) {
        let element = element_of(object);
        let is_sensed = switch.control.is_some() || switch.senses.is_some();
        let when = if is_sensed {
            When::NotKnown(format!("a voltage or a current works the {}", element.name))
        } else {
            self.condition(switch.on.as_ref())
        };
        let passes_up_to = switch.passes_up_to.as_ref().map(|r| self.pin(r));
        // A pin that opens it or sets its voltage, and that the symbol does not have
        let mut watched = switch
            .opens_above
            .iter()
            .flat_map(|o| o.pins.iter().chain(&o.set_by));
        let is_blind = watched.any(|r| self.pin(r).is_err());
        let edge = InnerEdge {
            has_other_limit: is_blind || matches!(passes_up_to, Some(Err(_))),
            ohms: self.figure(object, switch.ohms.as_ref().map(|q| &q.limits)),
            passes_up_to: passes_up_to.into_iter().flatten().collect(),
            opens_above: Vec::from_iter(switch.opens_above.as_ref().map(|o| {
                OpensAbove {
                    pins: o.pins.iter().filter_map(|r| self.pin(r).ok()).collect(),
                    volts: self.limit(object, o, o.volts.as_ref()),
                    set_by: o.set_by.as_ref().and_then(|r| self.pin(r).ok()),
                    table: o
                        .table
                        .iter()
                        .filter_map(|row| {
                            Some((row.ohms, self.limit(object, o, Some(&row.volts))?))
                        })
                        .collect(),
                }
            })),
            ..plain(Kind::Contact, when, element.clone())
        };
        push(out, &switch.a, &switch.b, edge);
        if let Some(ohms) = &switch.off_ohms {
            let edge = InnerEdge {
                ohms: self.figure(object, Some(&ohms.limits)),
                ..plain(Kind::Resistor, When::Always, element.clone())
            };
            push_as(out, Role::Leak, (&switch.a, &switch.b), edge);
        }
        match &switch.off {
            Some(Off::DiodeFrom { from, from_figure }) => {
                let to = if *from == switch.a {
                    &switch.b
                } else {
                    &switch.a
                };
                let element = ElementRef {
                    from_figure: element.from_figure || *from_figure,
                    ..element
                };
                let edge = plain(Kind::Diode, When::Always, element);
                push_as(out, Role::Side, (from, to), edge);
            }
            Some(Off::Blocks) => {}
            None => {
                // The datasheet does not say what is left while it is off: a diode either way may be
                let edge = plain(Kind::Diode, left_open(&element), element);
                push_as(out, Role::Side, (&switch.a, &switch.b), edge.clone());
                push_as(out, Role::Side, (&switch.b, &switch.a), edge);
            }
        }
    }

    /// A limit of `opens_above` with the page of its value, of the limits, or of the switch
    fn limit(
        &self,
        object: &Object,
        of: &circuit_model::value::OpensAbove,
        limits: Option<&circuit_model::value::Limits>,
    ) -> Option<erc_model::part_data::Figure> {
        let mut limits = limits?.clone();
        limits.doc = limits.doc.or_else(|| of.doc.clone());
        self.figure(object, Some(&limits))
    }

    /// A bipolar transistor: its contact, and the junctions from the base to the collector and the emitter
    fn bjt(&self, object: &Object, bjt: &Bjt, out: &mut Vec<Way>, stops: &mut Vec<Stop>) {
        let element = element_of(object);
        let is_npn = bjt.polarity == BjtPolarity::Npn;
        let when = self.level(&bjt.base, is_npn);
        let edge = plain(Kind::Contact, when, element.clone());
        push(out, &bjt.collector, &bjt.emitter, edge);
        for end in [&bjt.collector, &bjt.emitter] {
            let ends = if is_npn {
                (&bjt.base, end)
            } else {
                (end, &bjt.base)
            };
            let edge = plain(Kind::Diode, When::Always, element.clone());
            push_as(out, Role::Side, ends, edge);
        }
        if bjt.substrate.is_some() {
            stops.push(Stop {
                element,
                why: "which junction its substrate has is not known".to_owned(),
                nodes: terminals(object),
            });
        }
    }

    fn fet(&self, object: &Object, fet: &Fet, out: &mut Vec<Way>) {
        let element = element_of(object);
        let is_n = fet.channel == Channel::N;
        let when = match fet.build {
            FetType::Enhancement => self.level(&fet.gate, is_n),
            FetType::Depletion | FetType::Junction => When::NotKnown(format!(
                "the {} conducts without a gate voltage",
                element.name
            )),
        };
        let edge = InnerEdge {
            // Between two lines an N channel passes no more than its gate voltage less the threshold
            has_other_limit: is_n && !self.is_ground(&fet.drain) && !self.is_ground(&fet.source),
            ohms: self.figure(object, fet.ohms.as_ref().map(|q| &q.limits)),
            ..plain(Kind::Contact, when, element.clone())
        };
        push(out, &fet.drain, &fet.source, edge);
        // The bulk has a junction to both ends; in a junction transistor the gate has them
        let bulk = match fet.build {
            FetType::Junction => &fet.gate,
            FetType::Enhancement | FetType::Depletion => fet.bulk.as_ref().unwrap_or(&fet.source),
        };
        for end in [&fet.drain, &fet.source] {
            let (from, to) = if is_n { (bulk, end) } else { (end, bulk) };
            let edge = plain(Kind::Diode, When::Always, element.clone());
            push_as(out, Role::Side, (from, to), edge);
        }
    }

    /// When all lists of a condition hold
    pub(super) fn condition(&self, on: Option<&Condition>) -> When {
        let Some(on) = on else { return When::Always };
        let joined = (!on.joined.is_empty()).then(|| {
            let pins: Result<Vec<_>, _> = on.joined.iter().map(|r| self.pin(r)).collect();
            pins.map_or_else(When::NotKnown, When::Joined)
        });
        // A gate that has one of these supplies has it wherever the condition can hold
        let powered: Vec<_> = on.powered.iter().filter_map(|r| self.pin(r).ok()).collect();
        let level = |r: &Ref, high| self.level_while(r, high, powered.clone());
        let any = (!on.powered_any.is_empty())
            .then(|| When::any(on.powered_any.iter().map(|r| self.supply(r, When::Powered))));
        When::all(
            on.high
                .iter()
                .map(|r| level(r, true))
                .chain(on.low.iter().map(|r| level(r, false)))
                .chain(on.powered.iter().map(|r| self.supply(r, When::Powered)))
                .chain(any)
                .chain(on.unpowered.iter().map(|r| self.supply(r, When::Unpowered)))
                .chain(joined),
        )
    }
}
