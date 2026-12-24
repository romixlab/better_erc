//! A KiCad sheet file as a document.
//!
//! An operation reads the file, changes only the bytes it is about, and puts the new text in the file's place in one
//! step. A sheet KiCad has open, a write-protected file, or one that changes meanwhile, is left as it is.

use super::document::{Document, Refusal};
use super::history::STEPS_MAX;
use super::operation::{ItemId, Operation};
use erc_checks::project_file::Staged;
use erc_kicad::edit::{Edits, Node, Tree, items};
use erc_kicad::fields::PlaceError;
use erc_kicad::lock;
use erc_model::layout::mm_to_nm;
use erc_model::{Nm, Pt};
use std::fs::OpenOptions;
use std::ops::Range;
use std::path::{Path, PathBuf};

/// How many changes are remembered to take them back exactly; the oldest goes first. It is more than the undo list
/// holds, since a change taken back and followed by another is still among them.
const WRITTEN_MAX: usize = 2 * STEPS_MAX;

/// A `.kicad_sch` file.
///
/// It moves fields of symbols, one or several at once; every other operation is refused with its reason. Of a moved
/// field only the two numbers of its place are written: its angle, its justification and whether it is hidden stay.
/// Its symbol loses the `(fields_autoplaced yes)`, as in KiCad, which would place the field again.
///
/// The document remembers the symbols it changed. The inverse of an operation, applied to the same `KicadSheet`,
/// gives back their text byte for byte while nobody else changed them; else it moves the fields back and leaves the
/// flag out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KicadSheet {
    file: PathBuf,
    /// The root schematic of the design, whose lock KiCad holds for all its sheets
    root: PathBuf,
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

/// One field to move, and how far
struct FieldMove<'o> {
    symbol: &'o ItemId,
    field: &'o str,
    by: Pt,
}

/// A number of millimetres in the file
struct Length {
    span: Range<usize>,
    nm: i64,
}

impl Length {
    /// Writes it new, `by` nanometres further; one that stays keeps its text
    fn shift(&self, by: i64, edits: &mut Edits) -> Result<(), Refusal> {
        if by != 0 {
            let nm = self.nm.checked_add(by).ok_or(TOO_FAR)?;
            edits.replace(self.span.clone(), Nm(nm).to_string());
        }
        Ok(())
    }
}

/// A distance that no place can have
const TOO_FAR: Refusal = Refusal::Unsupported("moving a field that far");

impl KicadSheet {
    /// The document of a sheet file in the design with the root schematic `root`, which is `file` itself for the root
    /// sheet. The file is read when an operation is applied.
    pub fn new(file: impl Into<PathBuf>, root: impl Into<PathBuf>) -> KicadSheet {
        KicadSheet {
            file: file.into(),
            root: root.into(),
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

    fn edit(&self, error: PlaceError) -> Refusal {
        Refusal::Edit {
            file: self.file.clone(),
            error,
        }
    }

    /// Refuses when KiCad has the sheet open, by itself or with its design; the refusal names the locked file
    fn unlocked(&self) -> Result<(), Refusal> {
        match lock::sheet_held_now(&self.file, &self.root) {
            Some((file, lock)) => Err(Refusal::Locked {
                file,
                owner: lock.owner,
            }),
            None => Ok(()),
        }
    }

    /// Refuses when the file cannot be written: a rename over it needs the right to write only its directory
    fn writable(&self) -> Result<(), Refusal> {
        let open = OpenOptions::new().write(true).open(&self.file);
        open.map(drop).map_err(|error| self.io(error))
    }

    /// Puts `new` in the place of the file in one step, when the file still has the text `read`
    fn replace(&self, read: &str, new: &str) -> Result<(), Refusal> {
        self.writable()?;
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
        let sheet = Sheet::parse(&text).map_err(|error| self.edit(error))?;
        let mut inverses = Vec::new();
        for m in &moves {
            // Also what is not moved must be there
            sheet.place(m)?;
            inverses.push(Operation::MoveField {
                symbol: m.symbol.clone(),
                field: m.field.to_owned(),
                by: Pt::new(
                    m.by.x.checked_neg().ok_or(TOO_FAR)?,
                    m.by.y.checked_neg().ok_or(TOO_FAR)?,
                ),
            });
        }
        let inverse = match operation {
            Operation::Batch(_) => Operation::Batch(inverses),
            _ => inverses.remove(0),
        };
        let (taken_back, new) = match self.taken_back(operation, &sheet) {
            Some((i, new)) => (Some(i), new),
            None => {
                let new = sheet.moved(&moves)?.apply(&text);
                (None, new.map_err(|o| self.edit(PlaceError::Overlap(o.at)))?)
            }
        };
        if new == text {
            return Ok(inverse);
        }
        let changed = Sheet::parse(&new).map_err(|error| self.edit(error))?;
        let mut symbols: Vec<SymbolText> = Vec::new();
        for m in &moves {
            if symbols.iter().all(|s| s.id != *m.symbol) {
                let source = |sheet: &Sheet<'_>| {
                    let symbol = sheet.symbol(m.symbol)?;
                    Ok::<_, Refusal>(sheet.tree.source(symbol).to_owned())
                };
                symbols.push(SymbolText {
                    id: m.symbol.clone(),
                    before: source(&sheet)?,
                    after: source(&changed)?,
                });
            }
        }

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

/// The fields `operation` moves, each once with the sum of its moves; refused when it does anything else
fn collect<'o>(operation: &'o Operation, moves: &mut Vec<FieldMove<'o>>) -> Result<(), Refusal> {
    let what = match operation {
        Operation::MoveField { symbol, field, by } => {
            let known = moves
                .iter_mut()
                .find(|m| m.symbol == symbol && m.field == field);
            match known {
                Some(m) => {
                    m.by = Pt::new(
                        m.by.x.checked_add(by.x).ok_or(TOO_FAR)?,
                        m.by.y.checked_add(by.y).ok_or(TOO_FAR)?,
                    );
                }
                None => moves.push(FieldMove {
                    symbol,
                    field,
                    by: *by,
                }),
            }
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

    /// The two numbers of the place of the field that `m` moves
    fn place(&self, m: &FieldMove<'_>) -> Result<[Length; 2], Refusal> {
        let symbol = self.symbol(m.symbol)?;
        let tree = &self.tree;
        let at = tree
            .children(symbol, "property")
            .find(|p| tree.property_name(p).as_deref() == Some(m.field))
            .and_then(|p| tree.child(p, "at"));
        let place = at.and_then(|at| Some([self.length(at, 0)?, self.length(at, 1)?]));
        place.ok_or_else(|| Refusal::NoField {
            symbol: m.symbol.clone(),
            field: m.field.to_owned(),
        })
    }

    /// The n-th item after the head of `list`, when it is a number
    fn length(&self, list: &Node, n: usize) -> Option<Length> {
        let mm = self.tree.arg(list, n)?.parse::<f64>().ok()?;
        Some(Length {
            span: items(list).get(n + 1)?.span.clone(),
            nm: mm_to_nm(mm),
        })
    }

    /// The edits that move the fields, each of which is in `moves` once
    fn moved(&self, moves: &[FieldMove<'_>]) -> Result<Edits, Refusal> {
        let mut edits = Edits::new();
        let mut symbols: Vec<&ItemId> = Vec::new();
        for m in moves.iter().filter(|m| m.by != Pt::new(0, 0)) {
            let [x, y] = self.place(m)?;
            x.shift(m.by.x, &mut edits)?;
            y.shift(m.by.y, &mut edits)?;
            if !symbols.contains(&m.symbol) {
                symbols.push(m.symbol);
                if let Some(flag) = self.autoplaced(self.symbol(m.symbol)?) {
                    edits.replace(flag, "");
                }
            }
        }
        Ok(edits)
    }

    /// The bytes of the symbol's `(fields_autoplaced yes)`, with the line break or the space before it
    fn autoplaced(&self, symbol: &Node) -> Option<Range<usize>> {
        let pairs = items(symbol).windows(2);
        let mut flags = pairs.filter(|w| self.tree.head(&w[1]) == Some("fields_autoplaced"));
        flags.next().map(|w| w[0].span.end..w[1].span.end)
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
        let file = dir.join("a.kicad_sch");
        let sheet = KicadSheet::new(&file, &file);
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
