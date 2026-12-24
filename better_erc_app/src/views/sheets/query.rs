//! The tree of the sheets, and which of them the page shows.

use super::panel::SheetsFilter;
use crate::session::Query;
use better_erc::workspace::query::{SheetRow, SheetTree};
use better_erc::workspace::{ItemRef, Selection};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The sheets of the selected boards, as a tree each
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SheetsQuery;

impl Query for SheetsQuery {
    type Answer = Vec<SheetTree>;

    fn run(&self, on: &Selection) -> Vec<SheetTree> {
        on.sheets()
    }
}

/// The sheets that show something of a selection, each once
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct ShowingQuery(pub(super) Arc<BTreeSet<ItemRef>>);

impl Query for ShowingQuery {
    type Answer = Vec<ItemRef>;

    fn run(&self, on: &Selection) -> Vec<ItemRef> {
        let items: Vec<ItemRef> = self.0.iter().cloned().collect();
        on.sheets_showing(&items)
    }
}

/// The sheet to open for a selection on the sheets `showing`: the first of the tree that is drawn, `None` when the
/// shown one is among them or none is drawn
pub(super) fn to_open<'a>(
    trees: &'a [SheetTree],
    current: Option<&SheetRow>,
    showing: &[ItemRef],
) -> Option<&'a ItemRef> {
    if current.is_some_and(|c| showing.contains(&c.sheet.item)) {
        return None;
    }
    let mut drawn = trees.iter().flat_map(|t| &t.sheets).filter(|s| s.is_drawn);
    let found = drawn.find(|s| showing.contains(&s.sheet.item));
    found.map(|s| &s.sheet.item)
}

/// The sheet the page shows: the chosen one while it is there, else the first that is drawn; `None` when none is
pub(super) fn shown<'a>(
    trees: &'a [SheetTree],
    chosen: Option<&SheetsFilter>,
) -> Option<&'a SheetRow> {
    let mut drawn = trees.iter().flat_map(|t| &t.sheets).filter(|s| s.is_drawn);
    let is_chosen = |s: &&SheetRow| chosen.is_some_and(|c| c.0 == s.sheet.item);
    drawn.clone().find(is_chosen).or_else(|| drawn.next())
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::workspace::query::Named;

    fn item(text: &str) -> ItemRef {
        text.parse().unwrap()
    }

    fn tree(sheets: &[(&str, bool)]) -> SheetTree {
        let named = |item: ItemRef| Named {
            name: item.to_string(),
            item,
        };
        let row = |(path, is_drawn): &(&str, bool)| SheetRow {
            sheet: named(item(&format!("p:b/sheet:{path}"))),
            parent: None,
            depth: 0,
            page: None,
            file: String::new(),
            is_drawn: *is_drawn,
        };
        SheetTree {
            board: named(item("p:b")),
            sheets: sheets.iter().map(row).collect(),
        }
    }

    #[test]
    fn a_selection_opens_the_first_drawn_sheet_unless_the_shown_one_has_it() {
        let trees = [tree(&[("/", true), ("/A/", false), ("/B/", true)])];
        let opens = |showing: &[&str]| {
            let showing: Vec<ItemRef> = showing.iter().map(|s| item(s)).collect();
            to_open(&trees, shown(&trees, None), &showing).map(ToString::to_string)
        };
        let (root, a, b) = ("p:b/sheet:/", "p:b/sheet:/A/", "p:b/sheet:/B/");
        assert_eq!(opens(&[a, b]).as_deref(), Some(b));
        assert_eq!(opens(&[b, root]), None);
        assert_eq!(opens(&[a]), None);
        assert_eq!(opens(&[]), None);
    }

    #[test]
    fn the_chosen_sheet_shows_while_it_is_there() {
        let trees = [tree(&[("/", true), ("/A/", true)])];
        let shows = |chosen: Option<&str>| {
            let filter = chosen.map(|c| SheetsFilter(item(c)));
            shown(&trees, filter.as_ref()).map(|s| s.sheet.name.as_str())
        };
        assert_eq!(shows(Some("p:b/sheet:/A/")), Some("p:b/sheet:/A/"));
        assert_eq!(shows(Some("p:b/sheet:/gone/")), Some("p:b/sheet:/"));
        assert_eq!(shows(None), Some("p:b/sheet:/"));
    }

    #[test]
    fn a_sheet_without_a_drawing_does_not_show() {
        let trees = [tree(&[("/", false)]), tree(&[("/B/", true)])];
        let name = |s: &SheetRow| s.sheet.name.clone();
        assert_eq!(shown(&trees, None).map(name).unwrap(), "p:b/sheet:/B/");
        assert!(shown(&trees[..1], None).is_none());
    }
}
