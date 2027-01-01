//! The rails in Off, in All on and in each named state, side by side.

use super::query::has;
use super::words;
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::workspace::states::StateTable;
use egui::{Align, Layout, ScrollArea, Ui};
use egui_extras::{Column, TableBuilder};
use ve_device::Number;
use ve_theme::UiExt;

const ROW_HEIGHT: f32 = 22.0;
const RAIL_WIDTH: f32 = 200.0;
/// Room for whether a rail is on and its voltage
const STATE_WIDTH: f32 = 130.0;

/// Draws the table of one circuit; `text` filters its rails
pub(super) fn compare(
    ui: &mut Ui,
    focus: &Focus,
    (table, text): (&StateTable, &str),
    out: &mut Vec<Request>,
) {
    let shown: Vec<_> = table
        .rails
        .iter()
        .filter(|r| has(&r.net.name, text))
        .collect();
    if shown.is_empty() {
        ui.muted_label(match table.rails.is_empty() {
            true => "No rails",
            false => "None that the filter leaves",
        });
        return;
    }
    ScrollArea::horizontal().id_salt("states").show(ui, |ui| {
        TableBuilder::new(ui)
            .edge_margin(crate::draw::TABLE_EDGE)
            .id_salt("states")
            .striped(true)
            .vscroll(false)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(
                Column::initial(RAIL_WIDTH)
                    .at_least(60.0)
                    .clip(true)
                    .resizable(true),
            )
            .columns(
                Column::initial(STATE_WIDTH)
                    .at_least(60.0)
                    .clip(true)
                    .resizable(true),
                table.states.len(),
            )
            .header(ROW_HEIGHT, |mut header| {
                header.col(|ui| {
                    ui.muted_label("Rail")
                        .on_hover_text("Click: select it in every view");
                });
                for state in &table.states {
                    header.col(|ui| {
                        let name = words::state(state);
                        let changed = words::all_changed(&state.changed);
                        let title = ui.add(egui::Label::new(&name).truncate());
                        title.on_hover_text(if changed.is_empty() { name } else { changed });
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_HEIGHT, shown.len(), |mut row| {
                    let rail = shown[row.index()];
                    row.col(|ui| {
                        draw::name(ui, focus, &rail.net, &[], out);
                    });
                    for (supply, volts) in rail.supplies.iter().zip(&rail.volts) {
                        row.col(|ui| {
                            let Some(supply) = supply else {
                                draw::text_or_dash(ui, None, "Its board is detached in this state");
                                return;
                            };
                            draw::supply(ui, Some(supply));
                            if volts.is_some() {
                                ui.muted_label(Number::volts(*volts).to_string());
                            }
                        });
                    }
                });
            });
    });
}
