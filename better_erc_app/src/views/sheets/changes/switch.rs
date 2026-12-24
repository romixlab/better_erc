//! The switch that shows what changed on the sheet.

use super::{Known, NOT_COMPARED, SheetMarks};
use better_erc::workspace::ItemRef;
use egui::{Button, Ui};
use std::sync::Arc;

/// What the marks are and how to tell them apart
const HELP: &str = "Mark what is new (solid, plus), changed (dashed, zigzag) and gone (dotted, minus) since the \
                    revision chosen on the Compare page: parts, wires, buses, labels, junctions, no-connect flags, sheets \
                    and net classes.";
/// What a place without a mark does not say
const NOT_MARKED: &str = "Not marked, and not counted in the tree: a thing that only moved, texts and graphics, the title \
                          block, and the rules of a net class.";
const NOT_CHOSEN: &str =
    "No revision is chosen. Choose one on the Compare page to see here what changed since then.";

/// The marks of the sheet on screen, and whether they are shown
pub(in crate::views::sheets) struct Switch<'a> {
    pub(in crate::views::sheets) known: &'a Known,
    pub(in crate::views::sheets) sheet: &'a ItemRef,
    /// Kept by the page
    pub(in crate::views::sheets) is_off: &'a mut bool,
}

impl Switch<'_> {
    /// The marks to draw; `None` while they are off or not known
    pub(in crate::views::sheets) fn marks(&self) -> Option<&Arc<SheetMarks>> {
        self.known.marks(self.sheet).filter(|_| !*self.is_off)
    }

    /// Why there is nothing to switch
    fn cannot(&self) -> Option<String> {
        match self.known {
            Known::NotChosen => Some(NOT_CHOSEN.to_owned()),
            Known::Failed(..) => self.known.failure(),
            Known::Sheets(_, changes) if changes.of(self.sheet).is_none() => {
                Some(NOT_COMPARED.to_owned())
            }
            Known::Reading(_) | Known::Sheets(..) => None,
        }
    }

    pub(in crate::views::sheets) fn show(&mut self, ui: &mut Ui) {
        let cannot = self.cannot();
        let is_shown = cannot.is_none() && !*self.is_off;
        let button = Button::selectable(is_shown, "Changes");
        let button = ui.add_enabled(cannot.is_none(), button);
        let button = match cannot {
            Some(why) => button.on_disabled_hover_text(why),
            None => button.on_hover_ui(|ui| {
                ui.set_max_width(ui.spacing().tooltip_width);
                ui.label(HELP);
                ui.label(NOT_MARKED);
                for line in self.known.about(self.sheet) {
                    ui.label(line);
                }
            }),
        };
        if button.clicked() {
            *self.is_off = !*self.is_off;
        }
    }
}
