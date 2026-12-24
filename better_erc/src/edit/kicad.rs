//! A KiCad sheet file as a document.
//!
//! An operation reads the file, changes only the bytes it is about, and puts the new text in the file's place in one
//! step. A file KiCad has open, or one that changes meanwhile, is left as it is.

use super::document::{Document, Refusal};
use super::history::STEPS_MAX;
use super::operation::{FieldSpot, ItemId, Operation};
use erc_checks::project_file::Staged;
use erc_kicad::edit::{Edits, Node, Tree, items};
use erc_kicad::fields::{FieldChange, FieldPlace, PlaceError, place_fields};
use erc_kicad::lock;
use erc_model::Pt;
use erc_model::geometry::HAlign;
use erc_model::layout::mm_to_nm;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// How many changes are remembered to take them back exactly; the oldest goes first. It is more than the undo list
/// holds, since a change taken back and followed by another is still among them.
const WRITTEN_MAX: usize = 2 * STEPS_MAX;

/// A `.kicad_sch` file.
///
/// It moves fields of symbols, one or several at once; every other operation is refused with its reason. A symbol
/// whose field is moved loses its `(fields_autoplaced yes)`, as in KiCad, which would place the field again.
///
/// A [`FieldSpot`] does not say all the file says of a field: its vertical justification, a turned text, the flag
/// above. So the document remembers the symbols it changed. The inverse of an operation, applied to the same
/// `KicadSheet`, gives back their text byte for byte while nobody else changed them; else it moves the fields to
/// where they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KicadSheet {
    file: PathBuf,
    /// What was done, the last one at the end
    written: Vec<Written>,
}

/// An operation that was done
#[derive(Clone, Debug, PartialEq, Eq)]
struct Written {
    /// What takes it back
    inverse: Operation,
    symbols: Vec<SymbolText>,
}

/// A changed symbol as the file had it and as it has it now
#[derive(Clone, Debug, PartialEq, Eq)]
struct SymbolText {
    id: ItemId,
    before: String,
    after: String,
}

/// One field to move, and where to
struct FieldMove<'o> {
    symbol: &'o ItemId,
    field: &'o str,
    to: FieldSpot,
}

/// A field to move as the file has it
struct Found<'t> {
    /// Where its symbol stands
    symbol_at: Pt,
    /// The text of its symbol
    source: &'t str,
    at: Pt,
    /// The justification as written, which is relative to the symbol
    justify: HAlign,
}

impl KicadSheet {
    /// The document of a file; it is read when an operation is applied
    pub fn new(file: impl Into<PathBuf>) -> KicadSheet {
        KicadSheet {
            file: file.into(),
            written: Vec::new(),
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    fn read(&self) -> Result<String, Refusal> {
        std::fs::read_to_string(&self.file).map_err(|error| self.io(error))
    }

    fn io(&self, error: std::io::Error) -> Refusal {
        Refusal::Io {
            file: self.file.clone(),
            error,
        }
    }

    fn refusal(&self, error: PlaceError) -> Refusal {
        match error {
            PlaceError::NoSymbol(id) => Refusal::NoItem(ItemId(id)),
            PlaceError::SharedUuid(id) => Refusal::SharedId(ItemId(id)),
            PlaceError::NoField { symbol, field } => Refusal::NoField {
                symbol: ItemId(symbol),
                field,
            },
            error => Refusal::Edit {
                file: self.file.clone(),
                error,
            },
        }
    }

    /// Refuses when KiCad has the file open, under this name or under the one a link leads to
    fn unlocked(&self) -> Result<(), Refusal> {
        let target = self.file.canonicalize().ok();
        let held = lock::held_now(&self.file).or_else(|| lock::held_now(target.as_deref()?));
        match held {
            Some(lock) => Err(Refusal::Locked {
                file: self.file.clone(),
                owner: lock.owner,
            }),
            None => Ok(()),
        }
    }

    /// Puts `new` in the place of the file in one step, when the file still has the text `read`
    fn replace(&self, read: &str, new: &str) -> Result<(), Refusal> {
        if new == read {
            return Ok(());
        }
        let staged = Staged::new(&self.file, new).map_err(|error| self.io(error))?;
        // The new text took a while to reach the disk
        self.unlocked()?;
        if self.read()? != read {
            return Err(Refusal::Changed {
                file: self.file.clone(),
            });
        }
        staged.commit().map_err(|error| self.io(error))
    }

    /// The remembered change that `operation` takes back, by its place in the list, and the file's text without it;
    /// `None` when there is none, or when a symbol of it was changed since
    fn taken_back(&self, operation: &Operation, sheet: &Sheet<'_>) -> Option<(usize, String)> {
        let same = self.written.iter().enumerate().rev();
        same.filter(|(_, w)| w.inverse == *operation)
            .find_map(|(i, w)| {
                let mut edits = Edits::new();
                for s in &w.symbols {
                    let node = sheet.symbol(&s.id).ok()?;
                    if sheet.tree.source(node) != s.after {
                        return None;
                    }
                    edits.replace(node.span.clone(), s.before.clone());
                }
                Some((i, edits.apply(sheet.tree.text()).ok()?))
            })
    }

    /// Where the fields are drawn now. The file's justification is relative to the symbol, so each alignment is
    /// written on trial: the one that gives the justification of the file is how the field is drawn.
    fn spots(
        &self,
        text: &str,
        moves: &[FieldMove<'_>],
        found: &[Found<'_>],
    ) -> Result<Vec<FieldSpot>, Refusal> {
        let mut drawn: Vec<Option<HAlign>> = vec![None; moves.len()];
        for halign in [HAlign::Left, HAlign::Center, HAlign::Right] {
            let stay = found.iter().map(|f| FieldSpot { at: f.at, halign });
            let trial = place_fields(text, &places(moves, found, stay))
                .map_err(|error| self.refusal(error))?;
            let sheet = Sheet::parse(&trial).map_err(|error| self.refusal(error))?;
            for ((m, f), drawn) in moves.iter().zip(found).zip(&mut drawn) {
                if sheet.find(m)?.justify == f.justify {
                    *drawn = Some(halign);
                }
            }
        }
        let spots = found.iter().zip(drawn).map(|(f, halign)| FieldSpot {
            at: f.at,
            halign: halign.expect("each justification is how one alignment is written"),
        });
        Ok(spots.collect())
    }
}

impl Document for KicadSheet {
    fn apply(&mut self, operation: &Operation) -> Result<Operation, Refusal> {
        let mut moves = Vec::new();
        collect(operation, &mut moves)?;
        if moves.is_empty() {
            return Ok(Operation::Batch(Vec::new()));
        }
        self.unlocked()?;
        let text = self.read()?;
        let sheet = Sheet::parse(&text).map_err(|error| self.refusal(error))?;
        let found = moves
            .iter()
            .map(|m| sheet.find(m))
            .collect::<Result<Vec<_>, _>>()?;
        let spots = self.spots(&text, &moves, &found)?;
        let (taken_back, new) = match self.taken_back(operation, &sheet) {
            Some((i, new)) => (Some(i), new),
            None => {
                let to = moves.iter().map(|m| m.to);
                let new = place_fields(&text, &places(&moves, &found, to));
                (None, new.map_err(|error| self.refusal(error))?)
            }
        };
        let changed = Sheet::parse(&new).map_err(|error| self.refusal(error))?;
        let mut symbols: Vec<SymbolText> = Vec::new();
        for (m, f) in moves.iter().zip(&found) {
            if symbols.iter().all(|s| s.id != *m.symbol) {
                symbols.push(SymbolText {
                    id: m.symbol.clone(),
                    before: f.source.to_owned(),
                    after: changed.find(m)?.source.to_owned(),
                });
            }
        }
        let mut back = moves.iter().zip(spots).map(|(m, to)| Operation::MoveField {
            symbol: m.symbol.clone(),
            field: m.field.to_owned(),
            to,
        });
        let inverse = match operation {
            Operation::Batch(_) => Operation::Batch(back.collect()),
            _ => back.next().expect("a single move has one field"),
        };

        self.replace(&text, &new)?;
        if let Some(i) = taken_back {
            self.written.remove(i);
        }
        if self.written.len() == WRITTEN_MAX {
            self.written.remove(0);
        }
        self.written.push(Written {
            inverse: inverse.clone(),
            symbols,
        });
        Ok(inverse)
    }
}

/// The fields `operation` moves, each once with its last place; refused when it does anything else
fn collect<'o>(operation: &'o Operation, moves: &mut Vec<FieldMove<'o>>) -> Result<(), Refusal> {
    let what = match operation {
        Operation::MoveField { symbol, field, to } => {
            moves.retain(|m| m.symbol != symbol || m.field != field);
            moves.push(FieldMove {
                symbol,
                field,
                to: *to,
            });
            return Ok(());
        }
        Operation::Batch(all) => return all.iter().try_for_each(|o| collect(o, moves)),
        Operation::Move { .. } => "moving items",
        Operation::SetField { .. } => "writing a field",
        Operation::Add(_) => "adding items",
        Operation::Remove(_) | Operation::PutBack(_) => "deleting items",
    };
    Err(Refusal::Unsupported(what))
}

/// The moves as [`place_fields`] takes them, each field to its place of `to`
fn places(
    moves: &[FieldMove<'_>],
    found: &[Found<'_>],
    to: impl Iterator<Item = FieldSpot>,
) -> Vec<FieldPlace> {
    let fields = moves.iter().zip(found).zip(to);
    let places = fields.map(|((m, f), to)| FieldPlace {
        symbol: m.symbol.0.clone(),
        symbol_at: f.symbol_at,
        field: m.field.to_owned(),
        change: FieldChange::Move {
            at: to.at,
            halign: to.halign,
        },
    });
    places.collect()
}

/// A parsed sheet file
struct Sheet<'t> {
    tree: Tree<'t>,
}

impl<'t> Sheet<'t> {
    fn parse(text: &'t str) -> Result<Sheet<'t>, PlaceError> {
        let tree = Tree::parse(text).map_err(PlaceError::Parse)?;
        match tree.root("kicad_sch") {
            Some(_) => Ok(Sheet { tree }),
            None => Err(PlaceError::NotSchematic),
        }
    }

    /// The placed symbol with this UUID, which no other item of the sheet has
    fn symbol(&self, id: &ItemId) -> Result<&Node, Refusal> {
        let all = self.tree.root("kicad_sch").map_or(&[][..], items);
        let mut same = all.iter().filter(|n| {
            let uuid = self.tree.child(n, "uuid").and_then(|u| self.tree.arg(u, 0));
            uuid.as_deref() == Some(id.0.as_str())
        });
        let item = same.next().ok_or_else(|| Refusal::NoItem(id.clone()))?;
        if same.next().is_some() {
            return Err(Refusal::SharedId(id.clone()));
        }
        match self.tree.head(item) {
            Some("symbol") => Ok(item),
            _ => Err(Refusal::Unsupported(
                "moving a field of an item other than a symbol",
            )),
        }
    }

    /// The field that `m` moves
    fn find(&self, m: &FieldMove<'_>) -> Result<Found<'t>, Refusal> {
        let symbol = self.symbol(m.symbol)?;
        let no_field = || Refusal::NoField {
            symbol: m.symbol.clone(),
            field: m.field.to_owned(),
        };
        let tree = &self.tree;
        let field = tree
            .children(symbol, "property")
            .find(|p| tree.arg(p, 0).as_deref() == Some(m.field))
            .ok_or_else(no_field)?;
        let at = tree.child(field, "at").ok_or_else(no_field)?;
        let effects = tree.child(field, "effects").ok_or_else(no_field)?;
        let symbol_at = tree.child(symbol, "at");
        // As place_fields reads it, which finds the symbol by it
        let nm = |i| symbol_at.and_then(|a| self.length(a, i)).unwrap_or(0);
        Ok(Found {
            symbol_at: Pt::new(nm(0), nm(1)),
            source: tree.source(symbol),
            at: Pt::new(
                self.length(at, 0).ok_or_else(no_field)?,
                self.length(at, 1).ok_or_else(no_field)?,
            ),
            justify: self.justify(effects),
        })
    }

    /// The n-th item after the head of `list`, a number of millimetres, in nanometres
    fn length(&self, list: &Node, n: usize) -> Option<i64> {
        Some(mm_to_nm(self.tree.arg(list, n)?.parse::<f64>().ok()?))
    }

    /// The horizontal justification in the effects of a text; the file has no word for a centred one
    fn justify(&self, effects: &Node) -> HAlign {
        let words = self.tree.child(effects, "justify").map_or(&[][..], items);
        let word = |w: &str| {
            let mut values = words.iter().filter_map(|n| self.tree.value(n));
            values.any(|v: Cow<'_, str>| v == w)
        };
        if word("left") {
            HAlign::Left
        } else if word("right") {
            HAlign::Right
        } else {
            HAlign::Center
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another program writes the file between the read and the replace
    #[test]
    fn a_file_changed_since_it_was_read_is_not_overwritten() {
        let name = format!("berc-edit-kicad-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let sheet = KicadSheet::new(dir.join("a.kicad_sch"));
        std::fs::write(sheet.file(), "theirs").unwrap();

        let refused = sheet.replace("read", "new");
        let text = std::fs::read_to_string(sheet.file()).unwrap();
        let files = std::fs::read_dir(&dir).unwrap().count();
        sheet.replace("theirs", "new").unwrap();
        let replaced = std::fs::read_to_string(sheet.file()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            matches!(refused, Err(Refusal::Changed { .. })),
            "{refused:?}"
        );
        assert_eq!((text.as_str(), files), ("theirs", 1));
        assert_eq!(replaced, "new");
    }
}
