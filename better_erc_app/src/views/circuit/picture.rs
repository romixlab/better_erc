//! The picture of the circuit inside a chip (VIEW-63, VIEW-64): it pans, zooms, opens its repeats and says on hover what
//! an element does.

use better_erc::model::geometry::Dir;
use better_erc::workspace::query::{CircuitPicture, WayState};
use circuit_draw::{Colours, ElementState, Fold, Layout, Look, Placed, Side, Sides};
use circuit_model::id::ObjectId;
use egui::{Color32, Id, Response, Sense, Ui, Vec2, WidgetInfo, WidgetType};
use paint_canvas::{Canvas, PanWith, Sight};
use paint_list::{Color, Layer, Typesetter};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::sync::Arc;
use ve_theme::typography::caption;
use ve_theme::{ActionButton, PLEX_MONO, PLEX_SANS, PLEX_SANS_BOLD, Tokens, UiExt};

/// Millimetres in a screen point at zoom 1: a point is 1/96 inch
const POINT: f64 = 25.4 / 96.0;
const ZOOMS: RangeInclusive<f64> = 0.1..=20.0;
/// What the canvas leaves free around the picture in a panel, on each side, screen points
const MARGIN: f32 = 4.0;
/// The least height of the canvas in a tile, screen points
const TILE_HEIGHT_MIN: f32 = 96.0;
/// From one line of a text to the next, over the font size
const LINE_PITCH: f32 = 1.13;

/// Where the picture is
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// In a panel: laid out for its width with the text at reading size, as high as that needs. The wheel scrolls the
    /// panel.
    Panel,
    /// All that is left of a tile: laid out for its shape and fitted, but with the text no smaller than in a panel at
    /// the start. The wheel zooms.
    Tile,
}

impl Place {
    fn canvas(self) -> Canvas {
        let canvas = Canvas::new(POINT, ZOOMS);
        match self {
            Place::Panel => canvas.with_margin(MARGIN),
            Place::Tile => canvas,
        }
    }

    fn fit_help(self) -> &'static str {
        match self {
            Place::Panel => {
                "Shows the whole circuit at reading size. A drag moves it, and Ctrl with the wheel or a pinch zooms."
            }
            Place::Tile => {
                "Shows the whole circuit. A drag moves it, and the wheel or a pinch zooms."
            }
        }
    }
}

/// The room of a picture
#[derive(Clone, Copy, PartialEq)]
enum Room {
    /// A panel this wide in millimetres of the picture, and as high as it needs
    Column(f64),
    /// A canvas of this size, screen points
    Canvas(Vec2),
}

/// The widths that a tile is tried with, millimetres, beside the layout without a limit: a high tile takes a narrow one
const TILE_WIDTHS: [f64; 4] = [36.0, 48.0, 64.0, 88.0];

/// What a picture depends on
#[derive(Clone, PartialEq)]
struct Drawn {
    of: CircuitPicture,
    colours: Colours,
    /// The repeats that show each channel
    open: BTreeSet<ObjectId>,
    room: Room,
}

impl Drawn {
    fn layout(&self, width: Option<f64>) -> Layout {
        let look = Look {
            sides: sides(&self.of),
            pins: Some(self.of.pins.clone()),
            open: self.open.clone(),
            state: Some(&state_of(&self.of)),
            width,
        };
        circuit_draw::layout(&self.of.circuit, &look)
    }

    /// The layout for the room, which in a tile is the one that shows all of the circuit the largest. The width it was
    /// made for comes with it.
    fn best_layout(&self, canvas: &Canvas) -> (Option<f64>, Layout) {
        let size = match self.room {
            Room::Column(width) => return (Some(width), self.layout(Some(width))),
            Room::Canvas(size) => size,
        };
        let mut best = (None, self.layout(None));
        let mut zoom = canvas.fitting(best.1.bounds(), size);
        for width in TILE_WIDTHS {
            let other = self.layout(Some(width));
            let fitting = canvas.fitting(other.bounds(), size);
            if fitting > zoom {
                (best, zoom) = ((Some(width), other), fitting);
            }
        }
        best
    }
}

/// The picture as it was drawn last, kept between frames: a layer is drawn again only when it is another one
#[derive(Clone)]
struct Kept {
    drawn: Drawn,
    /// The width of the layout; `None` without a limit
    width: Option<f64>,
    layout: Arc<Layout>,
    lines: Arc<Layer>,
    words: Arc<Layer>,
    canvas: Canvas,
}

impl Kept {
    /// The picture from its start, with all of it on the canvas where its text is then no smaller than at `reading`,
    /// the zoom of small text
    fn new(drawn: Drawn, mut canvas: Canvas, reading: f64) -> Kept {
        let (width, layout) = drawn.best_layout(&canvas);
        canvas.fit();
        if let Room::Canvas(size) = drawn.room
            && canvas.fitting(layout.bounds(), size) < reading
        {
            canvas.read(reading, layout.bounds(), size);
        }
        Kept::with(drawn, canvas, (width, layout))
    }

    fn with(drawn: Drawn, canvas: Canvas, (width, layout): (Option<f64>, Layout)) -> Kept {
        let fonts = [PLEX_SANS, PLEX_SANS_BOLD, PLEX_MONO];
        let mut fonts =
            Typesetter::new(fonts, LINE_PITCH).expect("the app has its fonts in the binary");
        let lines = circuit_draw::picture(&layout, &state_of(&drawn.of), &drawn.colours);
        let words = circuit_draw::words(&layout, &mut fonts, &drawn.colours);
        Kept {
            drawn,
            width,
            layout: Arc::new(layout),
            lines: Arc::new(lines),
            words: Arc::new(words),
            canvas,
        }
    }

    /// This picture as `now`, which has the same circuit. The camera stays, and under one that the person moved also
    /// the kind of layout.
    fn follow(self, now: Drawn) -> Kept {
        if self.drawn == now {
            return self;
        }
        let is_moved = matches!(now.room, Room::Canvas(_)) && !self.canvas.is_fitted();
        let is_resized = Drawn {
            room: self.drawn.room,
            ..now.clone()
        } == self.drawn;
        if is_moved && is_resized {
            return Kept { drawn: now, ..self };
        }
        let layout = match is_moved {
            true => (self.width, now.layout(self.width)),
            false => now.best_layout(&self.canvas),
        };
        Kept::with(now, self.canvas, layout)
    }
}

/// The picture of the circuit inside `part`, with its buttons; `more` adds others to them
pub(crate) fn show(
    ui: &mut Ui,
    part: &str,
    of: &CircuitPicture,
    place: Place,
    more: impl FnOnce(&mut Ui),
) {
    let id = ui.id().with("circuit picture");
    let kept = ui.data(|d| d.get_temp::<Kept>(id));
    let kept = kept.filter(|k| Arc::ptr_eq(&k.drawn.of.circuit, &of.circuit));
    // Above the picture: a high one leaves the panel at the bottom
    let is_fit = buttons(ui, place, more);
    if let Some(kept) = &kept {
        left_out(ui, kept);
    }

    let points_per_mm = f64::from(caption().resolve(ui.style()).size) / circuit_draw::FONT;
    let reading = points_per_mm * POINT;
    let room = match place {
        Place::Panel => {
            let width = f64::from(ui.available_width() - 2.0 * MARGIN) / points_per_mm;
            Room::Column(width.max(1.0))
        }
        Place::Tile => {
            let size = ui.available_size();
            Room::Canvas(Vec2::new(size.x, size.y.max(TILE_HEIGHT_MIN)))
        }
    };
    let mut drawn = Drawn {
        of: of.clone(),
        colours: colours(ui),
        open: BTreeSet::new(),
        room,
    };
    let is_new = kept.is_none();
    let mut kept = match kept {
        Some(kept) => {
            drawn.open.clone_from(&kept.drawn.open);
            kept.follow(drawn)
        }
        None => Kept::new(drawn, place.canvas(), reading),
    };
    if is_fit {
        kept.canvas.fit();
    }
    let turned = match room {
        Room::Column(_) => {
            let size = kept.layout.bounds().size() * points_per_mm;
            let size = Vec2::new(size.width as f32, size.height as f32);
            let size = size + Vec2::splat(2.0 * MARGIN);
            // A circuit with several elements side by side can be wider than the panel
            egui::ScrollArea::horizontal()
                .id_salt(id)
                .show(ui, |ui| canvas(ui, (id, part, size), &mut kept, place))
                .inner
        }
        Room::Canvas(size) => canvas(ui, (id, part, size), &mut kept, place),
    };
    if !turned.is_empty() {
        let mut drawn = kept.drawn;
        for repeat in turned {
            if !drawn.open.remove(&repeat) {
                drawn.open.insert(repeat);
            }
        }
        kept = Kept::new(drawn, kept.canvas, reading);
        ui.ctx().request_repaint();
    }
    if is_new && !kept.layout.left_out.is_empty() {
        // The line above the picture that names what is not in it
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, kept));
}

/// The canvas with the picture. Gives the repeats whose header was clicked.
fn canvas(
    ui: &mut Ui,
    (id, part, size): (Id, &str, Vec2),
    kept: &mut Kept,
    place: Place,
) -> Vec<ObjectId> {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let name = format!("Circuit inside {part}");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, &name));
    if response.double_clicked() {
        kept.canvas.fit();
    }
    // In a panel the wheel alone scrolls the panel: the camera sees only a zoom
    let scroll = (place == Place::Panel)
        .then(|| ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta)));
    let bounds = kept.layout.bounds();
    crate::puck::move_canvas(ui, &response, &mut kept.canvas, bounds);
    let sight = kept.canvas.look(ui, &response, bounds, PanWith::AnyDrag);
    if let Some(scroll) = scroll {
        ui.input_mut(|i| i.smooth_scroll_delta = scroll);
    }

    let painter = ui.painter_at(rect);
    let ground = paint(Tokens::of_ui(ui).colors.surface);
    sight.paint(&painter, "circuit", &kept.lines, ground);
    sight.paint(&painter, "circuit words", &kept.words, Color::TRANSPARENT);
    let turned = kept.layout.folds.iter().filter_map(|fold| {
        let is_clicked = header(ui, id, &sight, fold).is_some_and(|r| r.clicked());
        is_clicked.then_some(fold.repeat)
    });
    let turned = turned.collect();
    hover(response, &sight, kept);
    turned
}

/// Whether "Fit" was clicked
fn buttons(ui: &mut Ui, place: Place, more: impl FnOnce(&mut Ui)) -> bool {
    let row = ui.horizontal_wrapped(|ui| {
        let fit = ui.add(ActionButton::new("Fit", place.fit_help()));
        more(ui);
        fit.clicked()
    });
    row.inner
}

fn left_out(ui: &mut Ui, kept: &Kept) {
    if kept.layout.left_out.is_empty() {
        return;
    }
    let left_out = kept.layout.left_out.iter();
    let names: Vec<String> = left_out
        .map(|id| element_name(&kept.drawn.of, *id))
        .collect();
    ui.muted_label(format!("Not in the picture: {}", names.join(", ")))
        .on_hover_text("The circuit joins them to nothing, so they have no place in it.");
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
        (false, true) if fold.times > 1 => ("drawn once for each state", "Draws each of them"),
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
            for line in element_words(&kept.drawn.of, placed) {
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

/// What each element of the circuit does, as the picture draws it
fn state_of(of: &CircuitPicture) -> impl Fn(ObjectId) -> ElementState {
    |id| match of.elements.get(&id.0) {
        Some(WayState::Closed) => ElementState::Conducts,
        Some(WayState::Open(_)) => ElementState::Open,
        Some(WayState::NotKnown(_)) | None => ElementState::NotKnown,
    }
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
