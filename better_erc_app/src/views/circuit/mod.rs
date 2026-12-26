//! The circuit inside a chip in a tile of its own (VIEW-64), larger than in the inspector: of the selected chip, or of the
//! last one while something else is selected. `picture.rs` draws it, here and in the inspector.

pub(crate) mod picture;

use crate::draw;
use crate::session::{Query, Reply, Session};
use better_erc::workspace::query::{CircuitPicture, Named, Selection};
use better_erc::workspace::{ItemRef, Scope};
use picture::Place;
use std::sync::Arc;
use ve_app::prelude::*;
use ve_theme::EmptyState;

/// What the answer is called in the texts of the empty and loading states
const WHAT: &str = "circuit";

/// The picture of the circuit inside one chip
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CircuitView {
    /// The chip shown last
    chip: Option<ItemRef>,
    #[serde(skip)]
    last: Option<Arc<Option<Chip>>>,
}

impl CircuitView {
    /// A view that starts with this chip
    pub(crate) fn of(chip: ItemRef) -> CircuitView {
        CircuitView {
            chip: Some(chip),
            last: None,
        }
    }
}

/// The picture of the first of these items that is a chip with a known circuit
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct CircuitQuery(Vec<ItemRef>);

#[derive(Debug)]
struct Chip {
    named: Named,
    /// The entry of the part file that holds the circuit
    entry: String,
    picture: CircuitPicture,
}

impl Query for CircuitQuery {
    type Answer = Option<Chip>;

    fn run(&self, on: &Selection) -> Option<Chip> {
        self.0.iter().find_map(|item| {
            let facts = on.circuit_facts(item)?.ok()?;
            Some(Chip {
                named: on.part(item)?.row.part,
                entry: facts.entry,
                picture: facts.picture?,
            })
        })
    }
}

#[typetag::serde(name = "circuit")]
impl Widget for CircuitView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Chip circuit"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let items = focus.selection.iter().chain(&self.chip).cloned().collect();
        let scope = Scope::Workspace;
        let chip: Reply<Option<Chip>> = session
            .ask(&scope, &CircuitQuery(items))
            .or_last(&mut self.last);
        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &chip),
                &mut out,
                |ui, chip, out| {
                    let Some(chip) = &**chip else {
                        let _nothing_to_click = EmptyState::new("No chip with a known circuit")
                            .text("Select a chip whose part file describes the circuit inside it.")
                            .show(ui);
                        return;
                    };
                    self.chip = Some(chip.named.item.clone());
                    picture::show(ui, &chip.entry, &chip.picture, Place::Tile, |ui| {
                        draw::name(ui, &focus, &chip.named, &[], out);
                        ui.label(chip.entry.as_str());
                    });
                },
            );
        });
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The circuit inside the selected chip, in the state shown. While something else is selected, the last \
                    chip stays. A drag moves the picture, the wheel zooms, and a double click or Fit shows all of it. A \
                    click on the header of equal channels draws each of them."
                .into(),
            ..FrameSpec::default()
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Chip circuit",
    group_path: "",
    tags: &["circuit", "chip", "inside", "switch", "channel"],
    spawn_fn: || Box::<CircuitView>::default(),
});
