//! The canvas: the sheet with pan by drag, zoom to the pointer by wheel, and fit; the tool in use, and what it does.

use super::changes::{Change, Switch};
use super::editing::Editing;
use super::events;
use super::facts::FactsQuery;
use super::hit::SheetHits;
use super::inks::paint;
use super::layers::{Layers, Showing};
use super::reveal::Reveal;
use super::scene::SheetScene;
use super::snaps::SheetSnaps;
use super::toolbar::Toolbar;
use super::{SheetsFilter, follow, marks, tooltip};
use crate::session::{Focus, Request, Session};
use better_erc::edit::tools::{MoveTool, SelectTool};
use better_erc::edit::{Effect, Event, Grid, HitTest, Surroundings, Tool};
use better_erc::workspace::{ItemRef, Scope};
use egui::{PointerButton, Sense, Ui, WidgetInfo, WidgetType};
use paint_canvas::PanWith;
use std::collections::BTreeMap;
use std::sync::Arc;
use ve_graph::canvas::Overlay;
use ve_theme::UiExt;

/// Nanometres in a screen point at zoom 1: a point is 1/96 inch
const POINT: f64 = 25_400_000.0 / 96.0;
/// From a large sheet in a small tile to a single pin over all of it
const ZOOMS: std::ops::RangeInclusive<f64> = 0.02..=40.0;

/// What the canvas keeps between frames
#[derive(Default)]
pub(super) struct Canvas {
    /// Where each sheet was left, so that going back to one shows the same place
    places: BTreeMap<ItemRef, paint_canvas::Canvas>,
    /// The sheet of the last frame
    shown: Option<ItemRef>,
    layers: Layers,
    toolbar: Toolbar,
    editing: Editing,
    reveal: Reveal,
    controls: Overlay,
}

impl Canvas {
    /// Draws the sheet over all the room there is
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        (session, scope): (&Session, &Scope),
        (scene, mut changes): (&Arc<SheetScene>, Switch<'_>),
        out: &mut Vec<Request>,
    ) {
        let sense = Sense::click_and_drag();
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), sense);
        let sheet = &scene.drawing.sheet;
        let name = format!("Sheet {}", sheet.name);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, &name));
        if !ui.is_rect_visible(rect) {
            return;
        }
        if self.shown.as_ref() != Some(&sheet.item) {
            self.toolbar.tool().cancel();
            self.shown = Some(sheet.item.clone());
        }
        self.editing.follow(ui, &response, (session, scene), out);
        follow::prepare(session, scope);
        let focus = session.focus();
        let place = self.places.entry(sheet.item.clone());
        let place = place.or_insert_with(|| paint_canvas::Canvas::new(POINT, ZOOMS));
        self.reveal.follow(place, rect.size(), (scene, &focus));
        let uses_drag = self.toolbar.tool().uses_drag();
        let pan_with = match uses_drag {
            true => PanWith::MiddleDrag,
            false => PanWith::AnyDrag,
        };
        let sight = place.look(ui, &response, scene.bounds(), pan_with);
        let zoom = place.zoom();

        let marks = marks::of(session, scope, scene);
        let on = SheetHits {
            scene,
            marks: &marks,
        };
        // Another button or Escape ends a drag too, and the tool gets no end then
        if uses_drag && response.drag_stopped() && !response.drag_stopped_by(PointerButton::Primary)
        {
            self.toolbar.tool().cancel();
        }
        for event in events::of(ui, &response, &sight, self.toolbar.tool()) {
            self.event(event, (session, scope, &focus), on, out);
        }

        let painter = ui.painter_at(rect);
        sight.paint(&painter, "sheet", &scene.picture, paint(scene.inks.ground));
        let changed = changes.marks().cloned();
        let showing = Showing {
            session,
            scope,
            scene,
            focus: &focus,
            marks: &marks,
            changes: changed.as_ref(),
            preview: &self.toolbar.tool().preview(),
        };
        self.layers.paint(&painter, &sight, &showing);

        let mut is_fit = false;
        let (toolbar, editing) = (&mut self.toolbar, &mut self.editing);
        let controls = |ui: &mut Ui| {
            toolbar.show(ui, (session, &mut *editing), out);
            changes.show(ui);
            is_fit = ui
                .button("Fit")
                .on_hover_text("Show the whole sheet")
                .clicked();
            ui.muted_label(format!("{:.0} %", zoom * 100.0))
                .on_hover_text("Drag to move the sheet, turn the wheel to zoom at the pointer");
        };
        let id = response.id;
        self.controls
            .show(ui, rect, id, Some(controls), String::new(), &[]);
        if is_fit && let Some(place) = self.places.get_mut(&sheet.item) {
            place.fit();
            ui.ctx().request_repaint();
        }
        if response.hovered() {
            let at = response
                .hover_pos()
                .map(|p| super::shapes::place(sight.to_world(p)));
            let reach = events::reach(&sight);
            let hit = at.and_then(|at| on.hit(at, reach));
            let under = at.map(|at| on.under(at)).unwrap_or_default();
            let changed = changed.iter().zip(at);
            let changed = changed.flat_map(|(c, at)| c.at((at, reach), &under));
            let changed: Vec<&Change> = changed.collect();
            let why = hit
                .as_ref()
                .and_then(|h| super::layers::reason(session, scope, &h.items));
            let known = hit.as_ref().filter(|h| !h.items.is_empty());
            let facts = known.and_then(|h| {
                let about = FactsQuery(h.items.to_vec());
                session.ask(scope, &about).value
            });
            let facts = facts.as_deref();
            tooltip::show(&response, hit.as_ref(), why.as_deref(), &changed, facts);
        }
    }

    /// Gives an event to the tool, and does what it wants
    fn event(
        &mut self,
        event: Event,
        (session, scope, focus): (&Session, &Scope, &Focus),
        on: SheetHits<'_>,
        out: &mut Vec<Request>,
    ) {
        // A double click is a wire's end or a second label to the other tools, and one with Ctrl or Shift is two
        // changes of the selection
        let opens = [SelectTool.name(), MoveTool::default().name()];
        if let Event::DoubleClick(p) = event
            && opens.contains(&self.toolbar.tool().name())
            && !(p.modifiers.ctrl || p.modifiers.shift)
            && let Some(hit) = on.hit(p.at, p.reach)
        {
            if let Some((sheet, items)) = follow::linked(session, scope, (on.scene, &hit)) {
                out.push(Request::Filter(scope.clone(), SheetsFilter(sheet).into()));
                out.push(Request::Select(items));
                return;
            }
            if let Some(why) = follow::refused(session, scope, &hit) {
                out.push(Request::Refuse(why));
                return;
            }
        }
        let around = Surroundings {
            hits: &on,
            snaps: &SheetSnaps { scene: on.scene },
            grid: Grid::default(),
            selection: &focus.selection,
        };
        for effect in self.toolbar.event(event, &around, &self.editing) {
            match effect {
                Effect::Select(items) => {
                    self.reveal.is_own();
                    out.push(Request::Select(items.to_vec()));
                }
                Effect::Toggle(items) => {
                    self.reveal.is_own();
                    out.push(Request::Toggle(items.to_vec()));
                }
                Effect::Hover(items) => out.push(Request::Hover(items.to_vec())),
                Effect::Open(sheet) => {
                    out.push(Request::Filter(scope.clone(), SheetsFilter(sheet).into()));
                }
                Effect::Apply { name, operation } => {
                    self.editing.apply(session, (&name, &operation), out);
                }
                Effect::Refuse(why) => out.push(Request::Refuse(why)),
                Effect::Finish => self.toolbar.finish(),
            }
        }
    }
}
