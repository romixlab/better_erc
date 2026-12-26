//! What is wrong with the circuit of an entry: a pin that the entry does not have, a value without its page, and a fact
//! that a key of the entry states too.

use super::super::file::{Entry, Problems};
use super::{Found, derive};
use circuit_model::circuit::{Circuit, Object};
use circuit_model::kinds::{Body, Fields};
use circuit_model::value::{Limits, OpensAbove};
use erc_model::part_circuit::PartCircuit;
use erc_model::part_data::{Figure, RequiredTo};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

impl Problems<'_> {
    /// Checks the circuit of `entry`, puts it there and fills in the facts that follow from it
    pub(in super::super) fn circuit(&mut self, found: Result<Found, String>, entry: &mut Entry) {
        let found = match found {
            Ok(found) => found,
            Err(message) => return self.add("circuit", message),
        };
        self.circuit_pins(&found.circuit, entry);
        for circuit in std::iter::once(&found.circuit).chain(found.nested.values()) {
            self.sources(circuit);
        }
        let circuit = match PartCircuit::new(found.circuit, found.nested) {
            Ok(circuit) => circuit.with_scripts(&|scripted| {
                circuit_script::table(self.origin, scripted, &circuit_script::Limits::default())
                    .map_err(|e| e.to_string())
            }),
            Err(e) => return self.add("circuit", e.to_string()),
        };
        let known: BTreeSet<&str> = circuit.parameters().collect();
        for (i, variant) in entry.variants.iter().enumerate() {
            for name in variant
                .values
                .keys()
                .filter(|n| !known.contains(n.as_str()))
            {
                self.add(
                    format!("variant[{i}].values.{name}"),
                    "no parameter of the circuit has this name",
                );
            }
        }
        for (key, message) in derive::fill(&circuit, entry.data_mut()) {
            self.add(key, message);
        }
        entry.data_mut().circuit = Some(Arc::new(circuit));
    }

    /// Every pin of the circuit is one the entry names
    fn circuit_pins(&mut self, circuit: &Circuit, entry: &Entry) {
        let known = pin_names(entry);
        for (object, _) in circuit.pins() {
            if !known.contains(object.name.as_str()) {
                self.add(
                    format!("circuit.pin.{}", object.name),
                    "the entry has no pin of this name: a `[[part.pin]]`, `[[part.required]]` or `pads` names it, or \
                     the circuit's `nodes` where it is inside the part",
                );
            }
        }
    }

    /// Every element says where it was read, and every value that names a page names one of a listed document
    fn sources(&mut self, circuit: &Circuit) {
        let mut nth: BTreeMap<String, usize> = BTreeMap::new();
        for object in &circuit.objects {
            let body = &object.body;
            if body.is_drawing() || matches!(body, Body::Node(_) | Body::Repeat(_)) {
                continue;
            }
            let at = nth.entry(body.word().to_owned()).or_default();
            let key = match object.name.as_str() {
                "" => format!("circuit.{}[{at}]", body.word()),
                name => format!("circuit.{}.{name}", body.word()),
            };
            *at += 1;
            let mut values = Values::default();
            body.clone().walk(&mut values);
            let has_page = |limits: &Limits| limits.doc.is_some();
            let is_covered = match body {
                // What a pin says beside its name are values, which name their page themselves
                Body::Pin(_) | Body::Parameter(_) => values.0.iter().all(|(_, v)| has_page(v)),
                _ => false,
            };
            if !is_covered {
                self.doc(&key, &object.doc);
            }
            for (name, value) in values.0 {
                self.value(&format!("{key}.{name}"), object, &value);
            }
        }
    }

    fn value(&mut self, key: &str, object: &Object, value: &Limits) {
        let is_given = value.min.or(value.typ).or(value.max).is_some();
        let doc = value.doc.as_ref().unwrap_or(&object.doc);
        if is_given {
            // The page of the object is checked with the object
            let figure = Figure {
                min: value.min,
                typ: value.typ,
                max: value.max,
                doc: doc.clone(),
            };
            self.figure(key, &figure);
        } else if value.doc.is_some() {
            self.doc(key, doc);
        }
    }
}

/// The names of pins that an entry uses anywhere
fn pin_names(entry: &Entry) -> BTreeSet<&str> {
    let data = entry.data();
    let named = data.pins.iter().flat_map(|p| &p.names);
    let required = data.required.iter().flat_map(|r| {
        let to = match &r.to {
            RequiredTo::Pin(pin) => Some(pin),
            RequiredTo::Ground | RequiredTo::Supply => None,
        };
        r.pins.iter().chain(to)
    });
    let variants = entry.variants.iter().filter_map(|v| v.pads.as_ref());
    let pads = data.pads.iter().chain(variants);
    named
        .chain(required)
        .chain(pads.flat_map(|p| p.names.values()))
        .map(String::as_str)
        .collect()
}

/// Collects the values of an object by the name of their field
#[derive(Default)]
struct Values(Vec<(&'static str, Limits)>);

impl Fields for Values {
    fn limits(&mut self, name: &'static str, v: &mut Option<Limits>) {
        self.0.extend(v.take().map(|v| (name, v)));
    }

    fn opens_above(&mut self, name: &'static str, v: &mut Option<OpensAbove>) {
        let Some(v) = v else { return };
        let doc = v.doc.take();
        let rows = v.table.iter_mut().map(|row| std::mem::take(&mut row.volts));
        for mut volts in v.volts.take().into_iter().chain(rows) {
            volts.doc = volts.doc.or_else(|| doc.clone());
            self.0.push((name, volts));
        }
    }
}
