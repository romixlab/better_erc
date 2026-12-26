//! The elements of a circuit as links between its nodes. A switch is a contact, and beside it the body diode that is
//! left while it is off.

use super::{ElementRef, InnerEdge, Kind, OpensAbove, Seen, Stop, When};
use circuit_model::circuit::Object;
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::{Body, Fet, Switch, Target};
use circuit_model::value::{Channel, Condition, FetType, Off};

/// One element, or one half of it, between two nodes
pub(super) struct Link {
    pub a: ObjectId,
    pub b: ObjectId,
    pub edge: InnerEdge,
}

/// The links of every element; one that has none and may conduct is a stop
pub(super) fn links(seen: &Seen, stops: &mut Vec<Stop>) -> Vec<Link> {
    let mut out = Vec::new();
    for object in &seen.circuit.flat().objects {
        let element = ElementRef::of(object);
        match &object.body {
            Body::Switch(switch) => seen.switch(object, switch, &mut out),
            Body::Fet(fet) => seen.fet(object, fet, &mut out),
            Body::Bjt(bjt) => {
                let on_high = bjt.polarity == circuit_model::value::BjtPolarity::Npn;
                let when = seen.level(&bjt.base, on_high);
                let edge = plain(Kind::Contact, when, element);
                push(&mut out, &bjt.collector, &bjt.emitter, edge);
            }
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
            body => {
                if let Some(why) = stops_at(body) {
                    stops.push(Stop {
                        element,
                        why: why.to_owned(),
                        nodes: terminals(object),
                    });
                }
            }
        }
    }
    out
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
        Body::Gate(_) | Body::Latch(_) => Some("what a gate drives is not followed"),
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

fn push(out: &mut Vec<Link>, a: &Ref, b: &Ref, edge: InnerEdge) {
    // The loader leaves no reference that finds nothing
    if let (Some(a), Some(b)) = (a.id(), b.id())
        && a != b
    {
        out.push(Link { a, b, edge });
    }
}

impl Seen<'_> {
    fn switch(&self, object: &Object, switch: &Switch, out: &mut Vec<Link>) {
        let element = ElementRef::of(object);
        let is_sensed = switch.control.is_some() || switch.senses.is_some();
        let when = if is_sensed {
            When::NotKnown(format!("a voltage or a current works the {}", element.name))
        } else {
            self.condition(switch.on.as_ref())
        };
        let passes_up_to = switch.passes_up_to.as_ref().map(|r| self.pin(r));
        let edge = InnerEdge {
            has_other_limit: matches!(passes_up_to, Some(Err(_))),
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
                push(out, from, to, plain(Kind::Diode, When::Always, element));
            }
            Some(Off::Blocks) => {}
            None => {
                // The datasheet does not say what is left while it is off: a diode either way may be
                let why = format!("what the {} does while it is off", element.name);
                let edge = plain(Kind::Diode, When::NotKnown(why), element);
                push(out, &switch.a, &switch.b, edge.clone());
                push(out, &switch.b, &switch.a, edge);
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

    fn fet(&self, object: &Object, fet: &Fet, out: &mut Vec<Link>) {
        let element = ElementRef::of(object);
        let is_n = fet.channel == Channel::N;
        let when = match fet.build {
            FetType::Enhancement => self.level(&fet.gate, is_n),
            FetType::Depletion | FetType::Junction => When::NotKnown(format!(
                "the {} conducts without a gate voltage",
                element.name
            )),
        };
        let edge = InnerEdge {
            ohms: self.figure(object, fet.ohms.as_ref().map(|q| &q.limits)),
            ..plain(Kind::Contact, when, element.clone())
        };
        push(out, &fet.drain, &fet.source, edge);
        if fet.build == FetType::Junction {
            return;
        }
        let bulk = fet.bulk.as_ref().unwrap_or(&fet.source);
        for end in [&fet.drain, &fet.source] {
            let (from, to) = if is_n { (bulk, end) } else { (end, bulk) };
            let edge = plain(Kind::Diode, When::Always, element.clone());
            push(out, from, to, edge);
        }
    }

    /// When all lists of a condition hold
    pub(super) fn condition(&self, on: Option<&Condition>) -> When {
        let Some(on) = on else { return When::Always };
        let pin = |r: &Ref, make: fn(erc_model::PinId) -> When| {
            self.pin(r).map_or_else(
                |why| When::NotKnown(format!("{why}, whose supply counts")),
                make,
            )
        };
        let joined = (!on.joined.is_empty()).then(|| {
            let pins: Result<Vec<_>, _> = on.joined.iter().map(|r| self.pin(r)).collect();
            pins.map_or_else(When::NotKnown, When::Joined)
        });
        let any = (!on.powered_any.is_empty())
            .then(|| When::any(on.powered_any.iter().map(|r| pin(r, When::Powered))));
        When::all(
            on.high
                .iter()
                .map(|r| self.level(r, true))
                .chain(on.low.iter().map(|r| self.level(r, false)))
                .chain(on.powered.iter().map(|r| pin(r, When::Powered)))
                .chain(any)
                .chain(on.unpowered.iter().map(|r| pin(r, When::Unpowered)))
                .chain(joined),
        )
    }
}
