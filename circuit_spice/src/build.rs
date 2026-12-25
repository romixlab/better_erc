//! From the structure of a netlist to circuits.

use crate::controlled::name_frequency;
use crate::element::{Scope, element};
use crate::function::{Expander, Function};
use crate::limits::FUNCTION_PARTS_MAX;
use crate::lines::{Error, Line, Note, Notes, Place, ReadFile, Reader};
use crate::netlist::{ModelCard, Sub, shortened, structure};
use circuit_model::limits::OBJECTS_MAX;
use circuit_model::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The circuits of a netlist, and everything in it that they do not hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub library: Library,
    pub notes: Vec<Note>,
}

/// Reads the netlist `main` and the files it includes.
///
/// `read` gives the bytes of a file by its path below the folder, at most as many as asked for, or a reason. A path
/// with `..` or from the root never reaches it. A file named `.cir`, `.net`, `.sp` or `.spice` starts with a title line.
///
/// # Errors
///
/// A main file that does not read, one without circuits, and a netlist beyond [`crate::limits`].
pub fn import(main: &str, read: ReadFile<'_>) -> Result<Imported, Error> {
    let mut notes = Notes::default();
    let mut reader = Reader::new(read, &mut notes);
    reader.file(main, None, 0)?;
    let mut lines = std::mem::take(&mut reader.lines);
    let (stem, kind) = main.rsplit_once('.').unwrap_or((main, ""));
    let mut title = String::new();
    let is_deck = ["cir", "net", "sp", "spice"]
        .iter()
        .any(|k| k.eq_ignore_ascii_case(kind));
    if is_deck
        && lines
            .first()
            .is_some_and(|l| l.place.line == 1 && !l.text.starts_with('.'))
    {
        title = lines.remove(0).text;
    }
    let mut subs = structure(lines, &mut notes)?;
    if let Some(top) = subs.first_mut() {
        top.name = stem.rsplit('/').next().unwrap_or(stem).to_owned();
    }
    let mut library = Library::default();
    let mut objects = 0;
    let mut parts_left = FUNCTION_PARTS_MAX;
    for (i, sub) in subs.iter().enumerate() {
        if i == 0 && sub.elements.is_empty() {
            continue;
        }
        let place = sub.place.clone().unwrap_or(Place {
            file: main.into(),
            line: 1,
        });
        if library
            .circuits
            .iter()
            .any(|c| c.name.eq_ignore_ascii_case(&sub.name))
        {
            notes.add(
                &place,
                format!("a second subcircuit named {} is left out", sub.name),
            );
            continue;
        }
        let mut circuit = Assembly::new(&subs, i, &mut notes, &mut parts_left).circuit(&place);
        if i == 0 {
            circuit.title = std::mem::take(&mut title);
        }
        objects += circuit.objects.len();
        if objects > OBJECTS_MAX {
            return Err(Error::Limit(format!(
                "{main}: more than {OBJECTS_MAX} objects"
            )));
        }
        library.circuits.push(circuit);
    }
    if library.circuits.is_empty() {
        return Err(Error::Empty);
    }
    library.check().map_err(Error::Model)?;
    Ok(Imported {
        library,
        notes: notes.finish(main),
    })
}

/// Names that SPICE holds equal without regard to case, each in the spelling of its first use.
#[derive(Default)]
struct Spelling(HashMap<String, String>);

impl Spelling {
    fn of(&mut self, name: &str) -> String {
        self.0
            .entry(name.to_ascii_lowercase())
            .or_insert_with(|| name.to_owned())
            .clone()
    }

    fn known(&self, name: &str) -> Option<&String> {
        self.0.get(&name.to_ascii_lowercase())
    }
}

struct Assembly<'a> {
    subs: &'a [Sub],
    /// The subcircuit in hand and those around it, the nearest first; the last is what stands outside of all.
    around: Vec<usize>,
    notes: &'a mut Notes,
    functions: Expander<'a>,
    builder: Builder,
    nodes: Spelling,
    devices: Spelling,
    parameters: Spelling,
}

impl Scope for Assembly<'_> {
    fn model(&self, name: &str) -> Option<&ModelCard> {
        let mut models = self
            .around
            .iter()
            .filter_map(|i| self.subs.get(*i))
            .flat_map(|s| s.models.iter().rev());
        models.find(|m| m.name.eq_ignore_ascii_case(name))
    }

    fn subcircuit(&self, name: &str) -> Option<(&str, &[String])> {
        let found = self
            .subs
            .iter()
            .skip(1)
            .find(|s| s.name.eq_ignore_ascii_case(name))?;
        Some((&found.name, &found.pins))
    }
}

impl<'a> Assembly<'a> {
    fn new(
        subs: &'a [Sub],
        at: usize,
        notes: &'a mut Notes,
        parts_left: &'a mut usize,
    ) -> Assembly<'a> {
        let around: Vec<usize> =
            std::iter::successors(Some(at), |i| subs.get(*i).and_then(|s| s.within)).collect();
        let name = subs.get(at).map_or("", |s| &s.name);
        let functions = around.iter().filter_map(|i| subs.get(*i));
        let functions = Expander {
            functions: functions.flat_map(|s| &s.functions).collect(),
            left: parts_left,
        };
        Assembly {
            subs,
            functions,
            around,
            notes,
            builder: Builder::new(name),
            nodes: Spelling::default(),
            devices: Spelling::default(),
            parameters: Spelling::default(),
        }
    }

    fn circuit(mut self, place: &Place) -> Circuit {
        let subs = self.subs;
        let Some(sub) = self.around.first().and_then(|i| subs.get(*i)) else {
            return Circuit::default();
        };
        self.builder.circuit().remark = sub.remark.clone();
        for pin in &sub.pins {
            let name = self.nodes.of(pin);
            self.builder.pin(&name, &name);
        }
        self.add_parameters();
        let mut places: Vec<(ObjectId, Place)> = Vec::new();
        for line in &sub.elements {
            if let Some(id) = self.add_element(line) {
                places.push((id, line.place.clone()));
            }
        }
        self.spell(&places);
        if self.nodes.known("0").is_some() && place.line > 0 && !sub.pins.iter().any(|p| p == "0") {
            self.notes.add(
                place,
                format!(
                    "{} uses node 0, the ground of the whole netlist, inside",
                    sub.name
                ),
            );
        }
        let (mut circuit, _) = self.builder.finish();
        drop_lost(&mut circuit, &places, self.notes);
        circuit
    }

    /// The parameters of the subcircuit, and those from around it that its own parts use.
    fn add_parameters(&mut self) {
        let subs = self.subs;
        let mut all: BTreeMap<String, (&Place, &String, &Expr)> = BTreeMap::new();
        let mut order: Vec<String> = Vec::new();
        for i in &self.around {
            for (at, name, value) in subs.get(*i).into_iter().flat_map(|s| &s.parameters) {
                let key = name.to_ascii_lowercase();
                match all.get(&key) {
                    None => {
                        order.push(key.clone());
                        all.insert(key, (at, name, value));
                    }
                    Some(_) if self.around.first() == Some(i) => {
                        self.notes.add(
                            at,
                            format!("parameter {name} is set twice: the first value counts"),
                        );
                    }
                    Some(_) => {}
                }
            }
        }
        // Those of the subcircuit itself, and what their values and the elements need
        let own = self.around.first().and_then(|i| subs.get(*i));
        let mut needed: Vec<String> = own
            .into_iter()
            .flat_map(|s| &s.parameters)
            .map(|(_, n, _)| n.clone())
            .collect();
        for line in own.into_iter().flat_map(|s| &s.elements) {
            let words = line
                .text
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.');
            needed.extend(words.map(str::to_owned));
        }
        for m in self
            .around
            .iter()
            .filter_map(|i| subs.get(*i))
            .flat_map(|s| &s.models)
        {
            m.values.iter().for_each(|(_, v)| names_in(v, &mut needed));
        }
        let mut wanted: BTreeSet<String> = BTreeSet::new();
        let mut called: BTreeSet<String> = BTreeSet::new();
        while let Some(name) = needed.pop() {
            let key = name.to_ascii_lowercase();
            if let Some(f) = self.functions.of(&key)
                && called.insert(key.clone())
            {
                needed_by(f, &mut needed);
            }
            if let Some((_, _, value)) = all.get(&key)
                && wanted.insert(key)
            {
                names_in(value, &mut needed);
            }
        }
        for key in order.iter().filter(|k| wanted.contains(*k)) {
            if let Some((at, name, value)) = all.get(key) {
                let mut value = (*value).clone();
                if let Err(e) = self.functions.expand(&mut value) {
                    self.notes.add(at, format!("parameter {name}: {e}"));
                }
                let name = self.parameters.of(name);
                let value = Some(Limits::of(value).into());
                self.builder
                    .add(Object::new(Parameter { value }).named(name));
            }
        }
    }

    fn add_element(&mut self, line: &Line) -> Option<ObjectId> {
        let (name, rest) = line
            .text
            .split_once(char::is_whitespace)
            .unwrap_or((&line.text, ""));
        let kind = name.chars().next().unwrap_or(' ').to_ascii_lowercase();
        let made = match element(kind, rest, self) {
            Ok(e) => e,
            Err(e) => {
                self.notes.add(
                    &line.place,
                    format!("{name} is left out: {e}: {}", shortened(&line.text)),
                );
                return None;
            }
        };
        for n in made.notes {
            self.notes.add(&line.place, format!("{name}: {n}"));
        }
        if self.devices.known(name).is_some() {
            self.notes
                .add(&line.place, format!("a second element is named {name}"));
        }
        let mut body = made.body;
        let mut failed: BTreeSet<String> = BTreeSet::new();
        body.expressions(&mut |e| failed.extend(self.functions.expand(e).err()));
        for e in failed {
            self.notes.add(&line.place, format!("{name}: {e}"));
        }
        body.refs(&mut |target, r| {
            if let (Target::Terminal(_), Ref::Name(n)) = (target, &*r) {
                let name = self.nodes.of(n);
                *r = self.builder.node(&name);
            }
        });
        let mut object = Object::new(body).named(self.devices.of(name));
        object.remark = line.remark.clone();
        Some(self.builder.add(object))
    }

    /// Gives the names in expressions the spelling of what they mean, now that all is known.
    fn spell(&mut self, places: &[(ObjectId, Place)]) {
        let places: HashMap<ObjectId, &Place> = places.iter().map(|(id, p)| (*id, p)).collect();
        let mut fresh: Vec<String> = Vec::new();
        for o in &mut self.builder.circuit().objects {
            let place = places.get(&o.id);
            o.body.refs(&mut |target, r| {
                let Ref::Name(n) = &*r else { return };
                let of = if target == Target::Device {
                    &self.devices
                } else {
                    &self.nodes
                };
                match of.known(n) {
                    Some(known) => *r = Ref::Name(known.clone()),
                    None if target == Target::Device => {}
                    None => {
                        if let Some(p) = place {
                            self.notes
                                .add(p, format!("node {n} is only read: nothing joins it"));
                        }
                        let name = self.nodes.of(n);
                        fresh.push(name.clone());
                        *r = Ref::Name(name);
                    }
                }
            });
            let known = &self.parameters;
            o.body.expressions(&mut |e| {
                if let Expr::Parameter(p) = e
                    && let Some(k) = known.known(p)
                {
                    *p = k.clone();
                }
            });
            if let Body::LaplaceSource(l) = &mut o.body {
                name_frequency(&mut l.transfer);
            }
        }
        for name in fresh {
            self.builder.node(&name);
        }
    }
}

/// The names that the body of a function uses, without its arguments.
fn needed_by(f: &Function, out: &mut Vec<String>) {
    let mut names = Vec::new();
    names_in(&f.body, &mut names);
    names.retain(|n| !f.arguments.iter().any(|a| a.eq_ignore_ascii_case(n)));
    out.append(&mut names);
}

fn names_in(value: &Expr, out: &mut Vec<String>) {
    value.clone().each(&mut |e| {
        if let Expr::Parameter(p) | Expr::Call(p, _) = e {
            out.push(p.clone());
        }
    });
}

/// Leaves out what refers to a device that is not there.
fn drop_lost(circuit: &mut Circuit, places: &[(ObjectId, Place)], notes: &mut Notes) {
    let places: HashMap<ObjectId, &Place> = places.iter().map(|(id, p)| (*id, p)).collect();
    // One left out may be what another needs
    loop {
        let there: BTreeSet<ObjectId> = circuit.objects.iter().map(|o| o.id).collect();
        let before = circuit.objects.len();
        circuit.objects.retain_mut(|o| {
            let mut lost = None;
            o.body.refs(&mut |_, r| {
                if r.id().is_none_or(|id| !there.contains(&id)) {
                    lost = Some(match r {
                        Ref::Name(n) => n.clone(),
                        Ref::Id(id) => id.to_string(),
                    });
                }
            });
            if let (Some(lost), Some(place)) = (&lost, places.get(&o.id)) {
                notes.add(
                    place,
                    format!(
                        "{} is left out: it needs {lost}, which is not there",
                        o.name
                    ),
                );
            }
            lost.is_none()
        });
        if circuit.objects.len() == before {
            return;
        }
    }
}
