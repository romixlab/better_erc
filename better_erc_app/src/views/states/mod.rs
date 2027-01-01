//! The states of the product: its switches with what each takes down, every rail in the state now, and the named states
//! side by side. `query.rs` has what is asked, `list.rs` and `table.rs` what is drawn, `edit.rs` the dialog of a named
//! state, `selector.rs` the bottom bar's choice of the state.

mod edit;
mod list;
mod query;
mod selector;
mod table;
pub(crate) mod words;

pub(crate) use selector::{SELECTOR, Selector, items as selector_items};

use crate::draw;
use crate::session::{Focus, Reply, Request, Session, ViewScope};
use better_erc::checks::project_file::StateDef;
use better_erc::workspace::states::StateTable;
use edit::Draft;
use egui::ScrollArea;
use query::{ProjectStates, StatesQuery, TablesQuery};
use ve_app::prelude::*;
use ve_theme::props::filter_field;
use ve_theme::{ActionButton, UiExt};

/// What the answers are called in the texts of the empty and loading states
const WHAT: &str = "states";
/// What the checks have of the states and switches below it
const CHECKED: &str = "The checks run in these states only. The switches are for looking: \"Save as a state…\" brings them to \
                       the checks.";
const FILTER_WIDTH: f32 = 220.0;

/// The switches, the named states and the rails of the scope's projects
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StatesView {
    scope: ViewScope,
    /// The text the switches and rails are filtered by
    filter: String,
    #[serde(skip)]
    dialog: StateDialog,
}

/// The dialog that writes a named state
#[derive(Debug, Default)]
struct StateDialog {
    /// The state being written; `None` while the dialog is closed
    draft: Option<Draft>,
    /// How many times it was opened
    openings: u64,
}

#[typetag::serde(name = "states")]
impl Widget for StatesView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "States"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let states = session.ask(&scope, &StatesQuery);
        let tables = session.ask(&scope, &TablesQuery);

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                draw::scope_picker(ui, &mut self.scope, &session);
                let size = egui::vec2(FILTER_WIDTH, ui.spacing().interact_size.y);
                ui.allocate_ui(size, |ui| {
                    filter_field(ui, &mut self.filter, "Filter the switches and rails");
                });
            });
            let mut asked = None;
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &states),
                &mut out,
                |ui, states, out| {
                    let text = self.filter.as_str();
                    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        for of in states.iter() {
                            if states.len() > 1 {
                                ui.heading(of.project.as_str());
                            }
                            let draft = ui.push_id(&of.project, |ui| {
                                project(ui, &focus, (of, &tables, text), out)
                            });
                            asked = asked.take().or(draft.inner);
                        }
                    });
                },
            );
            self.dialog.show(ui, (asked, &states), &mut out);
        });
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The states of the product: the linked boards, the sources and the supplies to switch, what each \
                    takes down, and every rail in the state now. A state can be named in the project file, and the \
                    named states stand side by side."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl StateDialog {
    fn show(
        &mut self,
        ui: &Ui,
        (asked, states): (Option<Draft>, &Reply<Vec<ProjectStates>>),
        out: &mut Vec<Request>,
    ) {
        if let Some(draft) = asked {
            self.openings += 1;
            self.draft = Some(draft.opened(ui.scope_id(), self.openings));
        }
        let Some(draft) = self.draft.take() else {
            return;
        };
        let known = states.value.as_deref().map_or(&[][..], Vec::as_slice);
        // A project closed meanwhile takes the dialog with it
        let of = known.iter().find(|p| p.project == *draft.project());
        self.draft = of.and_then(|of| draft.show(ui.ctx(), (of, states.pending), out));
    }
}

/// Draws all of a project; the named state a person wants to write, when they ask to
fn project(
    ui: &mut Ui,
    focus: &Focus,
    (of, tables, text): (&ProjectStates, &Reply<Vec<StateTable>>, &str),
    out: &mut Vec<Request>,
) -> Option<Draft> {
    ui.section_header(
        "States",
        "Off and All on, which every project has, then the states the project file names",
    );
    ui.muted_label(CHECKED);
    let draft = named_states(ui, of, out);
    list::switches(ui, focus, (of, text), out);
    let now = words::state(&of.state);
    ui.section_header(
        format!("Rails now: {now}"),
        "Every rail in the state now. A click on one selects it in every view.",
    );
    list::rails(ui, focus, (of, text), out);
    ui.section_header(
        "States side by side",
        "The rails in Off, in All on and in each named state",
    );
    if let Some(error) = &tables.error {
        ui.label(format!("The states cannot be compared: {error}"));
    }
    let Some(known) = &tables.value else {
        if tables.pending {
            ui.muted_label("Comparing the states…");
        }
        return draft;
    };
    let of_project: Vec<_> = known.iter().filter(|t| t.project == of.project).collect();
    for (at, table) in of_project.iter().enumerate() {
        if of_project.len() > 1 {
            ui.horizontal(|ui| {
                draw::board_mark_named(ui, &of.project, &table.board);
                ui.muted_label(&table.board);
            });
        }
        ui.push_id(at, |ui| table::compare(ui, focus, (table, text), out));
    }
    draft
}

fn named_states(ui: &mut Ui, of: &ProjectStates, out: &mut Vec<Request>) -> Option<Draft> {
    let mut draft = None;
    list::given(ui, of, out);
    for named in &of.named {
        ui.horizontal_wrapped(|ui| {
            list::named(ui, (&of.project, &of.state), named, out);
            let edit = ActionButton::new(
                format!("Edit {}…", named.name),
                "Changes or removes the state in the project file",
            );
            if ui.add(edit).clicked() {
                draft = Some(Draft::of(of, &named.name, &named.def));
            }
            list::problems(ui, named);
            list::description(ui, named);
        });
    }
    let save = ActionButton::new(
        "Save as a state…",
        "Names the switches as they are now in the project file. The dialog can state more, such as a voltage in sleep.",
    );
    if ui.add(save).clicked() {
        // A copy of a named state keeps the voltages it states
        let chosen = of
            .named
            .iter()
            .find(|n| of.state.name.as_ref() == Some(&n.name));
        let def = match chosen {
            Some(named) => StateDef {
                description: None,
                ..named.def.clone()
            },
            None => StateDef::of(&of.state.changed),
        };
        draft = Some(Draft::new(of, &def));
    }
    draft
}

inventory::submit!(WidgetInfo {
    base_title: "States",
    group_path: "",
    tags: &["state", "switch", "supply", "source", "detached", "sleep"],
    spawn_fn: || Box::<StatesView>::default(),
});
