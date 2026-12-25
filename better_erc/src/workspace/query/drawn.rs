//! What one drawn thing of a sheet is: the plain facts of an [`Item::Drawn`].

use super::{Named, Selected, Selection};
use crate::workspace::{DrawnAt, DrawnKind, Item, ItemRef};
use erc_model::Subject;
use erc_model::geometry::SheetGeometry;

/// A drawn thing with its text, its net and what it belongs to. The rest is in the geometry of its sheet:
/// [`Selection::sheet`] of `sheet` has it, at [`DrawnDetail::at`].
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnDetail {
    pub item: ItemRef,
    pub kind: DrawnKind,
    pub at: DrawnAt,
    pub sheet: Named,
    /// The text it shows, a reference as it is on this sheet; the name of a sheet pin; empty for a line
    pub text: String,
    /// The name of a field (`Value`)
    pub field: Option<String>,
    /// The net it is on, by its name and with its members on every board
    pub net: Option<(Named, Vec<ItemRef>)>,
    /// The part a field belongs to, or the sheet in the sheet symbol of a sheet pin and of a field
    pub of: Option<Named>,
}

impl Selection {
    /// What a drawn thing of a selected board is; `None` for another item, and for a thing that its sheet has no more
    pub fn drawn(&self, item: &ItemRef) -> Option<DrawnDetail> {
        let (selected, Subject::Sheet(board, id)) = self.sheet_of_drawn(item)? else {
            return None;
        };
        let sheet = selected.sheet_drawn((board, id))?;
        let is_it = |i: &&super::SheetItem| i.drawn.as_ref().is_some_and(|d| d.item == *item);
        let found = sheet.items().iter().find(is_it)?;
        let at = found.drawn.as_ref()?.at;
        let g = sheet.geometry();
        let net = found.net.first().map(|first| {
            let name = match &first.item {
                Item::Net(net) => net.name.clone(),
                _ => found.name.clone(),
            };
            let item = first.clone();
            (Named { item, name }, found.net.to_vec())
        });
        let is_owned = matches!(at, DrawnAt::Field { .. } | DrawnAt::SheetField { .. });
        let of = match at {
            DrawnAt::SheetPin { sheet: symbol, .. } => {
                let symbols = sheet.items().iter();
                let mut symbols = symbols.filter(|i| i.child == Some(symbol));
                symbols.find_map(|i| Some((i.items.first()?, &i.name)))
            }
            _ => found
                .items
                .first()
                .filter(|_| is_owned)
                .map(|i| (i, &found.name)),
        };
        Some(DrawnDetail {
            item: item.clone(),
            kind: at.kind(),
            at,
            text: match at {
                DrawnAt::Field { symbol, field } => {
                    sheet.field_text(symbol, &g.symbols[symbol].fields[field])
                }
                _ => text(g, at),
            },
            field: match at {
                DrawnAt::Field { symbol, field } => {
                    Some(g.symbols[symbol].fields[field].name.clone())
                }
                DrawnAt::SheetField { sheet, field } => {
                    Some(g.sheets[sheet].fields[field].name.clone())
                }
                _ => None,
            },
            net,
            of: of.map(|(item, name)| Named {
                item: item.clone(),
                name: name.clone(),
            }),
            sheet: sheet.sheet.clone(),
        })
    }

    /// The sheet a drawn thing is on, when its board is selected
    pub(super) fn sheet_of_drawn(&self, item: &ItemRef) -> Option<(&Selected, Subject)> {
        let mut projects = self.projects.iter();
        let found = projects.find_map(|s| Some((s, s.snapshot.sheet_of_drawn(item)?)));
        found.filter(|(s, sheet)| s.boards.contains(&sheet.board()))
    }
}

/// The text a thing shows as the file has it; empty for one without a text
fn text(g: &SheetGeometry, at: DrawnAt) -> String {
    let text = match at {
        DrawnAt::Label(i) => &g.labels[i].text.text,
        DrawnAt::Power(i) => &g.symbols[i].value,
        DrawnAt::SheetPin { sheet, pin } => &g.sheets[sheet].pins[pin].name,
        DrawnAt::Field { symbol, field } => &g.symbols[symbol].fields[field].text.text,
        DrawnAt::SheetField { sheet, field } => &g.sheets[sheet].fields[field].text.text,
        DrawnAt::Text(i) => &g.texts[i].text.text,
        DrawnAt::TextBox(i) => &g.text_boxes[i].text.text,
        DrawnAt::Cell { table, cell } => &g.tables[table].cells[cell].text.text,
        DrawnAt::Title => &g.title_block.title,
        DrawnAt::Wire(_)
        | DrawnAt::Bus(_)
        | DrawnAt::BusEntry(_)
        | DrawnAt::Junction(_)
        | DrawnAt::NoConnect(_)
        | DrawnAt::Graphic(_) => return String::new(),
    };
    text.clone()
}
