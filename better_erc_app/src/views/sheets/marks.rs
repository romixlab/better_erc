//! The marks of the findings on the items of a sheet.
//!
//! A finding is marked at each part, pin, label and sheet symbol it is about, and at a net only when it names nothing
//! smaller. One about the drawing itself is marked where the check says it is, else in the corner of the paper: on
//! every sheet of that file, and not at the symbol that stands for the sheet. A finding about the whole board has no
//! place on a sheet: the Findings page has it.

use super::scene::SheetScene;
use crate::item_findings::whole;
use crate::session::{Query, Session};
use better_erc::analysis::scene::ItemKind;
use better_erc::checks::{Confidence, Finding, Severity};
use better_erc::model::geometry::Rect;
use better_erc::model::layout::Pt;
use better_erc::model::{Board, BoardId, LabelId, PartId, SheetId, Subject};
use better_erc::workspace::query::{FindingRow, Selected, SheetDrawing, SheetItem};
use better_erc::workspace::{FindingFilter, GroupBy, Item, ItemRef, Nth, Scope, Selection};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Width and height of a mark, nanometres
const SIZE: i64 = 2_000_000;
/// How far a mark reaches into the corner of the box it is at: the middle of a small part stays free for a click
const INTO: i64 = SIZE / 4;
/// How far the box of a label may be from the point it is attached at, nanometres
const NEAR: i64 = 500_000;
const NM_PER_MM: f64 = 1e6;
/// The only check of a drawing that is about the symbols of sheets: their names
const SHEET_NAMES: &str = "DRAW-25";

/// The findings on one item of the sheet
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mark {
    /// That of the worst
    pub(super) severity: Severity,
    /// What the findings say, a line each with the worst first, for the hover
    pub(super) text: String,
    /// What a click selects: all that the findings are about
    pub(super) items: Arc<[ItemRef]>,
    /// Where the mark is on the sheet, nanometres
    pub(super) rect: Rect,
}

/// The marks of a sheet, the worst first, without what is waived. Where the findings are not known, one mark in the
/// corner of the paper says why.
pub(super) fn of(session: &Session, scope: &Scope, scene: &SheetScene) -> Arc<[Mark]> {
    let query = MarksQuery {
        sheet: scene.drawing.sheet.item.clone(),
    };
    let reply = session.ask(scope, &query);
    match (reply.error, reply.value) {
        (Some(why), _) => Arc::from([not_known(format!("The findings are not known: {why}"))]),
        (None, Some(marks)) => (*marks).clone(),
        (None, None) => Arc::from([]),
    }
}

/// The marks of one sheet
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct MarksQuery {
    sheet: ItemRef,
}

impl Query for MarksQuery {
    type Answer = Arc<[Mark]>;

    fn run(&self, on: &Selection) -> Arc<[Mark]> {
        let not_checked = on.not_checked();
        if let Some((_, error)) = not_checked.iter().find(|(p, _)| *p == self.sheet.project) {
            return Arc::from([not_known(format!("The checks could not run: {error}"))]);
        }
        let Some(drawing) = on.sheet(&self.sheet) else {
            return Arc::from([]);
        };
        let mut projects = on.projects.iter();
        let Some(selected) = projects.find(|s| s.snapshot.project == self.sheet.project) else {
            return Arc::from([]);
        };
        let Some(Subject::Sheet(board, sheet)) = selected.snapshot.resolve(&self.sheet) else {
            return Arc::from([]);
        };
        let places = Places::new((on, selected), (board, sheet), &drawing);
        let groups = on.findings(&FindingFilter::default(), GroupBy::Severity);
        let rows = groups.iter().flat_map(|g| &g.findings);
        marks(drawing.items(), rows.filter_map(|row| places.found(row))).into()
    }
}

/// The mark that says why there are no others
fn not_known(text: String) -> Mark {
    Mark {
        severity: Severity::Warning,
        text,
        items: Arc::from([]),
        rect: Place::Paper.rect(&[]),
    }
}

/// Where on a sheet a finding is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    /// At an item, by its place in the drawing's items
    Item(usize),
    /// Where nothing is drawn that can be pointed at
    Spot(Pt),
    /// On the sheet as a whole
    Paper,
}

impl Place {
    /// Where its mark goes when nothing else is there
    fn rect(self, items: &[SheetItem]) -> Rect {
        let above_right = |corner: Pt, into: i64| {
            let left_bottom = Pt::new(corner.x - into, corner.y + into);
            let right_top = Pt::new(left_bottom.x + SIZE, left_bottom.y - SIZE);
            Rect::of(left_bottom, right_top)
        };
        match self {
            Place::Item(at) => match (items[at].rect, items[at].line) {
                (rect, Some(_)) => above_right(rect.center(), 0),
                (rect, None) => above_right(Pt::new(rect.max.x, rect.min.y), INTO),
            },
            Place::Spot(at) => above_right(at, 0),
            Place::Paper => Rect::of(Pt::new(SIZE, SIZE), Pt::new(2 * SIZE, 2 * SIZE)),
        }
    }
}

/// A finding with its places on the sheet; none when it is about something elsewhere
#[derive(Clone, Debug)]
struct Found {
    severity: Severity,
    text: String,
    items: Vec<ItemRef>,
    places: Vec<Place>,
}

/// One mark for each place, the worst first. Marks that would lie on each other stand side by side.
fn marks(items: &[SheetItem], found: impl IntoIterator<Item = Found>) -> Vec<Mark> {
    let mut found: Vec<Found> = found.into_iter().collect();
    found.sort_by_key(|f| f.severity);
    let mut order: Vec<Place> = Vec::new();
    let mut by_place: HashMap<Place, Vec<&Found>> = HashMap::new();
    for one in &found {
        let mut seen = HashSet::new();
        for place in one.places.iter().filter(|p| seen.insert(**p)) {
            let here = by_place.entry(*place).or_default();
            if here.is_empty() {
                order.push(*place);
            }
            here.push(one);
        }
    }
    let mut out: Vec<Mark> = Vec::with_capacity(order.len());
    for place in order {
        let here = &by_place[&place];
        let mut rect = place.rect(items);
        while out.iter().any(|m| m.rect.overlaps(rect)) {
            rect.min.x += SIZE;
            rect.max.x += SIZE;
        }
        let texts = each_once(here.iter().map(|f| f.text.as_str()));
        out.push(Mark {
            severity: here[0].severity,
            text: texts.join("\n"),
            items: each_once(here.iter().flat_map(|f| f.items.iter().cloned())).into(),
            rect,
        });
    }
    out
}

/// In the order they first come
fn each_once<T: Clone + Eq + std::hash::Hash>(all: impl Iterator<Item = T>) -> Vec<T> {
    let mut seen = HashSet::new();
    all.filter(|one| seen.insert(one.clone())).collect()
}

/// Finds where on a sheet something is
struct Places<'a> {
    on: &'a Selection,
    selected: &'a Selected,
    drawing: &'a SheetDrawing,
    board: BoardId,
    sheet: SheetId,
    /// The drawn item that stands best for each part, pin, net and sheet
    by_item: HashMap<&'a ItemRef, usize>,
    /// The project's findings by short id and fingerprint: they say more than the rows
    findings: HashMap<(&'a str, &'a str), &'a Finding>,
}

/// What a finding is about, as this sheet has it
struct About {
    subjects: Vec<ItemRef>,
    /// The sheet that the message takes its names from, when it is another place of the same file
    named_as_on: Option<String>,
}

impl<'a> Places<'a> {
    fn new(
        (on, selected): (&'a Selection, &'a Selected),
        (board, sheet): (BoardId, SheetId),
        drawing: &'a SheetDrawing,
    ) -> Places<'a> {
        let items = drawing.items();
        let order = |at: usize| {
            let item = &items[at];
            (rank(item.kind), item.rect.min.y, item.rect.min.x, at)
        };
        let mut by_item: HashMap<&ItemRef, usize> = HashMap::new();
        for (at, item) in items.iter().enumerate() {
            for named in item.items.iter() {
                let best = by_item.entry(named).or_insert(at);
                if order(at) < order(*best) {
                    *best = at;
                }
            }
        }
        let run = selected.snapshot.run.as_ref().ok();
        let reports = run.into_iter().map(|run| &run.report);
        let mut findings = HashMap::new();
        for f in reports.flat_map(|r| r.findings.iter().chain(&r.candidates)) {
            let key = (f.short_id.as_str(), f.fingerprint.as_str());
            findings.entry(key).or_insert(f);
        }
        Places {
            on,
            selected,
            drawing,
            board,
            sheet,
            by_item,
            findings,
        }
    }

    fn sheet(&self) -> &ItemRef {
        &self.drawing.sheet.item
    }

    fn design_board(&self) -> &Board {
        self.selected.snapshot.design.board(self.board)
    }

    fn finding(&self, row: &FindingRow) -> Option<&'a Finding> {
        if row.project != self.selected.snapshot.project {
            return None;
        }
        let key = (row.short_id.as_str(), row.fingerprint.as_str());
        self.findings.get(&key).copied()
    }

    /// What a finding is about on this sheet; `None` when it is about the drawing of another file. A check looks at
    /// the drawing of a file once and names the first sheet of that file: another one has its own parts there.
    fn about(&self, row: &FindingRow) -> Option<About> {
        let as_named = || About {
            subjects: row.subjects.iter().map(|s| s.item.clone()).collect(),
            named_as_on: None,
        };
        let Some(finding) = self.finding(row) else {
            return Some(as_named());
        };
        let drawn_on = drawings_of(finding);
        if drawn_on.is_empty() || drawn_on.contains(&(self.board, self.sheet)) {
            return Some(as_named());
        }
        let b = self.design_board();
        let file = &b.sheet(self.sheet).file;
        let is_same_file = |s: &SheetId| b.sheet(*s).file == *file;
        let of_board = drawn_on.iter().filter(|(board, _)| *board == self.board);
        let first = of_board.map(|(_, s)| *s).find(is_same_file)?;
        let twins = finding.subjects.iter();
        let twins = twins.filter_map(|s| self.twin(first, s.subject));
        Some(About {
            subjects: each_once(twins.filter_map(|s| self.selected.snapshot.item(s))),
            named_as_on: Some(b.sheet_path(first)),
        })
    }

    /// What stands on this sheet where `subject` stands on `first`, another sheet of the same file. A net has no twin:
    /// where the check says the finding is, the drawing has this sheet's own.
    fn twin(&self, first: SheetId, subject: Subject) -> Option<Subject> {
        let b = self.design_board();
        match subject {
            _ if subject.board() != self.board => None,
            Subject::Sheet(_, s) if s == first => Some(Subject::Sheet(self.board, self.sheet)),
            Subject::Part(_, part) => Some(Subject::Part(self.board, self.twin_part(first, part)?)),
            Subject::Pin(_, pin) => {
                let pin = b.pin(pin);
                let part = self.twin_part(first, pin.part)?;
                let twin = b.pins_by_number(part, &pin.number).next()?;
                Some(Subject::Pin(self.board, twin))
            }
            Subject::Label(_, label) => {
                let label = b.label(label);
                let mut labels = b.labels.iter();
                let twin = labels.position(|l| {
                    let is_same = (l.kind, l.at, &l.text) == (label.kind, label.at, &label.text);
                    is_same && label.sheet == first && l.sheet == self.sheet
                });
                Some(Subject::Label(self.board, LabelId::from_index(twin?)))
            }
            _ => None,
        }
    }

    /// The part that has on this sheet the symbol that `part` has on `first`
    fn twin_part(&self, first: SheetId, part: PartId) -> Option<PartId> {
        let b = self.design_board();
        let symbol = &b.part(part).units.iter().find(|u| u.sheet == first)?.uuid;
        let twin = b.parts.iter().position(|p| {
            let mut units = p.units.iter();
            units.any(|u| u.sheet == self.sheet && u.uuid == *symbol)
        });
        twin.map(PartId::from_index)
    }

    /// `None` when it has no place on this sheet
    fn found(&self, row: &FindingRow) -> Option<Found> {
        let about = self.about(row)?;
        let to_judge = match row.confidence {
            Confidence::Candidate => " (to judge)",
            Confidence::Certain | Confidence::Estimate => "",
        };
        let named_as_on = about.named_as_on.map_or_else(String::new, |sheet| {
            format!(" (named as on {sheet}, which is the same drawing)")
        });
        let (places, drawn) = self.places(&about.subjects, self.finding(row));
        let named = about.subjects.into_iter();
        let named = named.filter(|i| i.item != Item::Board && i != self.sheet());
        Some(Found {
            severity: row.severity,
            text: format!("{}: {}{to_judge}{named_as_on}", row.check, row.message),
            items: named.chain(drawn).collect(),
            places,
        })
    }

    /// The places of a finding about `subjects`, and what stands there when it is about the drawing and names only its
    /// sheet
    fn places(
        &self,
        subjects: &[ItemRef],
        finding: Option<&Finding>,
    ) -> (Vec<Place>, Vec<ItemRef>) {
        let is_net = |i: &ItemRef| matches!(i.item, Item::Net(_));
        // A part that is named with its pins has one mark, not one more at each pin
        let is_said_by_its_part = |i: &ItemRef| {
            matches!(i.item, Item::Pin { .. }) && {
                let part = whole(i);
                subjects.contains(&part)
            }
        };
        let small: Vec<&ItemRef> = subjects
            .iter()
            .filter(|i| i.item != Item::Board && !is_net(i) && *i != self.sheet())
            .filter(|i| !is_said_by_its_part(i))
            .collect();
        let places: Vec<Place> = small.iter().filter_map(|i| self.place(i)).collect();
        if !places.is_empty() {
            return (places, Vec::new());
        }
        if subjects.contains(self.sheet()) {
            return self.in_drawing(finding);
        }
        let nets = subjects.iter().filter(|i| small.is_empty() && is_net(i));
        (nets.filter_map(|i| self.place(i)).collect(), Vec::new())
    }

    /// Where an item is drawn; `None` when it is not on this sheet
    fn place(&self, item: &ItemRef) -> Option<Place> {
        let drawn = |item: &ItemRef| self.by_item.get(item).copied().map(Place::Item);
        match &item.item {
            Item::Label { .. } => self.label(item),
            Item::Pad { footprint, .. } => drawn(&ItemRef {
                item: Item::Part(Nth::first(footprint.clone())),
                ..item.clone()
            }),
            // A pin that is not drawn is marked at its part, when its unit is the one on this sheet
            Item::Pin { .. } => drawn(item).or_else(|| {
                let sheets = self.on.sheets_showing(std::slice::from_ref(item));
                sheets.contains(self.sheet()).then(|| drawn(&whole(item)))?
            }),
            _ => drawn(item),
        }
    }

    fn label(&self, item: &ItemRef) -> Option<Place> {
        let snapshot = &self.selected.snapshot;
        let Subject::Label(board, label) = snapshot.resolve(item)? else {
            return None;
        };
        let label = snapshot.design.board(board).label(label);
        if snapshot.resolve(self.sheet()) != Some(Subject::Sheet(board, label.sheet)) {
            return None;
        }
        let at = label.at?;
        let is_it = |i: &SheetItem| {
            let is_label = matches!(
                i.kind,
                ItemKind::Label | ItemKind::Power | ItemKind::SheetPin
            );
            is_label && i.touches(at, NEAR)
        };
        let found = self.drawing.items().iter().position(is_it);
        Some(found.map_or(Place::Spot(at), Place::Item))
    }

    /// Where the check says a finding about the drawing is, with what stands there
    fn in_drawing(&self, finding: Option<&Finding>) -> (Vec<Place>, Vec<ItemRef>) {
        let file = &self.drawing.geometry().file;
        let locations = finding.into_iter().flat_map(|f| &f.locations);
        let own = locations.filter(|l| l.related.is_none() && l.file == *file);
        let points = own.filter_map(|l| l.at).map(|(x, y)| {
            let nm = |mm: f64| (mm * NM_PER_MM).round() as i64;
            Pt::new(nm(x), nm(y))
        });
        let mut places = Vec::new();
        let mut items = Vec::new();
        for at in points {
            let all = self.drawing.items();
            let Some(hit) = self.drawing.hit(0..all.len(), at, 0) else {
                places.push(Place::Spot(at));
                continue;
            };
            items.extend(all[hit].items.iter().cloned());
            // The middle of a long wire can be far from the point
            if matches!(all[hit].kind, ItemKind::Wire | ItemKind::Bus) {
                places.push(Place::Spot(at));
                continue;
            }
            // A field or a pin's name is marked where its part or pin is; a label where it is itself
            let is_of_net = matches!(
                all[hit].kind,
                ItemKind::Label | ItemKind::Power | ItemKind::SheetPin
            );
            let first = all[hit].items.first().filter(|_| !is_of_net);
            let best = first.and_then(|i| self.by_item.get(i).copied());
            places.push(Place::Item(best.unwrap_or(hit)));
        }
        if places.is_empty() {
            places.push(Place::Paper);
        }
        (places, items)
    }
}

/// The sheets whose drawing a finding is about; none when it is about the circuit, or about the symbol of a sheet
fn drawings_of(finding: &Finding) -> Vec<(BoardId, SheetId)> {
    let is_of_drawing = finding.check.starts_with("DRAW-") && finding.check != SHEET_NAMES;
    let sheets = finding.subjects.iter().filter_map(|s| match s.subject {
        // Something drawn that has no id of its own is an `item` with its sheet as the subject
        Subject::Sheet(board, sheet) if is_of_drawing || s.kind == "item" => Some((board, sheet)),
        _ => None,
    });
    sheets.collect()
}

/// Which of the drawn things that stand for one item its mark is at, the lowest first
fn rank(kind: ItemKind) -> u8 {
    match kind {
        ItemKind::Body | ItemKind::Pin | ItemKind::Label | ItemKind::Sheet => 0,
        ItemKind::Power => 1,
        ItemKind::SheetPin => 2,
        ItemKind::Wire | ItemKind::Bus => 3,
        ItemKind::Field
        | ItemKind::PinName
        | ItemKind::PinNumber
        | ItemKind::SheetField
        | ItemKind::Text
        | ItemKind::TextBox
        | ItemKind::Table => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::{PARTS, REPEATED, scene};
    use better_erc::workspace::{OpenSpec, Workspace, WorkspaceOptions};
    use std::path::Path;
    use std::time::Duration;

    /// Only a hang takes this long
    const HANG: Duration = Duration::from_secs(120);

    /// The marks of a sheet of a test schematic, by its name in its parent, the root by its board's name
    fn marks_of(design: &str, sheet: &str) -> Vec<Mark> {
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
        let (workspace, _events) = Workspace::new(WorkspaceOptions {
            watch: false,
            ..WorkspaceOptions::default()
        });
        workspace.open(OpenSpec::new(sources.join(format!("{design}.kicad_sch"))));
        assert!(workspace.wait_idle(HANG), "a load hangs");
        let on = workspace.select(&Scope::default());
        let trees = on.sheets();
        let mut rows = trees.iter().flat_map(|t| &t.sheets);
        let row = rows.find(|r| r.sheet.name == sheet).unwrap();
        let query = MarksQuery {
            sheet: row.sheet.item.clone(),
        };
        query.run(&on).to_vec()
    }

    /// The marks with a line that starts with `check` and has `text` in it
    fn saying<'a>(marks: &'a [Mark], check: &str, text: &str) -> Vec<&'a Mark> {
        let says = |m: &&Mark| {
            let mut lines = m.text.lines();
            lines.any(|l| l.starts_with(&format!("{check}:")) && l.contains(text))
        };
        marks.iter().filter(says).collect()
    }

    fn names(mark: &Mark) -> Vec<String> {
        mark.items.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn a_finding_about_a_drawing_is_marked_on_every_sheet_of_its_file() {
        let (a, b) = (marks_of(REPEATED, "Clamp A"), marks_of(REPEATED, "Clamp B"));
        let count = |marks: &[Mark]| {
            let lines = marks.iter().flat_map(|m| m.text.lines());
            lines.filter(|l| l.starts_with("DRAW-")).count()
        };
        assert!(count(&a) > 1, "{a:?}");
        assert_eq!(count(&a), count(&b), "{a:?}\n{b:?}");

        // R602 stands on Clamp B where R502 stands on Clamp A
        let on = |marks: &[Mark]| match saying(marks, "DRAW-56", "R502")[..] {
            [mark] => mark.clone(),
            _ => panic!("{marks:?}"),
        };
        let (a, b) = (on(&a), on(&b));
        assert_eq!(a.rect, b.rect);
        let has = |mark: &Mark, part: &str| names(mark).iter().any(|n| n.ends_with(part));
        assert!(has(&a, "/R502") && !has(&a, "/R602"), "{a:?}");
        assert!(has(&b, "/R602") && !has(&b, "/R502"), "{b:?}");
        assert!(b.text.contains("as on /Clamp A/") && !a.text.contains("as on"));
    }

    #[test]
    fn a_finding_inside_a_sheet_is_not_marked_at_the_symbol_of_the_sheet() {
        assert!(!saying(&marks_of(REPEATED, "Switch A"), "DRAW-11", "label BASE").is_empty());
        let root = marks_of(REPEATED, "draw-57_repeated_circuit");
        assert!(saying(&root, "DRAW-11", "label BASE").is_empty(), "{root:?}");
    }

    #[test]
    fn a_finding_about_the_name_of_a_sheet_is_marked_at_its_symbol() {
        let root = marks_of("draw-25_sheet_names/draw-25_sheet_names", "draw-25_sheet_names");
        assert!(!saying(&root, SHEET_NAMES, "Sheet1").is_empty(), "{root:?}");
    }

    #[test]
    fn a_finding_at_the_end_of_a_wire_is_marked_there_and_not_at_its_middle() {
        let marks = marks_of(REPEATED, "Switch A");
        // The wire goes up from there to y 54.61
        let marks = saying(&marks, "DRAW-11", "label BASE at x 40.64 y 64.77");
        let [mark] = marks[..] else {
            panic!("{marks:?}");
        };
        assert_eq!((mark.rect.min.x, mark.rect.max.y), (40_640_000, 64_770_000));
    }

    fn found(severity: Severity, text: &str, items: &[&ItemRef], place: Place) -> Found {
        Found {
            severity,
            text: text.to_owned(),
            items: items.iter().map(|i| (*i).clone()).collect(),
            places: vec![place],
        }
    }

    /// The place and the item of a part's body
    fn body(items: &[SheetItem], name: &str) -> (Place, ItemRef) {
        let is_it = |i: &SheetItem| i.kind == ItemKind::Body && i.name == name;
        let at = items.iter().position(is_it).unwrap();
        (Place::Item(at), items[at].items[0].clone())
    }

    #[test]
    fn several_findings_on_one_item_are_one_mark_in_the_colour_of_the_worst() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let items = scene.drawing.items();
        let (part, r501) = body(items, "R501");
        let (_, r502) = body(items, "R502");
        let all = [
            found(Severity::Info, "a note", &[&r501], part),
            found(Severity::Error, "too hot", &[&r501, &r502], part),
            found(Severity::Info, "a note", &[&r501], part),
        ];
        let marks = marks(items, all);
        let [mark] = &marks[..] else {
            panic!("{marks:?}");
        };
        assert_eq!(mark.severity, Severity::Error);
        assert_eq!(mark.text, "too hot\na note");
        assert_eq!(*mark.items, [r501, r502]);
    }

    #[test]
    fn marks_at_one_spot_stand_side_by_side_and_the_worst_keeps_its_place() {
        let at = Place::Spot(Pt::new(0, 0));
        let beside = Place::Spot(Pt::new(SIZE / 2, 0));
        let all = [
            found(Severity::Info, "a note", &[], beside),
            found(Severity::Error, "too hot", &[], at),
        ];
        let marks = marks(&[], all);
        assert_eq!(marks[0].text, "too hot");
        assert_eq!(marks[0].rect, at.rect(&[]));
        assert!(!marks[0].rect.overlaps(marks[1].rect), "{marks:?}");
    }

    #[test]
    fn a_mark_leaves_the_middle_of_its_part_free() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let items = scene.drawing.items();
        let (part, _) = body(items, "R501");
        let Place::Item(at) = part else {
            panic!("{part:?}");
        };
        let mark = part.rect(items);
        assert!(mark.overlaps(items[at].rect));
        assert!(!mark.contains(items[at].rect.center()));
    }
}
