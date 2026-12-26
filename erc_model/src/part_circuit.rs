//! The inside of a part as a circuit (VIEW-15), as its entry of the part database holds it. A part file gives it in the
//! text form or names a file with it; `erc_parts::db` reads and checks it, so what is here refers to nothing that is
//! not there. The format: `docs/circuit-format.md`.

use crate::part_data::Figure;
use circuit_model::circuit::{Circuit, ModelError, Object};
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::{Body, Scripted};
use circuit_model::value::{Limits, Quantity};
use std::collections::BTreeMap;

/// The circuit inside a part
#[derive(Clone, Debug, PartialEq)]
pub struct PartCircuit {
    drawn: Circuit,
    flat: Circuit,
    nested: BTreeMap<String, Circuit>,
    scripts: BTreeMap<ObjectId, Result<ScriptTable, String>>,
    /// Those of the nested circuits, by the name of the circuit and the id in it
    nested_scripts: BTreeMap<(String, ObjectId), Result<ScriptTable, String>>,
}

/// The state of a pin that a script is asked about
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PinState {
    High,
    Low,
    /// Nothing says the level
    Unknown,
    /// The pin has its supply
    Powered,
    /// The pin has no supply
    Unpowered,
}

/// What a script says of two pins
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptAnswer {
    Closed,
    Open,
    Unknown,
}

/// What a script answers in every state of the pins it reads. It is worked out once, when the part file is read, so
/// that no analysis runs a script.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScriptTable {
    /// The names of the pins it reads
    pub pins: Vec<String>,
    /// The pins it tells of, two by two
    pub pairs: Vec<(String, String)>,
    pub rows: Vec<ScriptRow>,
}

/// One state of the pins
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptRow {
    /// In the order of [`ScriptTable::pins`]
    pub states: Vec<PinState>,
    /// In the order of [`ScriptTable::pairs`]
    pub answers: Vec<ScriptAnswer>,
}

impl PartCircuit {
    /// The circuit with the ones that its nested parts name.
    ///
    /// # Errors
    ///
    /// A repeat that cannot be written out ([`Circuit::unrolled`]).
    pub fn new(
        drawn: Circuit,
        nested: BTreeMap<String, Circuit>,
    ) -> Result<PartCircuit, ModelError> {
        Ok(PartCircuit {
            flat: drawn.unrolled()?,
            drawn,
            nested,
            scripts: BTreeMap::new(),
            nested_scripts: BTreeMap::new(),
        })
    }

    /// As its source gives it: channels that repeat are there once
    pub fn drawn(&self) -> &Circuit {
        &self.drawn
    }

    /// With every channel of a repeat written out: what a reduction works on
    pub fn flat(&self) -> &Circuit {
        &self.flat
    }

    /// The circuits that its nested parts name ([`circuit_model::kinds::Part::circuit`]), by name
    pub fn nested(&self) -> &BTreeMap<String, Circuit> {
        &self.nested
    }

    /// The circuit with what `run` gives for each `scripted` part of it: the table of its answers, or why there is none
    #[must_use]
    pub fn with_scripts(
        mut self,
        run: &dyn Fn(&Scripted) -> Result<ScriptTable, String>,
    ) -> PartCircuit {
        let scripted = self.flat.objects.iter().filter_map(|o| match &o.body {
            Body::Scripted(scripted) => Some((o.id, run(scripted))),
            _ => None,
        });
        self.scripts = scripted.collect();
        self.nested_scripts = BTreeMap::new();
        for (name, circuit) in &self.nested {
            // One whose repeats cannot be written out is not followed, so nobody asks for its scripts
            let Ok(circuit) = circuit.unrolled() else {
                continue;
            };
            for object in &circuit.objects {
                if let Body::Scripted(scripted) = &object.body {
                    let answers = run(scripted);
                    self.nested_scripts
                        .insert((name.clone(), object.id), answers);
                }
            }
        }
        self
    }

    /// What the script of a `scripted` part answers.
    ///
    /// # Errors
    ///
    /// Why there is no table.
    pub fn script(&self, object: ObjectId) -> Result<&ScriptTable, &str> {
        match self.scripts.get(&object) {
            Some(Ok(table)) => Ok(table),
            Some(Err(why)) => Err(why),
            None => Err("its script is not run"),
        }
    }

    /// The same for a `scripted` part in the nested circuit `name`. Two nested circuits can give one id to two objects.
    ///
    /// # Errors
    ///
    /// Why there is no table.
    pub fn nested_script(&self, name: &str, object: ObjectId) -> Result<&ScriptTable, &str> {
        match self.nested_scripts.get(&(name.to_owned(), object)) {
            Some(Ok(table)) => Ok(table),
            Some(Err(why)) => Err(why),
            None => Err("its script is not run"),
        }
    }

    /// The name of the node or device that a reference finds
    pub fn name_of<'a>(&'a self, r: &'a Ref) -> &'a str {
        match r {
            Ref::Name(name) => name,
            Ref::Id(id) => {
                let found = self.flat.object(*id).or_else(|| self.drawn.object(*id));
                found.map_or("", |o| o.name.as_str())
            }
        }
    }

    /// The names of the pins that join each node
    pub fn pins_by_node(&self) -> BTreeMap<ObjectId, Vec<&str>> {
        let mut out: BTreeMap<ObjectId, Vec<&str>> = BTreeMap::new();
        for (object, pin) in self.flat.pins() {
            if let Some(node) = pin.node.id() {
                out.entry(node).or_default().push(&object.name);
            }
        }
        out
    }

    /// A value of `object` as a figure, computed where it is an expression of the circuit's parameters; its document
    /// is the value's own or else the object's
    pub fn figure(&self, object: &Object, limits: &Limits) -> Option<Figure> {
        let computed = || limits.expr.as_ref()?.constant(&|name| self.parameter(name));
        let figure = Figure {
            min: limits.min,
            typ: limits.typ.or_else(computed),
            max: limits.max,
            doc: limits.doc.clone().unwrap_or_else(|| object.doc.clone()),
        };
        let is_given = figure.min.or(figure.typ).or(figure.max).is_some();
        is_given.then_some(figure)
    }

    fn parameter(&self, name: &str) -> Option<f64> {
        self.flat.objects.iter().find_map(|o| match &o.body {
            Body::Parameter(p) if o.name == name => p.value.as_ref()?.limits.typ,
            _ => None,
        })
    }

    /// The names of the parameters, which a variant may give values of its own
    pub fn parameters(&self) -> impl Iterator<Item = &str> {
        let objects = self.drawn.objects.iter();
        objects
            .filter(|o| matches!(o.body, Body::Parameter(_)))
            .map(|o| o.name.as_str())
    }

    /// The circuit with other values of its parameters, for a variant of the part
    #[must_use]
    pub fn with_values(&self, values: &BTreeMap<String, Figure>) -> PartCircuit {
        let mut out = self.clone();
        let objects = out.drawn.objects.iter_mut().chain(&mut out.flat.objects);
        for object in objects {
            if let (Body::Parameter(p), Some(value)) = (&mut object.body, values.get(&object.name))
            {
                p.value = Some(Quantity::from(Limits {
                    min: value.min,
                    typ: value.typ,
                    max: value.max,
                    doc: Some(value.doc.clone()),
                    ..Limits::default()
                }));
            }
        }
        out
    }
}
