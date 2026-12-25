//! What a sheet is: its page, its file, its title block and what is on it.

use crate::workspace::ItemRef;
use crate::workspace::query::sheets::{drawing_of, page_of, parts_on};
use crate::workspace::query::{Named, Selected, Selection};
use erc_model::bus::Bus;
use erc_model::geometry::TitleBlock;
use erc_model::{Board, BoardId, LabelKind, PartId, SheetId, Subject, natural_cmp};
use std::collections::BTreeSet;

/// What is known of a sheet of the design
#[derive(Clone, Debug, PartialEq)]
pub struct SheetFacts {
    pub sheet: Named,
    /// `None` for a source without drawings
    pub page: Option<PageFacts>,
    /// The sheet file, relative to the project directory
    pub file: String,
    /// The path KiCad shows (`/MCU/`)
    pub path: String,
    /// The sheet it is in
    pub parent: Option<Named>,
    pub children: Vec<Named>,
    /// The parts with a unit on it
    pub parts: Vec<Named>,
    /// The pins of its symbol
    pub pins: Vec<SheetPinFacts>,
    /// The other places of its file in the design
    pub same_file: Vec<Named>,
}

/// The page and the title block of a sheet
#[derive(Clone, Debug, PartialEq)]
pub struct PageFacts {
    /// The page number shown in KiCad; empty for a sheet without one
    pub number: String,
    pub count: usize,
    pub paper: String,
    pub title_block: TitleBlock,
}

/// A pin of a sheet symbol with the nets on its two sides
#[derive(Clone, Debug, PartialEq)]
pub struct SheetPinFacts {
    pub name: String,
    /// It carries a bus, which has no net of its own
    pub is_bus: bool,
    /// `input`, `output`, `bidirectional`, `tri_state`, `passive`
    pub shape: Option<String>,
    /// The sheet inside
    pub child: Named,
    /// The net it is on in the sheet that shows it
    pub outside: Option<Named>,
    /// The net of the hierarchical label of its name in the sheet inside; `Err` when that has no such label
    pub inside: Result<Option<Named>, String>,
}

impl PageFacts {
    /// Those of a sheet; `None` for one without a drawing
    pub(super) fn of(b: &Board, id: SheetId) -> Option<PageFacts> {
        let geometry = &b.geometry.as_ref()?.sheets[drawing_of(b, id)?];
        // The date is the title block's own: today's only shows in a template
        let page = page_of(b, id, geometry, "");
        Some(PageFacts {
            number: page.number,
            count: page.count,
            paper: page.paper,
            title_block: page.title_block,
        })
    }
}

impl Selection {
    /// What is known of the sheet `item` names; `None` when that is no sheet of a selected board
    pub fn sheet_facts(&self, item: &ItemRef) -> Option<SheetFacts> {
        let (selected, Subject::Sheet(board, id)) = self.find(item)? else {
            return None;
        };
        let b = selected.snapshot.design.board(board);
        let sheet = b.sheet(id);
        let sheets = || (0..b.sheets.len()).map(SheetId::from_index);
        let named = |id| selected.sheet_named((board, id));
        let parts = parts_on(b, id).into_values();
        let parts: BTreeSet<PartId> = parts.collect();
        let parts = parts.into_iter().map(|p| {
            let part = Subject::Part(board, p);
            selected.item_named(part, &b.part(p).designator)
        });
        let mut parts: Vec<Named> = parts.collect();
        parts.sort_by(|x, y| natural_cmp(&x.name, &y.name));
        let pins = b.labels.iter();
        let pins = pins.filter(|l| l.kind == LabelKind::SheetPin && l.child == Some(id));
        let mut pins: Vec<SheetPinFacts> = pins
            .map(|pin| selected.sheet_pin((board, id), (&pin.text, pin.shape.clone()), pin.net))
            .collect();
        pins.sort_by(|x, y| natural_cmp(&x.name, &y.name));
        let mut children: Vec<SheetId> = sheets()
            .filter(|s| b.sheet(*s).parent == Some(id))
            .collect();
        children.sort_by(|x, y| natural_cmp(&b.sheet(*x).name, &b.sheet(*y).name));
        let same = sheets().filter(|s| *s != id && b.sheet(*s).file == sheet.file);
        Some(SheetFacts {
            sheet: named(id),
            page: PageFacts::of(b, id),
            file: sheet.file.clone(),
            path: b.sheet_path(id),
            parent: sheet.parent.map(named),
            children: children.into_iter().map(named).collect(),
            parts,
            pins,
            same_file: same
                .map(|s| {
                    let path = b.sheet_path(s);
                    selected.item_named(Subject::Sheet(board, s), &path)
                })
                .collect(),
        })
    }
}

impl Selected {
    /// A pin of the symbol of sheet `inside`, on the net `outside` of the sheet that shows it
    pub(super) fn sheet_pin(
        &self,
        (board, inside): (BoardId, SheetId),
        (name, shape): (&str, Option<String>),
        outside: Option<erc_model::NetId>,
    ) -> SheetPinFacts {
        let b = self.snapshot.design.board(board);
        let net = |net| self.item_named(Subject::Net(board, net), &b.net(net).name);
        let child = self.sheet_named((board, inside));
        let mut labels = b.labels.iter();
        let label = labels
            .find(|l| l.sheet == inside && l.kind == LabelKind::Hierarchical && l.text == name);
        SheetPinFacts {
            name: name.to_owned(),
            is_bus: Bus::parse(name).is_some(),
            shape,
            outside: outside.map(net),
            inside: match label {
                Some(label) => Ok(label.net.map(net)),
                None => Err(format!(
                    "{} has no hierarchical label {name}: the pin leads nowhere",
                    child.name
                )),
            },
            child,
        }
    }
}
