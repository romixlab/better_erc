//! [`Drawn`]: one drawn thing of a sheet by a name of its own, for all that no part, pin, net or sheet stands for: this
//! segment of a wire, this label, this text.
//!
//! An [`ItemRef`](super::ItemRef) holds it as [`Item::Drawn`](super::Item::Drawn), so it can be selected, saved and
//! given to the agent like a part. Its text form is `drawn:SHEET:KIND:KEY` after the board:
//!
//! | Key | Of | Text form |
//! |---|---|---|
//! | the UUID the file gives it | most things | `fixture:b/drawn:/MCU/:wire:3f2a9c10-...` |
//! | its owner's UUID and its name there | a field, a sheet pin | `fixture:b/drawn:/MCU/:field:91b0...Value` with a `.` between |
//! | its place in nanometres | a junction, a no-connect flag, anything without a UUID | `fixture:b/drawn:/MCU/:junction:@127000000,88900000` |
//! | none | the title block | `fixture:b/drawn:/MCU/:title:` |
//!
//! To go between a name and the thing in the sheet's geometry: [`DrawnAt::all`], [`DrawnAt::name`], [`Drawn::find`].

use super::item::{ItemRefError, escaped, unescaped};
use erc_model::Pt;
use erc_model::geometry::{DrawnTextBox, DrawnWire, SheetGeometry};
use std::fmt;

/// A drawn thing of a sheet: what kind it is, and which of them
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Drawn {
    pub kind: DrawnKind,
    pub key: DrawnKey,
}

/// The kinds of drawn things that have a name of their own
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DrawnKind {
    /// One segment of a wire
    Wire,
    /// One segment of a bus
    Bus,
    BusEntry,
    Junction,
    NoConnect,
    /// A local, global or hierarchical label, or a directive
    Label,
    /// A power symbol
    Power,
    /// A pin of a sheet symbol
    SheetPin,
    /// A field of a part's symbol
    Field,
    /// A field of a sheet symbol
    SheetField,
    /// Free text
    Text,
    TextBox,
    /// One cell of a table
    Cell,
    /// A line or a shape that means nothing electrical
    Graphic,
    /// The title block of the sheet
    Title,
}

impl DrawnKind {
    pub const ALL: [DrawnKind; 15] = [
        DrawnKind::Wire,
        DrawnKind::Bus,
        DrawnKind::BusEntry,
        DrawnKind::Junction,
        DrawnKind::NoConnect,
        DrawnKind::Label,
        DrawnKind::Power,
        DrawnKind::SheetPin,
        DrawnKind::Field,
        DrawnKind::SheetField,
        DrawnKind::Text,
        DrawnKind::TextBox,
        DrawnKind::Cell,
        DrawnKind::Graphic,
        DrawnKind::Title,
    ];

    /// The word in the text form
    pub fn id(self) -> &'static str {
        match self {
            DrawnKind::Wire => "wire",
            DrawnKind::Bus => "bus",
            DrawnKind::BusEntry => "bus-entry",
            DrawnKind::Junction => "junction",
            DrawnKind::NoConnect => "no-connect",
            DrawnKind::Label => "label",
            DrawnKind::Power => "power",
            DrawnKind::SheetPin => "sheet-pin",
            DrawnKind::Field => "field",
            DrawnKind::SheetField => "sheet-field",
            DrawnKind::Text => "text",
            DrawnKind::TextBox => "text-box",
            DrawnKind::Cell => "cell",
            DrawnKind::Graphic => "graphic",
            DrawnKind::Title => "title",
        }
    }

    /// What a person calls it
    pub fn title(self) -> &'static str {
        match self {
            DrawnKind::BusEntry => "bus entry",
            DrawnKind::NoConnect => "no-connect flag",
            DrawnKind::Power => "power symbol",
            DrawnKind::SheetPin => "sheet pin",
            DrawnKind::SheetField => "sheet field",
            DrawnKind::TextBox => "text box",
            DrawnKind::Cell => "table cell",
            DrawnKind::Title => "title block",
            _ => self.id(),
        }
    }
}

/// Which of the drawn things of a kind on a sheet
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DrawnKey {
    /// The UUID in the file, never empty
    Uuid(String),
    /// By the UUID of the symbol or sheet symbol it belongs to, never empty, and its name there
    Of { owner: String, name: String },
    /// By its place, nanometres: where the file gives no UUID. It is another thing once it moved.
    Place { x: i64, y: i64 },
    /// There is one on the sheet
    Only,
}

impl DrawnKey {
    fn place(at: Pt) -> DrawnKey {
        DrawnKey::Place { x: at.x, y: at.y }
    }

    fn uuid(uuid: &str, at: Pt) -> DrawnKey {
        match uuid {
            "" => DrawnKey::place(at),
            uuid => DrawnKey::Uuid(uuid.to_owned()),
        }
    }

    fn of(owner: &str, name: &str, at: Pt) -> DrawnKey {
        match owner {
            "" => DrawnKey::place(at),
            owner => DrawnKey::Of {
                owner: owner.to_owned(),
                name: name.to_owned(),
            },
        }
    }

    fn parse(text: &str) -> Result<DrawnKey, ItemRefError> {
        let wrong = || ItemRefError::Drawn(text.to_owned());
        if text.is_empty() {
            return Ok(DrawnKey::Only);
        }
        if let Some(place) = text.strip_prefix('@') {
            let (x, y) = place.split_once(',').ok_or_else(wrong)?;
            let (x, y) = x.parse().ok().zip(y.parse().ok()).ok_or_else(wrong)?;
            return Ok(DrawnKey::Place { x, y });
        }
        match text.split_once('.') {
            Some(("", _)) => Err(wrong()),
            Some((owner, name)) => Ok(DrawnKey::Of {
                owner: unescaped(owner)?,
                name: unescaped(name)?,
            }),
            None => Ok(DrawnKey::Uuid(unescaped(text)?)),
        }
    }
}

impl fmt::Display for DrawnKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DrawnKey::Uuid(uuid) => write!(f, "{}", escaped(uuid, &['.', '@'])),
            DrawnKey::Of { owner, name } => {
                write!(f, "{}.{}", escaped(owner, &['.', '@']), escaped(name, &[]))
            }
            DrawnKey::Place { x, y } => write!(f, "@{x},{y}"),
            DrawnKey::Only => Ok(()),
        }
    }
}

impl fmt::Display for Drawn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.kind.id(), self.key)
    }
}

impl Drawn {
    pub(super) fn parse(text: &str) -> Result<Drawn, ItemRefError> {
        let wrong = || ItemRefError::Drawn(text.to_owned());
        let (kind, key) = text.split_once(':').ok_or_else(wrong)?;
        let mut kinds = DrawnKind::ALL.into_iter();
        Ok(Drawn {
            kind: kinds.find(|k| k.id() == kind).ok_or_else(wrong)?,
            key: DrawnKey::parse(key)?,
        })
    }

    /// Where it is in the geometry of its sheet, the first of that name; `None` when the sheet has it no more
    pub fn find(&self, sheet: &SheetGeometry) -> Option<DrawnAt> {
        let mut all = DrawnAt::all(sheet).into_iter();
        all.find(|at| at.kind() == self.kind && at.name(sheet) == *self)
    }
}

/// Where a drawn thing is in a [`SheetGeometry`]: places in its lists
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DrawnAt {
    Wire(usize),
    Bus(usize),
    BusEntry(usize),
    Junction(usize),
    NoConnect(usize),
    Label(usize),
    /// In `symbols`
    Power(usize),
    SheetPin {
        sheet: usize,
        pin: usize,
    },
    Field {
        symbol: usize,
        field: usize,
    },
    SheetField {
        sheet: usize,
        field: usize,
    },
    Text(usize),
    TextBox(usize),
    Cell {
        table: usize,
        cell: usize,
    },
    Graphic(usize),
    Title,
}

impl DrawnAt {
    /// Everything of a sheet that has a name of its own, also hidden fields
    pub fn all(sheet: &SheetGeometry) -> Vec<DrawnAt> {
        let mut out = Vec::new();
        out.extend((0..sheet.wires.len()).map(DrawnAt::Wire));
        out.extend((0..sheet.buses.len()).map(DrawnAt::Bus));
        out.extend((0..sheet.bus_entries.len()).map(DrawnAt::BusEntry));
        out.extend((0..sheet.junctions.len()).map(DrawnAt::Junction));
        out.extend((0..sheet.no_connects.len()).map(DrawnAt::NoConnect));
        out.extend((0..sheet.labels.len()).map(DrawnAt::Label));
        for (symbol, s) in sheet.symbols.iter().enumerate() {
            if s.power {
                out.push(DrawnAt::Power(symbol));
            } else {
                out.extend((0..s.fields.len()).map(|field| DrawnAt::Field { symbol, field }));
            }
        }
        for (sheet, s) in sheet.sheets.iter().enumerate() {
            out.extend((0..s.pins.len()).map(|pin| DrawnAt::SheetPin { sheet, pin }));
            out.extend((0..s.fields.len()).map(|field| DrawnAt::SheetField { sheet, field }));
        }
        out.extend((0..sheet.texts.len()).map(DrawnAt::Text));
        out.extend((0..sheet.text_boxes.len()).map(DrawnAt::TextBox));
        for (table, t) in sheet.tables.iter().enumerate() {
            out.extend((0..t.cells.len()).map(|cell| DrawnAt::Cell { table, cell }));
        }
        out.extend((0..sheet.graphics.len()).map(DrawnAt::Graphic));
        out.push(DrawnAt::Title);
        out
    }

    pub fn kind(self) -> DrawnKind {
        match self {
            DrawnAt::Wire(_) => DrawnKind::Wire,
            DrawnAt::Bus(_) => DrawnKind::Bus,
            DrawnAt::BusEntry(_) => DrawnKind::BusEntry,
            DrawnAt::Junction(_) => DrawnKind::Junction,
            DrawnAt::NoConnect(_) => DrawnKind::NoConnect,
            DrawnAt::Label(_) => DrawnKind::Label,
            DrawnAt::Power(_) => DrawnKind::Power,
            DrawnAt::SheetPin { .. } => DrawnKind::SheetPin,
            DrawnAt::Field { .. } => DrawnKind::Field,
            DrawnAt::SheetField { .. } => DrawnKind::SheetField,
            DrawnAt::Text(_) => DrawnKind::Text,
            DrawnAt::TextBox(_) => DrawnKind::TextBox,
            DrawnAt::Cell { .. } => DrawnKind::Cell,
            DrawnAt::Graphic(_) => DrawnKind::Graphic,
            DrawnAt::Title => DrawnKind::Title,
        }
    }

    /// The name of the thing at this place of `sheet`
    ///
    /// # Panics
    ///
    /// The place is not one of `sheet`.
    pub fn name(self, sheet: &SheetGeometry) -> Drawn {
        let wire = |w: &DrawnWire| DrawnKey::uuid(&w.uuid, w.a);
        let boxed = |b: &DrawnTextBox| DrawnKey::uuid(&b.uuid, b.rect.min);
        let key = match self {
            DrawnAt::Wire(i) => wire(&sheet.wires[i]),
            DrawnAt::Bus(i) => wire(&sheet.buses[i]),
            DrawnAt::BusEntry(i) => wire(&sheet.bus_entries[i]),
            DrawnAt::Junction(i) => DrawnKey::place(sheet.junctions[i]),
            DrawnAt::NoConnect(i) => DrawnKey::place(sheet.no_connects[i]),
            DrawnAt::Label(i) => DrawnKey::uuid(&sheet.labels[i].uuid, sheet.labels[i].at),
            DrawnAt::Power(i) => DrawnKey::uuid(&sheet.symbols[i].uuid, sheet.symbols[i].at),
            DrawnAt::SheetPin { sheet: of, pin } => {
                let owner = &sheet.sheets[of];
                let pin = &owner.pins[pin];
                DrawnKey::of(&owner.uuid, &pin.name, pin.at)
            }
            DrawnAt::Field { symbol, field } => {
                let owner = &sheet.symbols[symbol];
                let field = &owner.fields[field];
                DrawnKey::of(&owner.uuid, &field.name, field.text.bbox.min)
            }
            DrawnAt::SheetField { sheet: of, field } => {
                let owner = &sheet.sheets[of];
                let field = &owner.fields[field];
                DrawnKey::of(&owner.uuid, &field.name, field.text.bbox.min)
            }
            DrawnAt::Text(i) => DrawnKey::uuid(&sheet.texts[i].uuid, sheet.texts[i].text.bbox.min),
            DrawnAt::TextBox(i) => boxed(&sheet.text_boxes[i]),
            DrawnAt::Cell { table, cell } => boxed(&sheet.tables[table].cells[cell]),
            DrawnAt::Graphic(i) => {
                DrawnKey::uuid(&sheet.graphics[i].uuid, sheet.graphics[i].bbox.min)
            }
            DrawnAt::Title => DrawnKey::Only,
        };
        Drawn {
            kind: self.kind(),
            key,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_comes_back() {
        let names = ["a.b:c/d", "100%", "@1,2", "R~2", "a\nb", "µ Ω", "3f2a-9c"];
        let keys = names.into_iter().flat_map(|name| {
            let of = |name: &str| DrawnKey::Of {
                owner: "u.1".into(),
                name: name.into(),
            };
            [DrawnKey::Uuid(name.into()), of(name), of("")]
        });
        let place = DrawnKey::Place {
            x: -1,
            y: 88_900_000,
        };
        for key in keys.chain([place, DrawnKey::Only]) {
            for kind in DrawnKind::ALL {
                let key = key.clone();
                let drawn = Drawn { kind, key };
                assert_eq!(Drawn::parse(&drawn.to_string()), Ok(drawn));
            }
        }
    }

    #[test]
    fn wrong_texts() {
        for text in ["wire", "part:1", "wire:@1", "wire:@a,b", "field:.Value"] {
            let wrong = Drawn::parse(text);
            assert!(matches!(wrong, Err(ItemRefError::Drawn(_))), "{text}");
        }
    }
}
