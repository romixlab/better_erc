//! The parts of an IPC-2581 file: where each stands, the pins of its package, and what the bill of material says on it

use super::ReadError;
use super::features::Names;
use super::layers::Layers;
use super::plane::{self, P, Place};
use super::shape::{Form, Shapes};
use super::xml::Node;
use crate::notes::Notes;
use erc_model::layout::Side;
use std::collections::BTreeMap;

/// A part on the board
pub(super) struct Part<'d> {
    /// The designator; empty where the tool made the name up
    pub reference: &'d str,
    /// The name of its package in the file
    package: &'d str,
    /// The name of its package as the bill of material has it
    pub library_name: Option<&'d str>,
    pub place: Place,
    pub side: Side,
    /// `SMT`, `THMT`, `PRESSFIT`, ...
    pub mount: Option<&'d str>,
    pub value: Option<&'d str>,
    /// Name and text
    pub fields: Vec<(String, String)>,
    pub is_fitted: bool,
}

/// A pin of a package
pub(super) struct Pin<'d> {
    pub number: &'d str,
    pub name: Option<&'d str>,
    /// Where it is on the package
    pub at: P,
    pub is_through: bool,
    /// Holds the part and has no connection
    pub is_mechanical: bool,
}

/// The parts of the board and the packages they name
pub(super) struct Parts<'d> {
    pub all: Vec<Part<'d>>,
    by_id: BTreeMap<&'d str, usize>,
    packages: BTreeMap<&'d str, Vec<Pin<'d>>>,
}

/// What the bill of material says on one part
#[derive(Default)]
struct Entry<'d> {
    package: Option<&'d str>,
    value: Option<&'d str>,
    fields: Vec<(String, String)>,
    is_fitted: bool,
}

/// What names the value of a part, in the order of preference
const VALUES: [&str; 2] = ["VALUE", "COMP_VALUE"];

/// KiCad names a part without a designator and a pad without a number so
const KICAD_NO_PART: &str = "NOREF_";
const KICAD_NO_PIN: [&str; 2] = ["PAD", "NPTH"];

/// The number of a pad, empty where KiCad made the name up because it has none
pub(super) fn pad_number(number: &str, is_kicad: bool) -> &str {
    let made_up = KICAD_NO_PIN
        .iter()
        .filter_map(|p| number.strip_prefix(p))
        .any(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if is_kicad && made_up { "" } else { number }
}

impl<'d> Parts<'d> {
    pub fn get(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    /// The pins of a part's package
    pub fn pins(&self, part: usize) -> &[Pin<'d>] {
        let package = self.all[part].package;
        self.packages.get(package).map_or(&[], Vec::as_slice)
    }
}

/// What reading the parts needs
pub(super) struct Reader<'a, 'd> {
    pub root: Node<'d>,
    pub shapes: &'a Shapes<'d>,
    pub layers: &'a Layers<'d>,
    pub names: &'a Names<'d>,
    pub unit: f64,
    pub file: &'a str,
    pub is_kicad: bool,
}

impl<'d> Reader<'_, 'd> {
    pub fn read(&self, step: Node<'d>, notes: &mut Notes) -> Result<Parts<'d>, ReadError> {
        let mut entries = self.bill();
        let mut out = Parts {
            all: Vec::new(),
            by_id: BTreeMap::new(),
            packages: BTreeMap::new(),
        };
        for package in step.all("Package") {
            if let Some(name) = package.attr("name") {
                out.packages.insert(name, self.pins(package)?);
            }
        }
        for node in step.all("Component") {
            let Some(id) = node.attr("refDes").map(|n| self.names.clean(n)) else {
                let text = "parts without a designator are not read";
                notes.ignored(self.file, "Component", text);
                continue;
            };
            if out.by_id.contains_key(id) {
                notes.invalid(
                    self.file,
                    id,
                    "a second part of this designator is not read",
                );
                continue;
            }
            let entry = entries.remove(id);
            let Some(part) = self.part(node, id, entry, notes) else {
                notes.invalid(
                    self.file,
                    id,
                    "a part without a place or a side is not read",
                );
                continue;
            };
            out.by_id.insert(id, out.all.len());
            out.all.push(part);
        }
        Ok(out)
    }

    fn part(
        &self,
        node: Node<'d>,
        id: &'d str,
        entry: Option<Entry<'d>>,
        notes: &mut Notes,
    ) -> Option<Part<'d>> {
        node.child("Location")
            .and_then(|l| P::read(l, ["x", "y"], self.unit))?;
        let place = Place::read(node, self.unit);
        let layer = node.attr("layerRef").and_then(|n| self.layers.find(n));
        let side = match layer.and_then(|l| self.layers.all[l].side) {
            Some(side) => side,
            // A part inside the board shows its pads to the side it is turned to
            None if layer.is_some() && place.is_mirrored() => Side::Back,
            None if layer.is_some() => Side::Front,
            None => return None,
        };
        if side == Side::Back && !place.is_mirrored() {
            let text = "a part on the back is not mirrored in the file, so its rotation is as the file writes it";
            notes.ignored(self.file, id, text);
        }
        let entry = entry.unwrap_or(Entry {
            is_fitted: true,
            ..Entry::default()
        });
        let own = || {
            let all = node.all("NonstandardAttribute");
            all.filter(|a| {
                a.attr("name")
                    .is_some_and(|n| n.eq_ignore_ascii_case("VALUE"))
            })
            .find_map(|a| a.attr("value"))
        };
        let mut fields = entry.fields;
        // KiCad makes the name of a component from the footprint and the value
        if let Some(part) = node.attr("part").filter(|_| !self.is_kicad) {
            add_field(&mut fields, "Part", part);
        }
        let package = node.attr("packageRef");
        let is_made_up = self.is_kicad && id.starts_with(KICAD_NO_PART);
        Some(Part {
            reference: if is_made_up { "" } else { id },
            package: package.unwrap_or_default(),
            library_name: entry.package.or(package).map(|n| self.names.clean(n)),
            place,
            side,
            mount: node.attr("mountType"),
            value: entry.value.or_else(own),
            fields,
            is_fitted: entry.is_fitted,
        })
    }

    fn pins(&self, package: Node<'d>) -> Result<Vec<Pin<'d>>, ReadError> {
        // Zuken counts the pins from 0.0 and writes the number as the name
        let is_counted = package.all("Pin").all(|p| {
            p.attr("number").is_some_and(|n| n.ends_with(".0")) && p.attr("name").is_some()
        });
        let mut out = Vec::new();
        for pin in package.all("Pin") {
            let (number, name) = (pin.attr("number"), pin.attr("name"));
            let (number, name) = if is_counted {
                (name, None)
            } else {
                (number, name)
            };
            let Some(number) = number else {
                continue;
            };
            let place = Place::read(pin, self.unit);
            // An outline drawn around the origin of the package says itself where the pin is
            let at = match self.shapes.of(pin, self.unit)? {
                Some(drawing)
                    if matches!(drawing.form, Form::Drawn(_)) && place.at == P::default() =>
                {
                    drawing.middle(place).unwrap_or(place.at)
                }
                _ => place.at,
            };
            let is = |attr: &str, what: &str| pin.attr(attr) == Some(what);
            out.push(Pin {
                number,
                name: name.filter(|n| *n != number),
                at,
                is_through: is("type", "THRU"),
                is_mechanical: is("electricalType", "MECHANICAL"),
            });
        }
        Ok(out)
    }

    /// The bill of material by designator, with the part numbers of the approved vendors
    fn bill(&self) -> BTreeMap<&'d str, Entry<'d>> {
        let vendors = self.vendors();
        let mut out = BTreeMap::new();
        for item in self.root.all("Bom").flat_map(|b| b.all("BomItem")) {
            let stated: Vec<(&'d str, &'d str)> = item
                .all("Characteristics")
                .flat_map(|c| c.all("Textual"))
                .filter_map(|t| {
                    let name = t.attr("textualCharacteristicName")?;
                    Some((name, t.attr("textualCharacteristicValue")?))
                })
                .collect();
            let value = VALUES.iter().find_map(|v| {
                let of_name = |(name, _): &&(&str, &str)| name.eq_ignore_ascii_case(v);
                stated.iter().find(of_name).map(|(_, value)| *value)
            });
            let mut fields = Vec::new();
            for (name, text) in &stated {
                if !VALUES.iter().any(|v| name.eq_ignore_ascii_case(v)) {
                    add_field(&mut fields, name, text);
                }
            }
            let number = item.attr("OEMDesignNumberRef");
            let choices = number.and_then(|n| vendors.get(n));
            // A tool that writes the part number as a characteristic too has said it already
            let is_said = |c: &&Vec<(String, String)>| {
                c.iter()
                    .any(|(_, text)| stated.iter().any(|(_, s)| s == text))
            };
            for (name, text) in choices.filter(|c| !is_said(c)).into_iter().flatten() {
                add_field(&mut fields, name, text);
            }
            for part in item.all("RefDes") {
                let Some(id) = part.attr("name").map(|n| self.names.clean(n)) else {
                    continue;
                };
                // A part that several lists name goes by the first
                out.entry(id).or_insert_with(|| Entry {
                    package: part.attr("packageRef"),
                    value,
                    fields: fields.clone(),
                    is_fitted: part.attr("populate").is_none() || plane::is_true(part, "populate"),
                });
            }
        }
        out
    }

    /// The maker and the number of each choice for a part of the design, as fields
    fn vendors(&self) -> BTreeMap<&'d str, Vec<(String, String)>> {
        let firms: BTreeMap<&'d str, &'d str> = self
            .root
            .all("LogisticHeader")
            .flat_map(|h| h.all("Enterprise"))
            .filter_map(|e| Some((e.attr("id")?, e.attr("name").or(e.attr("code"))?)))
            .collect();
        let mut out = BTreeMap::new();
        for item in self.root.all("Avl").flat_map(|a| a.all("AvlItem")) {
            let Some(number) = item.attr("OEMDesignNumber") else {
                continue;
            };
            let mut choices: Vec<Node<'d>> = item.all("AvlVmpn").collect();
            // The chosen one first, the others as the file has them
            choices.sort_by_key(|c| !plane::is_true(*c, "chosen"));
            let mut fields = Vec::new();
            let mut count = 0;
            for choice in choices {
                let Some(mpn) = choice.all("AvlMpn").find_map(|m| m.attr("name")) else {
                    continue;
                };
                count += 1;
                fields.push((format!("Mpn{count}"), mpn.to_owned()));
                let firm = choice
                    .all("AvlVendor")
                    .find_map(|v| firms.get(v.attr("enterpriseRef")?));
                if let Some(firm) = firm {
                    fields.push((format!("Mfg{count}"), (*firm).to_owned()));
                }
            }
            out.insert(number, fields);
        }
        out
    }
}

/// Adds a field unless there is one of that name
fn add_field(fields: &mut Vec<(String, String)>, name: &str, text: &str) {
    let is_known = fields.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
    if !is_known && !name.eq_ignore_ascii_case("Reference") {
        fields.push((name.to_owned(), text.to_owned()));
    }
}
