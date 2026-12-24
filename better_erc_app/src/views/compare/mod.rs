//! What changed between two revisions of a design (VIEW-50): nets, parts, BOM lines and findings. This file has the
//! widget and what it keeps, `toolbar.rs` the choice of the revision, `panel.rs` the page's panel and its filter,
//! `query.rs` what both ask, `rows.rs` the changes as rows, `nets.rs` those of the nets, `findings.rs` those of the
//! findings, `open.rs` the items of the open design they name, `table.rs` how they are drawn.

mod findings;
mod nets;
mod open;
pub(crate) mod panel;
mod query;
mod rows;
mod table;
mod toolbar;

pub use findings::FindingRows;
pub use panel::CompareFilter;
pub use query::{CompareFindingsQuery, CompareQuery};
pub use rows::Change as RowChange;

use crate::draw::{self, Filtered};
use crate::session::{Reply, Request, Session, ViewScope};
use better_erc::diff::revision::Revision;
use better_erc::workspace::{ProjectInfo, ProjectName, Scope};
use findings::Findings;
use rows::{Changes, Why};
use table::Table;
use toolbar::Choice;
use ve_app::prelude::*;
use ve_theme::props::notice;
use ve_theme::{EmptyAction, EmptyState, Tone};

/// What the rows are called in the texts of the empty and loading states
const WHAT: &str = "changes";
const LAST: &str = "last";
const AGAIN: &str = "again";

/// What changed from an older revision to the open design
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CompareView {
    scope: ViewScope,
    /// The filter by text
    text: String,
    #[serde(skip)]
    table: Table,
    #[serde(skip)]
    choice: Choice,
}

/// The project `scope` is about, when it is open
fn open_project<'a>(scope: &'a Scope, projects: &[ProjectInfo]) -> Option<&'a ProjectName> {
    let project = scope.project()?;
    projects
        .iter()
        .any(|p| p.name == *project)
        .then_some(project)
}

/// Says why there is no project to compare: none is open, or all of them are chosen at once
fn without_project(
    ui: &mut Ui,
    (projects, scope): (&[ProjectInfo], &Scope),
    out: &mut Vec<Request>,
) {
    if scope.project().is_none() && !projects.is_empty() {
        let _nothing_to_click = EmptyState::new("Choose one project")
            .text("One design at a time is compared with an older revision of it: pick it in the list above.")
            .show(ui);
        return;
    }
    let nothing: Reply<()> = Reply {
        value: None,
        pending: false,
        error: None,
    };
    draw::content(ui, (projects, scope), (WHAT, &nothing), out, |_, _, _| {});
}

/// A revision in a line: another design by the name of its file or folder
fn revision_name(revision: &Revision) -> String {
    match revision {
        Revision::Path(path) => path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned(),
        Revision::Git(revision) => revision.clone(),
    }
}

#[typetag::serde(name = "compare")]
impl Widget for CompareView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Compare"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = &self.scope.of(&focus);
        let project = open_project(scope, &projects);
        let old = session.compared_with(scope);
        let asked = project.zip(old.clone());
        let compared = asked.map(|(project, old)| query::compared(&session, project, old));
        let findings = compared.as_ref().map(|c| Findings::of(&c.findings));

        let filter = session.filters(scope).compare;
        let page = Filtered {
            scope,
            current: filter.as_ref(),
        };

        let mut out = Vec::new();
        self.choice.take(&mut out);
        ui.push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                let from = (project, old.as_ref());
                toolbar::revision(ui, &session, from, &mut self.choice, &mut out);
            });
            ui.horizontal_wrapped(|ui| {
                let changes = compared.as_ref().and_then(|c| c.changes.value.as_deref());
                let total = findings::total(changes, findings);
                self.table.filter(ui, &mut self.text, total);
                page.chip(ui, &mut out);
                draw::scope_picker(ui, &mut self.scope, &session);
            });
            let about = (projects.as_slice(), scope);
            let Some(project) = project else {
                return without_project(ui, about, &mut out);
            };
            let (Some(old), Some(compared), Some(findings)) = (&old, &compared, findings) else {
                return choose_one(ui, project, &mut out);
            };
            draw::content(
                ui,
                about,
                (WHAT, &compared.changes),
                &mut out,
                |ui, answer, out| match &**answer {
                    Some(Ok(changes)) => {
                        boards_apart(ui, changes);
                        if let Findings::Known { found, .. } = findings
                            && changes.rows.is_empty()
                            && found.rows.is_empty()
                        {
                            return same(ui, old, (changes, found.same));
                        }
                        let from = (answer, changes, findings);
                        (self.table).show(ui, (&focus, page), from, &mut self.text, out);
                    }
                    Some(Err(why)) => failed(ui, project, (old, &why.to_string()), out),
                    None => {}
                },
            );
        });
        self.table.own(&out);
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The nets, parts and BOM lines that changed from an older revision to the open design, and the \
                    findings that are new or gone. The older revision is a commit, branch or tag of the design's git \
                    repository, or another file or folder."
                .into(),
            ..FrameSpec::default()
        }
    }
}

/// No revision is chosen yet
fn choose_one(ui: &mut Ui, project: &ProjectName, out: &mut Vec<Request>) {
    let last = EmptyAction::new(
        LAST,
        "Compare with the last commit",
        "Compare the open files with the last commit of their git repository",
    );
    let shown = EmptyState::new(format!("Compare {project} with another revision"))
        .text(
            "The nets, parts, BOM lines and findings that changed show here. Above, type a commit, branch or tag of \
             the design's git repository, or pick another file or folder.",
        )
        .action(last)
        .show(ui);
    if shown.clicked.is_some() {
        let last = Some(toolbar::last_commit());
        out.push(Request::CompareWith(project.clone(), last));
    }
}

/// Says which linked boards have no rows, and why
fn boards_apart(ui: &mut Ui, changes: &Changes) {
    for apart in &changes.apart {
        let board = &apart.board;
        let (tone, text) = match &apart.why {
            Why::New => (
                Tone::Accent,
                format!("{board} is a new linked board: the older revision does not have it."),
            ),
            Why::Gone => (
                Tone::Warn,
                format!("{board} is not linked any more: only the older revision has it."),
            ),
            Why::Failed(why) => (Tone::Crit, format!("{board} cannot be compared. {why}")),
        };
        notice(ui, tone, text);
    }
}

/// Both revisions are the same in what is compared: `findings` both have
fn same(ui: &mut Ui, old: &Revision, (changes, findings): (&Changes, usize)) {
    let old = revision_name(old);
    let title = match changes.apart.is_empty() {
        true => format!("Nothing changed since {old}"),
        false => format!("Nothing changed on the boards that both have since {old}"),
    };
    let boards = match changes.boards.as_slice() {
        [] | [_] => String::new(),
        boards => format!(" Boards compared: {}.", boards.join(", ")),
    };
    let _nothing_to_click = EmptyState::new(title)
        .text(format!(
            "Nets with the same pins, name and class: {}. No part and no BOM line is different. Findings in both: \
             {findings}, none new and none gone.{boards}",
            changes.same_nets
        ))
        .show(ui);
}

/// The revisions could not be compared
fn failed(
    ui: &mut Ui,
    project: &ProjectName,
    (old, why): (&Revision, &str),
    out: &mut Vec<Request>,
) {
    let title = format!("{project} cannot be compared with {}", revision_name(old));
    let again = EmptyAction::new(AGAIN, "Try again", "Read both revisions again");
    let shown = EmptyState::new(title).text(why).action(again).show(ui);
    if shown.clicked.is_some() {
        out.push(Request::Reload(project.clone()));
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Compare",
    group_path: "",
    tags: &["diff", "revision", "git", "change"],
    spawn_fn: || Box::<CompareView>::default(),
});
