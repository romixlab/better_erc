//! The drawing of the changes: groups that fold, and in each its rows. It returns what the person asked for as
//! requests.

use super::findings::Findings;
use super::panel::CompareFilter;
use super::query::{Answer, FindingsAnswer};
use super::rows::{Change, Changes, Row};
use crate::draw::{self, Filtered, Shown, Side};
use crate::session::{Focus, Request};
use crate::views::findings::sign;
use better_erc::Severity;
use better_erc::workspace::ItemRef;
use egui::{Align, Button, Label, Layout, RichText, Role, Sense, Ui, WidgetInfo};
use egui_extras::{Column, TableBuilder, TableRow};
use std::sync::Arc;
use ve_theme::icons::ph;
use ve_theme::loading::SkeletonRows;
use ve_theme::props::{filter_field, notice};
use ve_theme::{EmptyAction, EmptyState, Tone, UiExt};

const ROW_HEIGHT: f32 = 22.0;
const FILTER_WIDTH: f32 = 220.0;
const CLEAR: &str = "clear";
/// The rows drawn while the page shows only the findings and they are not known yet
const SKELETON_ROWS: usize = 4;

/// The columns with their help and first width, in order
const COLUMNS: [(&str, &str, f32); 4] = [
    (
        "Name",
        "The net, the designator, the check, or what the BOM line orders: the order code, else the value with the \
         footprint",
        230.0,
    ),
    ("Change", "How it changed, and what of it", 260.0),
    (
        "Before",
        "What only the older revision has: the pins or parts that are gone, the old name or fields, the net that pins \
         left, a finding that is gone",
        350.0,
    ),
    (
        "Now",
        "What only the open design has: the pins or parts that are new, the new name or fields, the net that pins came \
         to, a finding that is new",
        350.0,
    ),
];

/// What the table keeps between frames, none of it saved
#[derive(Default)]
pub(super) struct Table {
    shown: Shown<Answer, (String, Option<CompareFilter>)>,
    found: Shown<FindingsAnswer, String>,
    follow: draw::Follow,
    folded: Vec<Group>,
}

/// The rows of one kind on one board, which fold together. The findings are one group whatever their boards.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Group {
    /// The board's name when the design has several
    board: Option<String>,
    kind: CompareFilter,
}

impl Group {
    /// `Nets`, `Nets of sensor`
    fn title(&self) -> String {
        match &self.board {
            Some(board) => format!("{} of {board}", self.kind.title()),
            None => self.kind.title().to_owned(),
        }
    }
}

enum Line<'a> {
    /// A board, by its place, and whether none of its rows changed
    Board(usize, bool),
    /// A group, how many of its rows show or why that is not known, and whether they are folded away
    Head(Group, String, bool),
    Row(&'a Row),
}

impl Table {
    /// Stays where it is after a click of its own ([`draw::Follow::own`])
    pub(super) fn own(&mut self, requests: &[Request]) {
        self.follow.own(requests);
    }

    /// The filter and how many rows of `total` show; `total` is `None` while the changes are not known
    pub(super) fn filter(&self, ui: &mut Ui, text: &mut String, total: Option<usize>) {
        ui.allocate_ui(
            egui::vec2(FILTER_WIDTH, ui.spacing().interact_size.y),
            |ui| {
                filter_field(ui, text, "Filter by any text of a change");
            },
        );
        if let Some(total) = total {
            let shown = self.shown.len() + self.found.len();
            ui.muted_label(format!("{shown} of {total}"))
                .on_hover_text("The changes that show, of all known between the two revisions");
        }
    }

    /// The rows, or why none shows. `changes` are those of `answer`.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        (focus, page): (&Focus, Filtered<'_, CompareFilter>),
        (answer, changes, findings): (&Arc<Answer>, &Changes, Findings<'_>),
        text: &mut String,
        out: &mut Vec<Request>,
    ) {
        if let Findings::Failed(why) = findings {
            let text = format!("The findings cannot be compared. {why}");
            notice(ui, Tone::Crit, text);
        }
        if changes.rows.is_empty() {
            ui.muted_label("No net, part or BOM line is different.");
        }
        let key = (text.clone(), page.current.copied());
        let shown = (self.shown).rows(answer, &key, |answer, (text, kind)| match answer {
            Some(Ok(changes)) => changes.shown(text, *kind),
            _ => Vec::new(),
        });
        let mut lines = board_lines(changes, shown, &self.folded, &key);
        let has_findings = page.current.is_none_or(|k| *k == CompareFilter::Findings);
        let found = match findings {
            Findings::Known { answer, .. } if has_findings => {
                (self.found).rows(answer, text, |answer, text| match answer {
                    Some(Ok(found)) => found.shown(text),
                    _ => Vec::new(),
                })
            }
            _ => {
                self.found = Shown::default();
                &[]
            }
        };
        if has_findings {
            lines.extend(finding_lines(findings, found, &self.folded, &key));
        }
        if lines.is_empty() {
            if no_rows(ui, page.current.copied(), findings) {
                text.clear();
                page.clear(out);
            }
            return;
        }
        let place = || {
            lines.iter().position(|line| match line {
                Line::Board(..) | Line::Head(..) => false,
                Line::Row(row) => is(row, |items| focus.selects(items)),
            })
        };
        let scroll_to = self.follow.row(focus, place);
        if let Some(group) = draw_lines(ui, (focus, changes), &lines, scroll_to, out) {
            match self.folded.iter().position(|g| *g == group) {
                Some(at) => {
                    self.folded.remove(at);
                }
                None => self.folded.push(group),
            }
        }
    }
}

/// Draws the table; the group whose head was clicked
fn draw_lines(
    ui: &mut Ui,
    (focus, changes): (&Focus, &Changes),
    lines: &[Line<'_>],
    scroll_to: Option<usize>,
    out: &mut Vec<Request>,
) -> Option<Group> {
    let mut fold = None;
    egui::ScrollArea::horizontal().show(ui, |ui| {
        let mut table = TableBuilder::new(ui)
            .edge_margin(crate::draw::TABLE_EDGE)
            .striped(true)
            .auto_shrink(false)
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center));
        for (.., width) in COLUMNS {
            let column = Column::initial(width).at_least(50.0).clip(true);
            table = table.column(column.resizable(true));
        }
        if let Some(row) = scroll_to {
            table = table.scroll_to_row(row, None);
        }
        table
            .header(ROW_HEIGHT, |mut header| {
                for (title, help, _) in COLUMNS {
                    header.col(|ui| {
                        ui.muted_label(title).on_hover_text(help);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_HEIGHT, lines.len(), |mut row| {
                    match &lines[row.index()] {
                        Line::Board(board, is_same) => {
                            board_head(&mut row, &changes.boards[*board], *is_same);
                        }
                        Line::Head(group, count, is_folded) => {
                            if head(&mut row, (group, count), *is_folded) {
                                fold = Some(group.clone());
                            }
                        }
                        Line::Row(change) => change_row(&mut row, focus, change, out),
                    }
                });
            });
    });
    fold
}

/// Says why no row shows; whether the person wants to see every change again
fn no_rows(ui: &mut Ui, kind: Option<CompareFilter>, findings: Findings<'_>) -> bool {
    if kind == Some(CompareFilter::Findings) {
        match findings {
            Findings::Pending => {
                ui.add(SkeletonRows::new(SKELETON_ROWS).waiting_for(CHECKING));
                return false;
            }
            // The reason is above
            Findings::Failed(_) => return false,
            Findings::Known { .. } => {}
        }
    }
    let clear = EmptyAction::new(CLEAR, "Clear the filters", "Show every change again");
    let empty = EmptyState::new("No change matches the filters").action(clear);
    empty.show(ui).clicked.is_some()
}

/// What is awaited while the findings are not known
const CHECKING: &str = "Checking the older revision";

/// The rows that show, `shown` of the changes, under the heads of their boards and kinds. A design of one board has no
/// head for it. Without heads of the kinds, on a page filtered by one, nothing is folded.
fn board_lines<'a>(
    changes: &'a Changes,
    shown: &[usize],
    folded: &[Group],
    (text, filter): &(String, Option<CompareFilter>),
) -> Vec<Line<'a>> {
    let has_boards = changes.boards.len() > 1;
    let is_all = filter.is_none() && text.trim().is_empty();
    let mut lines = Vec::new();
    for (at, board) in changes.boards.iter().enumerate() {
        let rows: Vec<&Row> = shown
            .iter()
            .map(|i| &changes.rows[*i])
            .filter(|row| row.board == at)
            .collect();
        // One without a change says so, unless a filter may be why
        if has_boards && (is_all || !rows.is_empty()) {
            lines.push(Line::Board(at, rows.is_empty()));
        }
        if filter.is_some() {
            lines.extend(rows.into_iter().map(Line::Row));
            continue;
        }
        for kind in CompareFilter::ALL {
            let of_kind = rows.iter().filter(|row| row.kind == kind);
            let of_kind: Vec<&Row> = of_kind.copied().collect();
            if of_kind.is_empty() {
                continue;
            }
            let group = Group {
                board: has_boards.then(|| board.clone()),
                kind,
            };
            let is_folded = folded.contains(&group);
            lines.push(Line::Head(group, of_kind.len().to_string(), is_folded));
            if !is_folded {
                lines.extend(of_kind.into_iter().map(Line::Row));
            }
        }
    }
    lines
}

/// The findings under their head, which is there from the start: it says how far their comparison is
fn finding_lines<'a>(
    findings: Findings<'a>,
    shown: &[usize],
    folded: &[Group],
    (text, filter): &(String, Option<CompareFilter>),
) -> Vec<Line<'a>> {
    let rows = findings.rows();
    let mut lines = Vec::new();
    let group = Group {
        board: None,
        kind: CompareFilter::Findings,
    };
    let is_folded = filter.is_none() && folded.contains(&group);
    // A text that no finding has hides the head, once the findings are known
    let is_known = matches!(findings, Findings::Known { .. });
    let is_told = !is_known || text.trim().is_empty() || !shown.is_empty();
    if filter.is_none() && is_told {
        let count = match findings {
            Findings::Pending => "checking the older revision".to_owned(),
            Findings::Failed(_) => "not known".to_owned(),
            Findings::Known { is_old: true, .. } => format!("{}, checking again", shown.len()),
            Findings::Known { .. } => shown.len().to_string(),
        };
        lines.push(Line::Head(group, count, is_folded));
    }
    if !is_folded {
        lines.extend(shown.iter().map(|at| Line::Row(&rows[*at])));
    }
    lines
}

/// Whether `test` holds for the items of the open design a row is about
fn is(row: &Row, test: impl FnOnce(&[ItemRef]) -> bool) -> bool {
    row.found.as_ref().is_some_and(|found| test(found.items()))
}

/// The name of a board over its groups
fn board_head(row: &mut TableRow<'_, '_>, name: &str, is_same: bool) {
    row.col(|ui| {
        let ink = ui.tokens().colors.title;
        let label = Label::new(RichText::new(name).strong().color(ink)).truncate();
        ui.add(label.show_tooltip_when_elided(false))
            .on_hover_text(format!("Board {name}"));
    });
    row.col(|ui| {
        if is_same {
            ui.muted_label("no net, part or BOM line changed");
        }
    });
    for _ in 2..COLUMNS.len() {
        row.col(|_| {});
    }
}

/// The head of a group; whether it was clicked, to fold its rows away or show them
fn head(row: &mut TableRow<'_, '_>, (group, count): (&Group, &str), is_folded: bool) -> bool {
    let mut is_clicked = false;
    row.col(|ui| {
        let ink = ui.tokens().colors.title;
        let (sign, action) = match is_folded {
            true => (ph::CARET_RIGHT, "Show"),
            false => (ph::CARET_DOWN, "Fold"),
        };
        let title = format!("{}  {count}", group.kind.title());
        let text = draw::with_icon(ui, (Side::Before, sign), &title, ink);
        let button = ui.add(Button::new(text).frame(false)).on_hover_ui(|ui| {
            ui.label(group.kind.help());
            ui.muted_label(match is_folded {
                true => "Click: show its rows",
                false => "Click: fold its rows away",
            });
        });
        let said = format!("{action} {}: {count}", group.title());
        button.widget_info(|| WidgetInfo::labeled(Role::Button, true, &said));
        is_clicked = button.clicked();
    });
    for _ in 1..COLUMNS.len() {
        row.col(|_| {});
    }
    is_clicked
}

fn change_row(row: &mut TableRow<'_, '_>, focus: &Focus, change: &Row, out: &mut Vec<Request>) {
    row.set_selected(is(change, |items| focus.selects(items)));
    row.set_hovered(is(change, |items| focus.hovers(items)));
    row.col(|ui| {
        if let Some(severity) = change.severity {
            severity_sign(ui, severity);
        }
        name(ui, focus, change, out);
    });
    row.col(|ui| {
        let (tone, help) = match change.change {
            Change::Moved => (Tone::Neutral, "Pins that went from one net to another"),
            Change::Added => (Tone::Accent, "Only the open design has it"),
            Change::Removed => (Tone::Off, "Only the older revision has it"),
            Change::Renamed => (
                Tone::Neutral,
                "It has another name; what else changed stands beside",
            ),
            Change::Changed => (Tone::Neutral, "Both have it, and it is not the same"),
        };
        ui.badge(change.change.word(), tone, help);
        if !change.what.is_empty() {
            list(ui, &change.what);
        }
    });
    row.col(|ui| side(ui, &change.before, why_nothing_before(change)));
    row.col(|ui| side(ui, &change.now, why_nothing_now(change)));
    // A click beside the name is one on the row's item, as in the list of the Findings page
    if let Some(found) = &change.found
        && row.response().clicked()
    {
        out.push(Request::Select(found.items().to_vec()));
    }
}

fn severity_sign(ui: &mut Ui, severity: Severity) {
    let sign = ui.scope(|ui| sign::sign(ui, severity));
    let response = sign.response.on_hover_text(sign::help(severity));
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, severity.name()));
}

fn name(ui: &mut Ui, focus: &Focus, change: &Row, out: &mut Vec<Request>) {
    if let Some(found) = &change.found {
        draw::name(ui, focus, &found.named, &found.members, out);
        return;
    }
    let label = Label::new(&change.name)
        .truncate()
        .show_tooltip_when_elided(false);
    ui.add(label).on_hover_ui(|ui| {
        ui.label(&change.name);
        if let Some(why) = change.why_not_found() {
            ui.muted_label(why);
        }
    });
}

/// The texts in a line, cut to the room there is, all of them on hover
fn list(ui: &mut Ui, texts: &[String]) {
    let text = texts.join(", ");
    let label = Label::new(&text).truncate().show_tooltip_when_elided(false);
    ui.add(label).on_hover_text(text);
}

fn side(ui: &mut Ui, texts: &[String], why_none: &str) {
    if texts.is_empty() {
        draw::text_or_dash(ui, None, why_none);
        return;
    }
    list(ui, texts);
}

fn why_nothing_before(change: &Row) -> &'static str {
    match (change.kind, change.change) {
        (CompareFilter::Findings, _) => {
            "The older revision does not have this finding, or waives it"
        }
        (CompareFilter::Nets, Change::Removed) => {
            "Its pins went to other nets: their rows say which"
        }
        (_, Change::Added) => "The older revision does not have it",
        (_, Change::Removed) => "The comparison does not tell what the part was",
        (_, Change::Renamed | Change::Moved | Change::Changed) => "Nothing is gone",
    }
}

fn why_nothing_now(change: &Row) -> &'static str {
    match (change.kind, change.change) {
        (CompareFilter::Findings, _) => "The open design does not have this finding, or waives it",
        (CompareFilter::Nets, Change::Added) => {
            "Its pins came from other nets: their rows say which"
        }
        (_, Change::Added) if change.found.is_none() => {
            "Several parts have this designator: which one is new is not known"
        }
        (_, Change::Added) => "The schematic gives no value",
        (_, Change::Removed) => "The open design does not have it",
        (_, Change::Renamed | Change::Moved | Change::Changed) => "Nothing is new",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::compare::findings::FindingRows;

    /// What the head of the findings says; `None` when there is no head
    fn told(findings: Findings<'_>, text: &str) -> Option<String> {
        let lines = finding_lines(findings, &[], &[], &(text.to_owned(), None));
        lines.into_iter().find_map(|line| match line {
            Line::Head(_, count, _) => Some(count),
            Line::Board(..) | Line::Row(_) => None,
        })
    }

    #[test]
    fn a_filter_by_text_does_not_hide_that_the_findings_are_not_known() {
        let checking = "checking the older revision";
        for text in ["", "R1"] {
            assert_eq!(told(Findings::Pending, text).as_deref(), Some(checking));
            let failed = told(Findings::Failed("no file"), text);
            assert_eq!(failed.as_deref(), Some("not known"));
        }
    }

    #[test]
    fn a_text_that_no_finding_has_hides_their_head() {
        let answer = Arc::new(Some(Ok(FindingRows::default())));
        let found = FindingRows::default();
        let of = |is_old| Findings::Known {
            answer: &answer,
            found: &found,
            is_old,
        };
        assert_eq!(told(of(false), "R1"), None);
        assert_eq!(told(of(false), "").as_deref(), Some("0"));
        assert_eq!(told(of(true), "").as_deref(), Some("0, checking again"));
    }
}
