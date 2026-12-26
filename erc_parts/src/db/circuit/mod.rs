//! The circuit of an entry (VIEW-15): `[part.circuit]` holds it in the text form, or `circuit = "NAME"` names a file
//! beside the part file. [`check`] refuses what the entry cannot vouch for, [`derive`] fills in the facts that follow
//! from the circuit, so that a fact is written once.

mod check;
mod derive;
#[cfg(test)]
mod tests;

use circuit_model::circuit::Circuit;
use circuit_model::kinds::Body;
use circuit_model::text::{TextError, read, read_each};
use std::collections::BTreeMap;
use toml::Value;

/// How the name of a circuit file ends: a circuit file, or its text form
const ENDINGS: [&str; 2] = [".circuit", ".circuit.toml"];

/// How deep nested parts may go
const NESTED_DEPTH_MAX: usize = 8;

/// Whether a file beside the part files holds circuits, which entries name, and no entries of its own
pub fn is_circuit_file(name: &str) -> bool {
    ENDINGS.iter().any(|ending| name.ends_with(ending))
}

/// The circuit of an entry with those its nested parts name, before it is checked
pub(super) struct Found {
    pub circuit: Circuit,
    pub nested: BTreeMap<String, Circuit>,
}

/// Where the entries of one part file have their circuits
pub(super) struct Source<'a, 't> {
    /// Those in the file itself, in the order of its `[[part]]` tables
    own: Result<Vec<Result<Option<Circuit>, TextError>>, TextError>,
    named: &'a dyn Fn(&str) -> Option<&'t str>,
}

impl<'a, 't> Source<'a, 't> {
    pub fn new(text: &str, named: &'a dyn Fn(&str) -> Option<&'t str>) -> Source<'a, 't> {
        Source {
            own: read_each(text),
            named,
        }
    }

    /// The circuit of the `nth` `[[part]]`, whose `circuit` key has this value
    ///
    /// # Errors
    ///
    /// What is wrong with the text, for the entry's report.
    pub fn of(&self, nth: usize, value: &Value) -> Result<Found, String> {
        if let Some(file) = value.as_str() {
            return self.in_file(file);
        }
        let own = self.own.as_ref().map_err(ToString::to_string)?;
        let circuit = match own.get(nth) {
            Some(Ok(Some(circuit))) => circuit.clone(),
            Some(Err(e)) => return Err(e.to_string()),
            Some(Ok(None)) | None => {
                return Err("neither a circuit nor the name of a circuit file".to_owned());
            }
        };
        let others = own.iter().filter_map(|c| c.as_ref().ok()?.as_ref());
        let nested = nested(&circuit, &others.collect::<Vec<_>>())?;
        Ok(Found { circuit, nested })
    }

    /// The first circuit of a file; the others are building blocks that it uses
    fn in_file(&self, file: &str) -> Result<Found, String> {
        if !is_circuit_file(file) || file.contains(['/', '\\']) {
            return Err(format!(
                "`{file}` is no circuit file beside this one: its name ends with {}",
                ENDINGS.join(" or ")
            ));
        }
        let text = (self.named)(file).ok_or_else(|| format!("there is no file `{file}`"))?;
        let library = read(text).map_err(|e| format!("{file}: {e}"))?.library;
        let Some(circuit) = library.circuits.first() else {
            return Err(format!("{file}: there is no circuit in it"));
        };
        let nested = nested(circuit, &library.circuits.iter().collect::<Vec<_>>())
            .map_err(|e| format!("{file}: {e}"))?;
        Ok(Found {
            circuit: circuit.clone(),
            nested,
        })
    }
}

/// The circuits that the nested parts of `circuit` name, and those that these name
fn nested(circuit: &Circuit, all: &[&Circuit]) -> Result<BTreeMap<String, Circuit>, String> {
    let mut out: BTreeMap<String, Circuit> = BTreeMap::new();
    let mut level = vec![circuit];
    for _ in 0..NESTED_DEPTH_MAX {
        let mut next = Vec::new();
        for name in level.iter().flat_map(|c| nested_names(c)) {
            if out.contains_key(name) {
                continue;
            }
            let found = all
                .iter()
                .find(|c| c.name == name && c.name != circuit.name);
            let Some(found) = found else {
                return Err(format!("no other circuit of the file is named `{name}`"));
            };
            out.insert(name.to_owned(), (*found).clone());
            next.push(*found);
        }
        if next.is_empty() {
            return without_loop(circuit, &out).map(|()| out);
        }
        level = next;
    }
    Err(format!("nested parts go deeper than {NESTED_DEPTH_MAX}"))
}

fn nested_names(circuit: &Circuit) -> impl Iterator<Item = &str> {
    circuit.objects.iter().filter_map(|o| match &o.body {
        Body::Part(part) if !part.circuit.is_empty() => Some(part.circuit.as_str()),
        _ => None,
    })
}

/// Refuses a circuit that is inside itself: following the names one level at a time has to end
fn without_loop(circuit: &Circuit, all: &BTreeMap<String, Circuit>) -> Result<(), String> {
    let mut level: Vec<&str> = nested_names(circuit).collect();
    for _ in 0..=all.len() {
        level.sort_unstable();
        level.dedup();
        level = level
            .iter()
            .filter_map(|name| all.get(*name))
            .flat_map(nested_names)
            .collect();
        if level.is_empty() {
            return Ok(());
        }
    }
    Err("a nested part has itself inside".to_owned())
}
