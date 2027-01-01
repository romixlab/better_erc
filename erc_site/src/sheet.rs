//! Edits of a demo's KiCad sheet: what a setting of a control changes, made in the text of the file as a person makes it
//! in the schematic editor. The result is a whole KiCad sheet again, which the checker reads like any other.

use crate::Error;
use erc_kicad::edit::{Edits, Node, Tree, items, quote};
use erc_model::geometry::{DrawnSymbol, SheetGeometry};
use erc_model::layout::Pt;
use erc_model::{ImportOptions, MemFiles};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// What one option of a control changes on the sheet
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct SheetEdit {
    /// The new Value field of parts, by reference. It counts for nothing where another option takes the part away.
    pub value: BTreeMap<String, String>,
    /// The new MPN field of parts, as `value`
    pub mpn: BTreeMap<String, String>,
    /// Parts that are not there, with the stubs of wire, labels and power symbols at their pins
    pub remove: Vec<String>,
    /// Parts with two pins that a wire takes the place of
    pub bridge: Vec<String>,
    /// Parts that are turned by 180 degrees where they are
    pub turn: Vec<String>,
    /// Nets of stubs that get another name
    pub net: Vec<NetEdit>,
}

/// The label or power symbol at a point, put in place of by another net
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NetEdit {
    /// Where the label or the power symbol sits, in millimetres, as KiCad's status bar shows it
    pub at: [f64; 2],
    /// The name of the net; empty for a no-connect flag
    pub to: String,
}

impl SheetEdit {
    /// Whether it leaves the sheet as it is
    pub fn is_empty(&self) -> bool {
        *self == SheetEdit::default()
    }
}

/// A sheet with its parts and their pins placed
pub struct Sheet<'t> {
    text: &'t str,
    tree: Tree<'t>,
    drawn: SheetGeometry,
}

/// A point of the file, millimetres as written, in the nanometres of the model
fn point(at: [f64; 2]) -> Pt {
    let nm = |mm: f64| (mm * 1e6).round() as i64;
    Pt {
        x: nm(at[0]),
        y: nm(at[1]),
    }
}

impl<'t> Sheet<'t> {
    /// Reads the sheet `file` with the text `text`
    ///
    /// # Errors
    /// The text is no KiCad schematic.
    pub fn read(file: &str, text: &'t str) -> Result<Sheet<'t>, Error> {
        let sexpr = |e: erc_kicad::sexpr::ParseError| Error::demo(file, format!("{e:?}"));
        let tree = Tree::parse(text).map_err(sexpr)?;
        let files = MemFiles::default().with(file, text);
        let imported = erc_kicad::project::read(&files, file, &ImportOptions::default())
            .map_err(|e| Error::demo(file, e))?;
        let drawn = imported
            .design
            .boards
            .into_iter()
            .find_map(|b| b.geometry)
            .and_then(|g| g.sheets.into_iter().next())
            .ok_or_else(|| Error::demo(file, "no drawing"))?;
        Ok(Sheet { text, tree, drawn })
    }

    fn top(&self) -> Result<&Node, Error> {
        self.tree
            .root("kicad_sch")
            .ok_or_else(|| Error::demo("sheet", "no (kicad_sch"))
    }

    /// The text of the sheet with the edits made
    ///
    /// # Errors
    /// An edit names a part or a point that the sheet does not have, or two edits change the same item.
    pub fn edited(&self, all: &[&SheetEdit]) -> Result<String, Error> {
        let top = self.top()?;
        let mut edits = Edits::new();
        let gone: BTreeSet<&String> = all
            .iter()
            .flat_map(|e| e.remove.iter().chain(&e.bridge))
            .collect();
        for edit in all {
            for (name, new) in [("Value", &edit.value), ("MPN", &edit.mpn)] {
                for (part, text) in new.iter().filter(|(p, _)| !gone.contains(p)) {
                    let symbol = self.symbol(top, part)?;
                    let field = self
                        .tree
                        .children(symbol, "property")
                        .filter(|p| self.tree.property_name(p).as_deref() == Some(name))
                        .find_map(|p| items(p).get(2));
                    let field = field.ok_or_else(|| Error::demo(part, format!("no {name}")))?;
                    edits.replace(field.span.clone(), quote(text));
                }
            }
            for part in edit.turn.iter().filter(|p| !gone.contains(p)) {
                let symbol = self.symbol(top, part)?;
                let angle = self.tree.child(symbol, "at").and_then(|a| items(a).get(3));
                let angle = angle.ok_or_else(|| Error::demo(part, "no rotation"))?;
                let now: f64 = self.number(angle)?;
                edits.replace(angle.span.clone(), format!("{}", (now + 180.0) % 360.0));
            }
            for part in &edit.remove {
                self.remove(top, part, &mut edits)?;
            }
            for part in &edit.bridge {
                let wire = self.wire_for(part)?;
                edits.replace(self.symbol(top, part)?.span.clone(), wire);
            }
            for net in &edit.net {
                self.rename(top, net, &mut edits)?;
            }
        }
        edits
            .apply(self.text)
            .map_err(|e| Error::demo("sheet", format!("two edits of one item: {e:?}")))
    }

    fn number(&self, n: &Node) -> Result<f64, Error> {
        let text = self.tree.source(n);
        text.parse()
            .map_err(|e| Error::demo("sheet", format!("{text}: {e}")))
    }

    fn symbol<'s>(&'s self, top: &'s Node, part: &str) -> Result<&'s Node, Error> {
        let drawn = self.drawn(part)?;
        self.tree
            .children(top, "symbol")
            .find(|s| {
                let id = self.tree.child(s, "uuid");
                id.and_then(|u| self.tree.arg(u, 0)).as_deref() == Some(drawn.uuid.as_str())
            })
            .ok_or_else(|| Error::demo(part, "its symbol is not in the file"))
    }

    fn drawn(&self, part: &str) -> Result<&DrawnSymbol, Error> {
        self.drawn
            .symbols
            .iter()
            .find(|s| !s.power && s.reference == part)
            .ok_or_else(|| Error::demo(part, "no such part on the sheet"))
    }

    /// The point `n` of a list of numbers such as `(at 1 2 0)` or `(xy 1 2)`
    fn at(&self, n: &Node) -> Option<Pt> {
        let [x, y] = [1, 2].map(|i| items(n).get(i).and_then(|v| self.number(v).ok()));
        Some(point([x?, y?]))
    }

    /// What names a net at a point: a label, a power symbol or a no-connect flag
    fn names_at<'s>(&'s self, top: &'s Node, at: Pt) -> Option<&'s Node> {
        items(top).iter().find(|n| {
            let names = match self.tree.head(n) {
                Some("label" | "global_label" | "no_connect") => true,
                Some("symbol") => self
                    .tree
                    .child(n, "lib_id")
                    .and_then(|l| self.tree.arg(l, 0))
                    .is_some_and(|l| l.starts_with("power:")),
                _ => false,
            };
            names && self.tree.child(n, "at").and_then(|a| self.at(a)) == Some(at)
        })
    }

    fn remove(&self, top: &Node, part: &str, edits: &mut Edits) -> Result<(), Error> {
        edits.replace(self.symbol(top, part)?.span.clone(), "");
        for pin in &self.drawn(part)?.pins {
            let mut end = pin.at;
            for wire in self.tree.children(top, "wire") {
                let ends = self.tree.child(wire, "pts").map_or(Vec::new(), |p| {
                    self.tree
                        .children(p, "xy")
                        .filter_map(|xy| self.at(xy))
                        .collect()
                });
                let other = match ends[..] {
                    [a, b] if a == pin.at => b,
                    [a, b] if b == pin.at => a,
                    _ => continue,
                };
                // Only a stub that ends at its own label goes with the part; other wires stay
                if self.names_at(top, other).is_some() {
                    edits.replace(wire.span.clone(), "");
                    end = other;
                }
            }
            if let Some(name) = self.names_at(top, end) {
                edits.replace(name.span.clone(), "");
            }
        }
        Ok(())
    }

    /// The wire from pin to pin that takes the place of a part
    fn wire_for(&self, part: &str) -> Result<String, Error> {
        let drawn = self.drawn(part)?;
        let [a, b] = &drawn.pins[..] else {
            return Err(Error::demo(part, "a wire takes the place of two pins only"));
        };
        let xy = |p: Pt| format!("(xy {} {})", p.x as f64 / 1e6, p.y as f64 / 1e6);
        Ok(format!(
            "(wire (pts {} {}) (stroke (width 0) (type default)) (uuid \"{}\"))",
            xy(a.at),
            xy(b.at),
            drawn.uuid
        ))
    }

    fn rename(&self, top: &Node, net: &NetEdit, edits: &mut Edits) -> Result<(), Error> {
        let [x, y] = net.at;
        let old = self
            .names_at(top, point(net.at))
            .ok_or_else(|| Error::demo("sheet", format!("no label or power symbol at {x}, {y}")))?;
        // Fixed for the place, so the same setting gives the same file
        let uuid = format!(
            "5173e000-0000-4000-8000-{:012x}",
            // Micrometres, 24 bits for each axis
            ((point(net.at).x as u64 / 1000) << 24) | (point(net.at).y as u64 / 1000)
        );
        let local = self
            .tree
            .children(top, "label")
            .any(|l| self.tree.arg(l, 0).as_deref() == Some(&net.to));
        let item = match (net.to.as_str(), local) {
            ("", _) => format!("(no_connect (at {x} {y}) (uuid \"{uuid}\"))"),
            (to, true) => format!(
                "(label {} (at {x} {y} 0) (effects (font (size 1.27 1.27))) (uuid \"{uuid}\"))",
                quote(to)
            ),
            (to, false) => format!(
                "(global_label {} (shape input) (at {x} {y} 0) (effects (font (size 1.27 1.27))) (uuid \"{uuid}\"))",
                quote(to)
            ),
        };
        edits.replace(old.span.clone(), item);
        Ok(())
    }
}
