//! Nested parts put in place: a circuit that uses another one becomes one circuit. The pins of the nested circuit are
//! joined to the nodes of the outer one, its parameters become numbers, and the names of its elements start with that of
//! the part: the switch `S` inside `X1` is `X1.S`.

use super::{ElementRef, Stop};
use circuit_model::circuit::{Circuit, Object};
use circuit_model::expr::Expr;
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::{Body, Part, Pin, Resistor, Scripted};
use circuit_model::value::{Limits, Quantity};
use erc_model::part_circuit::{PartCircuit, ScriptTable};
use std::collections::{BTreeMap, BTreeSet};

/// The most elements that all nested parts of a circuit bring in: a few circuits that use each other several times each
/// would write out millions
const PLACED_MAX: usize = 10_000;

/// An element as a finding names it. One of a nested part has the id of the outermost part it is in, which is what
/// [`PartCircuit::flat`] and a picture of the circuit have.
pub(super) fn element_of(object: &Object) -> ElementRef {
    ElementRef {
        object: object.within.unwrap_or(object.id).0,
        ..ElementRef::of(object)
    }
}

/// The circuit with its nested parts in place, and why one is not, or not whole
pub(super) fn in_place(circuit: &PartCircuit) -> (PartCircuit, Vec<Stop>) {
    let flat = circuit.flat();
    if !flat.objects.iter().any(|o| matches!(o.body, Body::Part(_))) {
        return (circuit.clone(), Vec::new());
    }
    let parameters = flat.objects.iter().filter_map(|o| match &o.body {
        Body::Parameter(p) => Some((o.name.as_str(), p.value.as_ref()?.limits.typ?)),
        _ => None,
    });
    let mut placing = Placing {
        circuit,
        parameters: parameters.collect(),
        objects: Vec::new(),
        ties: Vec::new(),
        stops: Vec::new(),
        scripts: BTreeMap::new(),
        placed: 0,
    };
    let mut open: Vec<Object> = flat.objects.iter().rev().cloned().collect();
    while let Some(object) = open.pop() {
        match placing.inside(&object) {
            Some(objects) => open.extend(objects.into_iter().rev()),
            None => placing.objects.push(object),
        }
    }
    placing.finish()
}

struct Placing<'c> {
    circuit: &'c PartCircuit,
    /// Those of the outer circuit; an expression of a nested part has the numbers of its own already
    parameters: BTreeMap<&'c str, f64>,
    objects: Vec<Object>,
    /// Two outer nodes that a nested part joins, each pair as a resistor of 0 ohm
    ties: Vec<(ObjectId, ObjectId, Object)>,
    stops: Vec<Stop>,
    /// What the scripts of nested parts answer, by the id of the element in its place
    scripts: BTreeMap<ObjectId, Result<ScriptTable, String>>,
    /// The elements put in place so far
    placed: usize,
}

impl Placing<'_> {
    /// The elements inside a nested part, joined to the nodes around it; `None` for another element, and for a part that
    /// is not followed, which is a stop
    fn inside(&mut self, object: &Object) -> Option<Vec<Object>> {
        let Body::Part(part) = &object.body else {
            return None;
        };
        let what = if part.circuit.is_empty() {
            &part.part
        } else {
            &part.circuit
        };
        let Some(circuit) = self.circuit.nested().get(&part.circuit) else {
            self.stop(object, format!("what is inside {what} is not followed"));
            return None;
        };
        let inside = match circuit.unrolled() {
            Ok(inside) => inside,
            Err(e) => {
                self.stop(
                    object,
                    format!("what is inside {what} is not followed: {e}"),
                );
                return None;
            }
        };
        self.placed += inside.objects.len();
        if self.placed > PLACED_MAX {
            let why = "the nested parts have too many elements to follow them all";
            self.stop(object, why.to_owned());
            return None;
        }
        let prefix = match object.name.as_str() {
            "" => what,
            name => name,
        };
        let nodes = self.joined(object, part, &inside, prefix);
        let values = self.values(object, part, &inside);
        let mut out = Vec::new();
        for own in &inside.objects {
            let is_replaced = matches!(own.body, Body::Pin(_) | Body::Parameter(_))
                || own.body.is_drawing()
                || nodes.contains_key(&own.id);
            if is_replaced {
                continue;
            }
            let mut copy = own.clone();
            copy.id = id_inside(object, own.id);
            copy.within = Some(object.within.unwrap_or(object.id));
            copy.name = match own.name.as_str() {
                "" => prefix.to_owned(),
                name => format!("{prefix}.{name}"),
            };
            if copy.doc.is_empty() {
                copy.doc.clone_from(&object.doc);
            }
            copy.from_figure |= object.from_figure;
            (copy.sheet, copy.place, copy.symbol) = (None, None, None);
            copy.body.refs(&mut |_, r| {
                if let Some(id) = r.id() {
                    let around = nodes.get(&id).cloned();
                    *r = around.unwrap_or_else(|| Ref::Id(id_inside(object, id)));
                }
            });
            copy.body.expressions(&mut |e| {
                if let Expr::Parameter(name) = e {
                    let value = values.get(name.as_str()).copied().flatten();
                    // A name that no parameter around it has: its value is not known
                    let unknown = || Expr::Parameter(format!("{prefix}.{name}"));
                    *e = value.map_or_else(unknown, Expr::Number);
                }
            });
            if let (Body::Scripted(before), Body::Scripted(after)) = (&own.body, &copy.body) {
                let answers = self.answers((&part.circuit, own.id), before, after);
                self.scripts.insert(copy.id, answers);
            }
            out.push(copy);
        }
        Some(out)
    }

    /// The node around the part for each node of `inside` that has a pin. A pin that only one of the two sides has is a
    /// stop: whether it is left open, or was forgotten, nobody says.
    fn joined(
        &mut self,
        object: &Object,
        part: &Part,
        inside: &Circuit,
        prefix: &str,
    ) -> BTreeMap<ObjectId, Ref> {
        let mut nodes: BTreeMap<ObjectId, Ref> = BTreeMap::new();
        let mut used: BTreeSet<&str> = BTreeSet::new();
        for (own, pin) in inside.pins() {
            let Some((name, around)) = join_of(part, own, pin) else {
                self.stop(object, format!("its pin {} is not joined", own.name));
                continue;
            };
            used.insert(name);
            let (Some(node), Some(to)) = (pin.node.id(), around.id()) else {
                continue;
            };
            match nodes.get(&node).and_then(Ref::id) {
                None => {
                    nodes.insert(node, around.clone());
                }
                Some(first) if first != to => {
                    let name = format!("{prefix}.{}", own.name);
                    self.ties
                        .push((first, to, tie(object, own, name, (first, to))));
                }
                Some(_) => {}
            }
        }
        for (name, _) in &part.pins {
            if !used.contains(name.as_str()) {
                self.stop(object, format!("{} has no pin {name}", part.circuit));
            }
        }
        nodes
    }

    /// The parameters of `inside` with the values the part gives them, else their own. One that is given a value nobody
    /// can compute has none.
    fn values(
        &mut self,
        object: &Object,
        part: &Part,
        inside: &Circuit,
    ) -> BTreeMap<String, Option<f64>> {
        let own = inside.objects.iter().filter_map(|o| match &o.body {
            Body::Parameter(p) => Some((o.name.as_str(), p.value.as_ref().map(|v| &v.limits))),
            _ => None,
        });
        let own: BTreeMap<&str, Option<&Limits>> = own.collect();
        let around = |name: &str| self.parameters.get(name).copied();
        let given: BTreeMap<&str, Option<f64>> = part
            .values
            .iter()
            .map(|(name, value)| (name.as_str(), value.constant(&around)))
            .collect();
        let stated = |name: &str| match given.get(name) {
            Some(value) => *value,
            None => own.get(name).copied().flatten()?.typ,
        };
        let computed = |name: &str| {
            if given.contains_key(name) {
                return None;
            }
            let limits = own.get(name).copied().flatten()?;
            limits.expr.as_ref()?.constant(&stated)
        };
        let out = own.keys().map(|name| {
            let value = stated(name).or_else(|| computed(name));
            ((*name).to_owned(), value)
        });
        let out = out.collect();
        for name in given.keys().filter(|name| !own.contains_key(*name)) {
            self.stop(object, format!("{} has no parameter {name}", part.circuit));
        }
        out
    }

    /// What the script of a nested part answers. It ran with the values in the circuit, not with those from around it.
    fn answers(
        &self,
        (circuit, own): (&str, ObjectId),
        before: &Scripted,
        after: &Scripted,
    ) -> Result<ScriptTable, String> {
        if before.values != after.values {
            return Err("its script is not run with the values that it gets here".to_owned());
        }
        self.circuit
            .nested_script(circuit, own)
            .cloned()
            .map_err(str::to_owned)
    }

    fn stop(&mut self, object: &Object, why: String) {
        let Body::Part(part) = &object.body else {
            return;
        };
        self.stops.push(Stop {
            element: element_of(object),
            why,
            nodes: part.pins.iter().filter_map(|(_, r)| Ref::id(r)).collect(),
        });
    }

    /// Makes one node of each pair that a nested part joins. Two nodes with pins stay two, with the tie between them:
    /// the pins of one node count as one connection of the part.
    fn finish(mut self) -> (PartCircuit, Vec<Stop>) {
        let pins = self.circuit.pins_by_node();
        let mut stands_for: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
        for (a, b, tie) in std::mem::take(&mut self.ties) {
            let (a, b) = (last(&stands_for, a), last(&stands_for, b));
            if a == b {
                continue;
            }
            match (pins.contains_key(&a), pins.contains_key(&b)) {
                (true, true) => self.objects.push(tie),
                (false, true) => {
                    stands_for.insert(a, b);
                }
                (_, false) => {
                    stands_for.insert(b, a);
                }
            }
        }
        if !stands_for.is_empty() {
            for object in &mut self.objects {
                object.body.refs(&mut |_, r| {
                    if let Some(id) = r.id() {
                        *r = Ref::Id(last(&stands_for, id));
                    }
                });
            }
            for node in self.stops.iter_mut().flat_map(|stop| &mut stop.nodes) {
                *node = last(&stands_for, *node);
            }
        }
        let mut whole = Circuit::new(self.circuit.flat().name.clone());
        whole.objects = self.objects;
        let scripts: Vec<(Scripted, Result<ScriptTable, String>)> = whole
            .objects
            .iter()
            .filter_map(|o| {
                let Body::Scripted(scripted) = &o.body else {
                    return None;
                };
                let nested = self.scripts.remove(&o.id);
                let own = || self.circuit.script(o.id).cloned().map_err(str::to_owned);
                Some((scripted.clone(), nested.unwrap_or_else(own)))
            })
            .collect();
        let whole = PartCircuit::new(whole, BTreeMap::new())
            .expect("only a repeat fails to be written out, and none is left");
        let whole = whole.with_scripts(&|scripted| {
            let mut known = scripts.iter();
            let found = known.find(|(s, _)| s == scripted);
            found.map_or_else(
                || Err("its script is not run".to_owned()),
                |(_, t)| t.clone(),
            )
        });
        (whole, self.stops)
    }
}

/// The node that stands for `id` in the end
fn last(stands_for: &BTreeMap<ObjectId, ObjectId>, mut id: ObjectId) -> ObjectId {
    while let Some(next) = stands_for.get(&id) {
        id = *next;
    }
    id
}

/// The id of an object of a nested part in its place: each use of a circuit has its own
fn id_inside(part: &Object, own: ObjectId) -> ObjectId {
    ObjectId::derived(&["inside", &part.id.to_string(), &own.to_string()])
}

/// How the part joins a pin of its circuit: by the pin's name, or else its number
fn join_of<'p>(part: &'p Part, own: &Object, pin: &Pin) -> Option<(&'p str, &'p Ref)> {
    let by = |wanted: &str| part.pins.iter().find(|(name, _)| name == wanted);
    let numbered = || by(&pin.number).filter(|_| !pin.number.is_empty());
    let (name, node) = by(&own.name).or_else(numbered)?;
    Some((name.as_str(), node))
}

/// What a nested part is between two outer nodes when both of its pins are on one node
fn tie(object: &Object, own: &Object, name: String, (a, b): (ObjectId, ObjectId)) -> Object {
    let ohms = Limits {
        typ: Some(0.0),
        ..Limits::default()
    };
    let mut out = Object::new(Resistor {
        a: Ref::Id(a),
        b: Ref::Id(b),
        ohms: Some(Quantity::from(ohms)),
        on: None,
        model: None,
    });
    out.id = id_inside(object, own.id);
    out.within = Some(object.within.unwrap_or(object.id));
    out.name = name;
    out.doc.clone_from(&object.doc);
    out.from_figure = object.from_figure;
    out
}
