//! The picture of the circuit inside a chip (VIEW-63, VIEW-64): it pans, zooms, opens its repeats and says on hover what
//! an element does.

use better_erc::model::geometry::Dir;
use better_erc::workspace::query::{CircuitPicture, WayState};
use circuit_draw::{Colours, ElementState, Fold, Layout, Placed, Side, Sides};
use circuit_model::id::ObjectId;
use egui::{Color32, Id, Response, Sense, Ui, Vec2, WidgetInfo, WidgetType};
use paint_canvas::{Canvas, PanWith, Sight};
use paint_list::{Color, Layer, Typesetter};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::sync::Arc;
use ve_theme::{ActionButton, PLEX_MONO, PLEX_SANS, PLEX_SANS_BOLD, Tokens, UiExt};

/// Millimetres in a screen point at zoom 1: a point is 1/96 inch
const POINT: f64 = 25.4 / 96.0;
const ZOOMS: RangeInclusive<f64> = 0.1..=20.0;
/// The height of the picture, screen points. A higher circuit is drawn smaller, and the person zooms in.
const HEIGHT: RangeInclusive<f32> = 96.0..=360.0;
/// What the canvas leaves free around a fitted drawing, on both sides together
const MARGINS: f32 = 48.0;
/// From one line of a text to the next, over the font size
const LINE_PITCH: f32 = 1.13;
const FIT_HELP: &str =
    "Shows the whole circuit. A drag moves it, and Ctrl with the wheel or a pinch zooms.";

/// The picture as it was drawn last, kept between frames: a layer is drawn again only when it is another one
#[derive(Clone)]
struct Kept {
    of: CircuitPicture,
    colours: Colours,
    /// The repeats that show each channel
    open: BTreeSet<ObjectId>,
    layout: Arc<Layout>,
    lines: Arc<Layer>,
    words: Arc<Layer>,
    canvas: Canvas,
}

impl Kept {
    fn new(of: &CircuitPicture, colours: Colours, open: BTreeSet<ObjectId>) -> Kept {
        let layout = circuit_draw::layout_open(&of.circuit, &sides(of), Some(&of.pins), &open);
        let fonts = [PLEX_SANS, PLEX_SANS_BOLD, PLEX_MONO];
        let mut fonts =
            Typesetter::new(fonts, LINE_PITCH).expect("the app has its fonts in the binary");
        Kept {
            lines: Arc::new(lines(of, &layout, &colours)),
            words: Arc::new(circuit_draw::words(&layout, &mut fonts, &colours)),
            layout: Arc::new(layout),
            of: of.clone(),
            colours,
            open,
            canvas: Canvas::new(POINT, ZOOMS),
        }
    }

    /// This picture for what is shown now. Another state of the same circuit keeps the camera and the open repeats.
    fn follow(kept: Option<Kept>, of: &CircuitPicture, colours: Colours) -> Kept {
        let same = kept.filter(|k| Arc::ptr_eq(&k.of.circuit, &of.circuit));
        let Some(mut kept) = same else {
            return Kept::new(of, colours, BTreeSet::new());
        };
        if kept.of.sides != of.sides || kept.of.pins != of.pins || kept.colours != colours {
            let canvas = kept.canvas;
            return Kept {
                canvas,
                ..Kept::new(of, colours, kept.open)
            };
        }
        if kept.of.elements != of.elements {
            kept.lines = Arc::new(lines(of, &kept.layout, &colours));
            kept.of = of.clone();
        }
        kept
    }
}

/// The picture of the circuit inside `part`, as wide as the panel
pub(crate) fn show(ui: &mut Ui, part: &str, of: &CircuitPicture) {
    let id = ui.id().with("circuit picture");
    let kept = ui.data(|d| d.get_temp::<Kept>(id));
    let mut kept = Kept::follow(kept, of, colours(ui));
    let bounds = kept.layout.bounds();
    let width = ui.available_width();
    let scale = (width - MARGINS).max(1.0) / bounds.width().max(POINT) as f32;
    let height = bounds.height() as f32 * scale + MARGINS;
    let size = Vec2::new(width, height.clamp(*HEIGHT.start(), *HEIGHT.end()));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let name = format!("Circuit inside {part}");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, &name));
    if response.double_clicked() {
        kept.canvas.fit();
    }
    // The wheel alone belongs to the panel, which scrolls: the camera sees only a zoom
    let scroll = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta));
    let sight = kept.canvas.look(ui, &response, bounds, PanWith::AnyDrag);
    ui.input_mut(|i| i.smooth_scroll_delta = scroll);

    let painter = ui.painter_at(rect);
    let ground = paint(Tokens::of_ui(ui).colors.surface);
    sight.paint(&painter, "circuit", &kept.lines, ground);
    sight.paint(&painter, "circuit words", &kept.words, Color::TRANSPARENT);
    let turned = kept.layout.folds.iter().filter_map(|fold| {
        let is_clicked = header(ui, id, &sight, fold).is_some_and(|r| r.clicked());
        is_clicked.then_some(fold.repeat)
    });
    let turned: Vec<ObjectId> = turned.collect();
    hover(response, &sight, &kept);

    let fit = ui.add(ActionButton::new("Fit", FIT_HELP));
    if fit.clicked() {
        kept.canvas.fit();
    }
    if !kept.layout.left_out.is_empty() {
        let left_out = kept.layout.left_out.iter();
        let names: Vec<String> = left_out.map(|id| element_name(of, *id)).collect();
        ui.muted_label(format!("Not in the picture: {}", names.join(", ")))
            .on_hover_text("The circuit joins them to nothing, so they have no place in it.");
    }
    if !turned.is_empty() {
        let mut open = std::mem::take(&mut kept.open);
        for repeat in turned {
            if !open.remove(&repeat) {
                open.insert(repeat);
            }
        }
        let mut canvas = kept.canvas;
        canvas.fit();
        kept = Kept {
            canvas,
            ..Kept::new(of, kept.colours, open)
        };
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, kept));
}

/// The header of a repeat as a button over the picture; `None` while it is out of the view
fn header(ui: &Ui, id: Id, sight: &Sight, fold: &Fold) -> Option<Response> {
    let rect = sight.rect_to_screen(fold.rect).intersect(sight.rect());
    if !rect.is_positive() {
        return None;
    }
    let (does, help) = match (fold.is_open, fold.can_fold) {
        (_, false) => (
            "each drawn",
            "They do not fold into one: something outside joins only one of them.",
        ),
        (true, true) => ("each drawn", "Draws them once"),
        (false, true) => ("drawn once", "Draws each of them"),
    };
    let sense = match fold.can_fold {
        true => Sense::click(),
        false => Sense::hover(),
    };
    let response = ui.interact(rect, id.with(fold.repeat.0), sense);
    let name = format!("{} channels, {does}", fold.channels);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, fold.can_fold, &name));
    if response.hovered() || response.has_focus() {
        let stroke = ui.visuals().widgets.hovered.bg_stroke;
        ui.painter()
            .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
    }
    Some(response.on_hover_text(help))
}

/// What the element under the pointer is, and what it does in the state shown
fn hover(response: Response, sight: &Sight, kept: &Kept) {
    let Some(at) = response.hover_pos() else {
        return;
    };
    let at = sight.to_world(at);
    let mut elements = kept.layout.elements.iter();
    if let Some(placed) = elements.find(|e| e.rect.contains(at)) {
        response.on_hover_ui_at_pointer(|ui| {
            for line in element_words(&kept.of, placed) {
                ui.label(line);
            }
        });
    }
}

/// A line for each channel that an element stands for
fn element_words(of: &CircuitPicture, placed: &Placed) -> Vec<String> {
    let line = |id: &ObjectId| {
        let name = element_name(of, *id);
        match of.elements.get(&id.0) {
            Some(WayState::Closed) => format!("{name}: conducts in the state shown"),
            Some(WayState::Open(why)) => format!("{name}: open, {why}"),
            Some(WayState::NotKnown(why)) => format!("{name}: not known, {why}"),
            None => format!("{name}: not known, the circuit does not say when it conducts"),
        }
    };
    placed.objects.iter().map(line).collect()
}

/// `switch S1`, or `switch` for one without a name
fn element_name(of: &CircuitPicture, id: ObjectId) -> String {
    let Some(object) = of.circuit.flat().object(id) else {
        return "element".to_owned();
    };
    match (object.body.word(), object.name.as_str()) {
        (word, "") => word.to_owned(),
        (word, name) => format!("{word} {name}"),
    }
}

fn lines(of: &CircuitPicture, layout: &Layout, colours: &Colours) -> Layer {
    let state = |id: ObjectId| match of.elements.get(&id.0) {
        Some(WayState::Closed) => ElementState::Conducts,
        Some(WayState::Open(_)) => ElementState::Open,
        Some(WayState::NotKnown(_)) | None => ElementState::NotKnown,
    };
    circuit_draw::picture(layout, &state, colours)
}

/// The sides of the pins as the sheet's symbol has them
fn sides(of: &CircuitPicture) -> Sides {
    let side = |outward: &Dir| match outward {
        Dir::Left => Side::Left,
        Dir::Right => Side::Right,
        Dir::Up => Side::Top,
        Dir::Down => Side::Bottom,
    };
    let pins = of.sides.iter();
    pins.map(|(name, outward)| (name.clone(), side(outward)))
        .collect()
}

fn colours(ui: &Ui) -> Colours {
    let tokens = Tokens::of_ui(ui);
    let legible = |ink| paint(tokens.legible(ink, tokens.colors.surface));
    Colours {
        frame: legible(tokens.colors.text),
        conducts: legible(tokens.colors.accent),
        quiet: legible(tokens.colors.text_muted),
    }
}

fn paint(colour: Color32) -> Color {
    let [r, g, b, a] = colour.to_srgba_unmultiplied();
    Color::from_rgba8(r, g, b, a)
}
