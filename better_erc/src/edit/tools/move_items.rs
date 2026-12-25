//! The tool that moves items and fields.

use super::SelectTool;
use crate::edit::{
    Again, Effect, Event, Grid, Hit, ItemId, Key, Operation, Pointer, Preview, Surroundings,
    Target, Tool,
};
use crate::workspace::ItemRef;
use erc_model::Pt;
use erc_model::geometry::Rect;
use std::collections::BTreeSet;
use std::fmt;

/// Drags the selected items, or a single field, to another place, in whole steps of the grid.
///
/// - A drag that starts on a selected item moves everything selected on the sheet, one on another item that item.
/// - A pin takes its symbol along. Wires that end at a moved symbol stay where they are.
/// - A drag that starts on a field moves that field and leaves the symbol.
/// - Escape drops the drag; without one it ends the tool.
///
/// Without a drag it points, selects and opens as the [`SelectTool`] does.
#[derive(Clone, Debug, Default)]
pub struct MoveTool {
    held: Option<Held>,
    select: SelectTool,
}

/// What is being dragged
#[derive(Clone, Debug)]
struct Held {
    what: What,
    /// What the undo list calls it: `R501`, `R501 Value`, `3 items`
    name: String,
    /// Where the button went down
    from: Pt,
    /// Whole steps of the grid from there
    by: Pt,
}

#[derive(Clone, Debug)]
enum What {
    Items(Vec<ItemId>),
    Field { symbol: ItemId, field: String },
}

/// Everything there can be on a sheet, with room to add to its corners
const EVERYWHERE: Rect = Rect {
    min: Pt::new(i64::MIN / 4, i64::MIN / 4),
    max: Pt::new(i64::MAX / 4, i64::MAX / 4),
};

/// Why something cannot be dragged
#[derive(Clone, Debug, PartialEq, Eq)]
enum Fixed {
    Finding,
    /// The drawing does not say which field of this part it is
    NoField(String),
    /// The file gives this item no UUID to name it by
    NoId(String),
}

impl fmt::Display for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fixed::Finding => f.write_str("The mark of a finding stays at its item: drag the item"),
            Fixed::NoField(part) => write!(
                f,
                "A field of {part} has no name in the drawing, so it cannot be moved"
            ),
            Fixed::NoId(name) => {
                write!(f, "{name} has no UUID in the file, so it cannot be moved")
            }
        }
    }
}

impl MoveTool {
    /// [`Tool::name`]
    pub const NAME: &'static str = "Move";
}

impl Tool for MoveTool {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn uses_drag(&self) -> bool {
        true
    }

    fn event(&mut self, event: Event, on: &Surroundings<'_>) -> Vec<Effect> {
        match event {
            Event::DragStart(p) => {
                self.held = None;
                match on.hits.hit(p.at, p.reach).map(|h| what(&h, on)) {
                    Some(Ok((what, name))) => {
                        self.held = Some(Held {
                            what,
                            name,
                            from: p.at,
                            by: Pt::default(),
                        });
                        Vec::new()
                    }
                    Some(Err(why)) => vec![Effect::Refuse(why.to_string())],
                    None => Vec::new(),
                }
            }
            Event::Drag(p) => {
                if let Some(held) = &mut self.held {
                    held.follow(p, on.grid);
                }
                Vec::new()
            }
            Event::DragEnd(p) => {
                let Some(mut held) = self.held.take() else {
                    return Vec::new();
                };
                held.follow(p, on.grid);
                held.done().into_iter().collect()
            }
            Event::Key(Key::Escape, _) => match self.held.take() {
                Some(_) => Vec::new(),
                None => vec![Effect::Finish],
            },
            // What is dragged stays the only thing that is lit
            Event::Move(_) if self.held.is_some() => Vec::new(),
            Event::Move(_) | Event::Click(_) | Event::DoubleClick(_) => {
                self.select.event(event, on)
            }
            _ => Vec::new(),
        }
    }

    fn preview(&self) -> Preview {
        let mut preview = Preview::default();
        let held = self.held.as_ref().filter(|h| h.by != Pt::default());
        if let Some(Held { what, by, .. }) = held {
            match what {
                What::Items(ids) => {
                    preview.moved = ids.iter().map(|id| (id.clone(), *by)).collect();
                }
                What::Field { symbol, field } => {
                    preview.moved_fields = vec![(symbol.clone(), field.clone(), *by)];
                }
            }
        }
        preview
    }

    fn again(&self, at: Pointer, on: &Surroundings<'_>) -> Option<Again> {
        self.select.again(at, on)
    }

    fn cancel(&mut self) {
        self.held = None;
        self.select.cancel();
    }
}

impl Held {
    fn follow(&mut self, p: Pointer, grid: Grid) {
        self.by = grid.nearest(Pt::new(p.at.x - self.from.x, p.at.y - self.from.y));
    }

    /// The change; `None` for a drag that ends where it started
    fn done(self) -> Option<Effect> {
        if self.by == Pt::default() {
            return None;
        }
        let operation = match self.what {
            What::Items(items) => Operation::Move { items, by: self.by },
            What::Field { symbol, field } => Operation::MoveField {
                symbol,
                field,
                by: self.by,
            },
        };
        Some(Effect::Apply {
            name: format!("Move {}", self.name),
            operation,
        })
    }
}

/// What a drag that starts on `hit` takes along, and what the undo list calls it; else why it cannot be moved
fn what(hit: &Hit, on: &Surroundings<'_>) -> Result<(What, String), Fixed> {
    if hit.target == Target::Finding {
        return Err(Fixed::Finding);
    }
    let symbol = id_of(hit)?;
    if hit.target == Target::Field {
        let Some(field) = hit.field.clone() else {
            return Err(Fixed::NoField(hit.name.clone()));
        };
        let name = format!("{} {field}", hit.name);
        return Ok((What::Field { symbol, field }, name));
    }

    let all = on.hits.inside(EVERYWHERE);
    let selected = selected(&all, on.selection);
    let is_selected = selected.iter().any(|h| h.id.as_ref() == Some(&symbol));
    let ids: BTreeSet<ItemId> = match is_selected {
        true => {
            let units = other_units(&all, &symbol);
            let taken = selected.into_iter().map(id_of);
            let taken = taken.filter(|id| !id.as_ref().is_ok_and(|id| units.contains(id)));
            taken.collect::<Result<_, _>>()?
        }
        false => BTreeSet::from([symbol.clone()]),
    };
    let name = match ids.len() {
        1 => {
            // A pin is moved with its part, and is not what the step is called
            let is_whole = |h: &&Hit| matches!(h.target, Target::Part | Target::Sheet);
            let whole = all.iter().filter(is_whole);
            let mut whole = whole.filter(|h| h.id.as_ref() == Some(&symbol));
            whole.next().unwrap_or(hit).name.clone()
        }
        n => format!("{n} items"),
    };
    Ok((What::Items(ids.into_iter().collect()), name))
}

/// The hits that stand for whole selected items. A selected pin does not move its part, and the pin of a sheet symbol
/// on a selected net does not move the sheet symbol.
fn selected<'a>(all: &'a [Hit], selection: &BTreeSet<ItemRef>) -> Vec<&'a Hit> {
    let sheets = all.iter().filter(|h| h.target == Target::Sheet);
    let sheets: BTreeSet<&ItemId> = sheets.filter_map(|h| h.id.as_ref()).collect();
    let is_whole = |h: &&Hit| match h.target {
        // A symbol without a body is there by its fields
        Target::Part | Target::Field | Target::Sheet => true,
        Target::Net => h.id.as_ref().is_none_or(|id| !sheets.contains(id)),
        Target::Pin | Target::Finding | Target::Drawing => false,
    };
    let whole = all.iter().filter(is_whole);
    whole
        .filter(|h| h.items.iter().any(|i| selection.contains(i)))
        .collect()
}

/// The other units of the part that `symbol` is a unit of. The selection names the part and not a unit, so a drag of one
/// unit would take them along.
fn other_units(all: &[Hit], symbol: &ItemId) -> BTreeSet<ItemId> {
    let is_of_part = |h: &&Hit| matches!(h.target, Target::Part | Target::Field);
    let of_parts = || all.iter().filter(is_of_part);
    let own = of_parts().filter(|h| h.id.as_ref() == Some(symbol));
    let part: BTreeSet<&ItemRef> = own.flat_map(|h| h.items.iter()).collect();
    let units = of_parts().filter(|h| h.items.iter().any(|i| part.contains(i)));
    let ids = units.filter_map(|h| h.id.clone());
    ids.filter(|id| id != symbol).collect()
}

fn id_of(hit: &Hit) -> Result<ItemId, Fixed> {
    let id = hit.id.clone();
    id.ok_or_else(|| Fixed::NoId(hit.name.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{HitTest, Modifiers, NoSnaps};
    use std::sync::Arc;

    /// Things side by side, each 100 wide: the first from 0, the next from 100
    struct Row(Vec<Hit>);

    impl HitTest for Row {
        fn hit(&self, at: Pt, _reach: i64) -> Option<Hit> {
            self.0.iter().find(|h| h.rect.contains(at)).cloned()
        }

        fn inside(&self, frame: Rect) -> Vec<Hit> {
            let is_inside = |h: &&Hit| frame.contains(h.rect.min) && frame.contains(h.rect.max);
            self.0.iter().filter(is_inside).cloned().collect()
        }
    }

    fn item(text: &str) -> ItemRef {
        text.parse().unwrap()
    }

    fn id(text: &str) -> ItemId {
        ItemId(text.into())
    }

    fn hit(place: i64, target: Target, (name, of, uuid): (&str, &str, &str)) -> Hit {
        let left = place * 100;
        Hit {
            target,
            name: name.into(),
            items: Arc::from([item(of)]),
            id: Some(id(uuid)),
            field: (target == Target::Field).then(|| "Value".to_owned()),
            rect: Rect::of(Pt::new(left + 1, 0), Pt::new(left + 99, 20)),
        }
    }

    /// R1 with its value and a pin, R2, a wire of GND, a sheet symbol with a pin on GND
    fn row() -> Row {
        Row(vec![
            hit(0, Target::Part, ("R1", "p:b/R1", "r1")),
            hit(1, Target::Field, ("R1", "p:b/R1", "r1")),
            hit(2, Target::Pin, ("R1.2", "p:b/R1.2", "r1")),
            hit(3, Target::Part, ("R2", "p:b/R2", "r2")),
            hit(4, Target::Net, ("GND", "p:b/net:GND", "w1")),
            hit(5, Target::Sheet, ("A", "p:b/sheet:/A/", "s1")),
            hit(6, Target::Net, ("GND", "p:b/net:GND", "s1")),
        ])
    }

    fn pointer(x: i64, y: i64) -> Pointer {
        Pointer {
            at: Pt::new(x, y),
            reach: 0,
            modifiers: Modifiers::default(),
        }
    }

    /// What the tool does for these events, on a grid of 10
    fn does(tool: &mut MoveTool, row: &Row, selected: &[&str], events: &[Event]) -> Vec<Effect> {
        let selection = selected.iter().map(|s| item(s)).collect();
        let on = Surroundings {
            hits: row,
            snaps: &NoSnaps,
            grid: Grid(10),
            selection: &selection,
        };
        events.iter().flat_map(|e| tool.event(*e, &on)).collect()
    }

    /// A drag from the middle of a place by 48 and 21
    fn drag(place: i64) -> [Event; 4] {
        let x = place * 100 + 50;
        [
            Event::DragStart(pointer(x, 10)),
            Event::Drag(pointer(x + 3, 12)),
            Event::Drag(pointer(x + 30, 20)),
            Event::DragEnd(pointer(x + 48, 31)),
        ]
    }

    fn dragged(place: i64, selected: &[&str]) -> Vec<Effect> {
        does(&mut MoveTool::default(), &row(), selected, &drag(place))
    }

    fn moved(name: &str, ids: &[&str]) -> Effect {
        Effect::Apply {
            name: name.into(),
            operation: Operation::Move {
                items: ids.iter().map(|i| id(i)).collect(),
                by: Pt::new(50, 20),
            },
        }
    }

    #[test]
    fn a_drag_of_a_selected_part_moves_it_once_by_whole_steps() {
        assert_eq!(dragged(0, &["p:b/R1"]), [moved("Move R1", &["r1"])]);
    }

    #[test]
    fn a_drag_takes_what_is_selected_or_else_the_item_alone() {
        let both = ["p:b/R1", "p:b/R2"];
        assert_eq!(dragged(3, &both), [moved("Move 2 items", &["r1", "r2"])]);
        assert_eq!(dragged(3, &["p:b/R1"]), [moved("Move R2", &["r2"])]);
    }

    #[test]
    fn a_pin_takes_its_part_along() {
        assert_eq!(dragged(2, &["p:b/R1.2"]), [moved("Move R1", &["r1"])]);
        let both = ["p:b/R1", "p:b/R2"];
        assert_eq!(dragged(2, &both), [moved("Move 2 items", &["r1", "r2"])]);
        // A selected pin does not move its part with others
        let pin_and_part = ["p:b/R1.2", "p:b/R2"];
        assert_eq!(dragged(3, &pin_and_part), [moved("Move R2", &["r2"])]);
    }

    #[test]
    fn a_drag_of_a_unit_leaves_the_other_units_of_its_part() {
        let row = Row(vec![
            hit(0, Target::Part, ("U1", "p:b/U1", "u1a")),
            hit(1, Target::Pin, ("U1.2", "p:b/U1.2", "u1a")),
            hit(2, Target::Part, ("U1", "p:b/U1", "u1b")),
            hit(3, Target::Field, ("U1", "p:b/U1", "u1b")),
            hit(4, Target::Part, ("R2", "p:b/R2", "r2")),
        ]);
        let dragged = |place, on: &[&str]| does(&mut MoveTool::default(), &row, on, &drag(place));
        assert_eq!(dragged(0, &["p:b/U1"]), [moved("Move U1", &["u1a"])]);
        assert_eq!(dragged(1, &["p:b/U1"]), [moved("Move U1", &["u1a"])]);
        assert_eq!(dragged(2, &["p:b/U1"]), [moved("Move U1", &["u1b"])]);
        // The pointer is on none of the units, so all that is selected moves
        let both = ["p:b/U1", "p:b/R2"];
        let all = moved("Move 3 items", &["r2", "u1a", "u1b"]);
        assert_eq!(dragged(4, &both), [all]);
    }

    #[test]
    fn a_selected_net_leaves_the_sheet_symbol_it_goes_to() {
        assert_eq!(dragged(4, &["p:b/net:GND"]), [moved("Move GND", &["w1"])]);
    }

    #[test]
    fn a_drag_from_a_field_moves_that_field_and_leaves_the_part() {
        let field = Effect::Apply {
            name: "Move R1 Value".into(),
            operation: Operation::MoveField {
                symbol: id("r1"),
                field: "Value".into(),
                by: Pt::new(50, 20),
            },
        };
        assert_eq!(dragged(1, &["p:b/R1"]), [field]);
    }

    #[test]
    fn escape_drops_the_drag_and_then_ends_the_tool() {
        let mut tool = MoveTool::default();
        let [start, _, further, end] = drag(0);
        let escape = Event::Key(Key::Escape, Modifiers::default());
        let dropped = [start, further, escape, further, end];
        assert_eq!(does(&mut tool, &row(), &["p:b/R1"], &dropped), []);
        assert_eq!(tool.preview(), Preview::default());
        assert_eq!(does(&mut tool, &row(), &[], &[escape]), [Effect::Finish]);
    }

    #[test]
    fn a_drag_that_comes_back_or_starts_beside_everything_changes_nothing() {
        let back = [
            Event::DragStart(pointer(50, 10)),
            Event::Drag(pointer(90, 10)),
            Event::DragEnd(pointer(54, 6)),
        ];
        assert_eq!(does(&mut MoveTool::default(), &row(), &[], &back), []);
        assert_eq!(dragged(20, &["p:b/R1"]), []);
    }

    #[test]
    fn the_preview_follows_the_pointer_in_whole_steps() {
        let mut tool = MoveTool::default();
        let [start, near, further, end] = drag(0);
        let mut after = |event| {
            does(&mut tool, &row(), &["p:b/R1"], &[event]);
            tool.preview()
        };
        assert_eq!(after(start), Preview::default());
        assert_eq!(after(near), Preview::default());
        assert_eq!(after(further).moved, [(id("r1"), Pt::new(30, 10))]);
        assert_eq!(after(end), Preview::default());

        let [start, _, further, _] = drag(1);
        does(&mut tool, &row(), &[], &[start, further]);
        let field = (id("r1"), "Value".to_owned(), Pt::new(30, 10));
        let preview = tool.preview();
        assert_eq!((preview.moved, preview.moved_fields), (vec![], vec![field]));
        tool.cancel();
        assert_eq!(tool.preview(), Preview::default());
    }

    #[test]
    fn what_cannot_be_moved_says_why() {
        let mut finding = hit(0, Target::Finding, ("too hot", "p:b/R1", "r1"));
        finding.id = None;
        let mut nameless = hit(1, Target::Part, ("R3", "p:b/R3", ""));
        nameless.id = None;
        let row = Row(vec![finding, nameless]);
        for place in [0, 1] {
            let effects = does(&mut MoveTool::default(), &row, &[], &drag(place));
            assert!(matches!(&effects[..], [Effect::Refuse(_)]), "{effects:?}");
        }
    }
}
