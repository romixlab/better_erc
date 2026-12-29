//! The camera: pan by drag, zoom to the pointer, fit, and the way between the drawing and the screen.

use crate::compositor::Showing;
use crate::meter::keep_sight;
use egui::emath::GuiRounding;
use egui::{Id, Painter, PointerButton, Pos2, Rect, Response, Ui, Vec2, vec2};
use paint_list::kurbo::{self, Affine, Point};
use paint_list::{Color, Layer, View};
use std::ops::RangeInclusive;
use std::sync::Arc;

/// The room around the drawing when it is fitted, screen points; a canvas may have its own
const FIT_MARGIN: f32 = 24.0;
/// The turn of the wheel that zooms by `e`, screen points
const SCROLL: f32 = 200.0;

/// Which drags move the drawing
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanWith {
    /// The first button and the middle one
    #[default]
    AnyDrag,
    /// The middle button only, while a tool uses the first
    MiddleDrag,
}

/// Where a canvas looks, kept between frames
#[derive(Clone, Debug)]
pub struct Canvas {
    /// World units in a screen point at zoom 1
    unit: f64,
    zooms: RangeInclusive<f64>,
    /// The room around the drawing when it is fitted, screen points
    margin: f32,
    centre: Point,
    zoom: f64,
    /// Shows the whole drawing, also when the canvas or the drawing gets another size
    is_fitted: bool,
}

impl Canvas {
    /// A canvas that shows its whole drawing. At zoom 1 a screen point has `unit` world units; the person can zoom
    /// within `zooms`.
    pub fn new(unit: f64, zooms: RangeInclusive<f64>) -> Canvas {
        Canvas {
            unit,
            zooms,
            margin: FIT_MARGIN,
            centre: Point::ZERO,
            zoom: 1.0,
            is_fitted: true,
        }
    }

    /// The same canvas with this room on each side of a fitted drawing, screen points
    #[must_use]
    pub fn with_margin(self, margin: f32) -> Canvas {
        Canvas { margin, ..self }
    }

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    /// Whether it shows the whole drawing, whatever its size
    pub fn is_fitted(&self) -> bool {
        self.is_fitted
    }

    /// Shows the drawing from its top at this zoom: in the middle, or from its left where it is wider than the canvas.
    /// `bounds` is the whole drawing, `size` the canvas's on the screen.
    pub fn read(&mut self, zoom: f64, bounds: kurbo::Rect, size: Vec2) {
        self.zoom = zoom.clamp(*self.zooms.start(), *self.zooms.end());
        self.is_fitted = false;
        let half = kurbo::Vec2::new(size.x.into(), size.y.into()) * (self.points() / 2.0);
        let margin = f64::from(self.margin) * self.points();
        let from_left = bounds.x0 - margin + half.x;
        self.centre = Point::new(
            bounds.center().x.min(from_left),
            bounds.y0 - margin + half.y,
        );
    }

    /// The zoom at which a canvas of this size shows all of `bounds`
    pub fn fitting(&self, bounds: kurbo::Rect, size: Vec2) -> f64 {
        self.zoom_for(bounds, size)
    }

    /// Shows the whole drawing until the person pans or zooms
    pub fn fit(&mut self) {
        self.is_fitted = true;
    }

    /// Brings a box of the drawing into the middle, at the zoom it is at or smaller when the box needs it. `bounds` is
    /// the whole drawing, `size` the canvas's on the screen.
    pub fn reveal(&mut self, target: kurbo::Rect, bounds: kurbo::Rect, size: Vec2) {
        let (_, zoom) = self.place(bounds, size);
        self.zoom = zoom
            .min(self.zoom_for(target, size))
            .max(*self.zooms.start());
        self.centre = target.center();
        self.is_fitted = false;
    }

    /// Whether all of a box of the drawing is on the canvas. `bounds` is the whole drawing, `size` the canvas's on
    /// the screen.
    pub fn shows(&self, target: kurbo::Rect, bounds: kurbo::Rect, size: Vec2) -> bool {
        let (centre, zoom) = self.place(bounds, size);
        let half = kurbo::Vec2::new(size.x.into(), size.y.into()) * (self.unit / zoom / 2.0);
        kurbo::Rect::from_points(centre - half, centre + half).contains_rect(target)
    }

    /// Moves the drawing by `pan` screen points and then makes it larger by `factor` around the screen position `at`,
    /// for a device that egui does not know, such as a 3D mouse. Call it before [`Canvas::look`]. `bounds` is the whole
    /// drawing, `rect` the canvas on the screen. Without a motion a fitted canvas stays fitted.
    pub fn steer(
        &mut self,
        pan: Vec2,
        (factor, at): (f64, Pos2),
        (bounds, rect): (kurbo::Rect, Rect),
    ) {
        if pan == Vec2::ZERO && factor == 1.0 {
            return;
        }
        (self.centre, self.zoom) = self.place(bounds, rect.size());
        self.pan_by(pan);
        self.zoom_at(at - rect.center(), factor);
    }

    /// Moves the camera by what the person did to `response`, and looks. `bounds` is the whole drawing.
    pub fn look(
        &mut self,
        ui: &Ui,
        response: &Response,
        bounds: kurbo::Rect,
        pan_with: PanWith,
    ) -> Sight {
        let pixels_per_point = ui.ctx().pixels_per_point();
        let rect = response.rect.round_to_pixels(pixels_per_point);
        self.zoom_by_wheel(ui, response, rect);
        let is_panned = response.dragged_by(PointerButton::Middle)
            || (pan_with == PanWith::AnyDrag && response.dragged_by(PointerButton::Primary));
        if is_panned {
            self.pan_by(response.drag_delta());
        }
        (self.centre, self.zoom) = self.place(bounds, rect.size());
        let sight = Sight {
            id: response.id,
            rect,
            centre: self.centre,
            world_per_point: self.points(),
            pixels_per_point,
            pass: ui.ctx().cumulative_pass_nr(),
        };
        keep_sight(ui.ctx(), sight);
        sight
    }

    fn zoom_by_wheel(&mut self, ui: &Ui, response: &Response, rect: Rect) {
        if !response.hovered() {
            return;
        }
        let (scroll, pinch, at) =
            ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        let factor = f64::from(pinch * (scroll.y / SCROLL).exp());
        if let Some(at) = at.filter(|_| (factor - 1.0).abs() > 1e-4) {
            self.zoom_at(at - rect.center(), factor);
            ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }

    /// Moves the drawing by these screen points
    fn pan_by(&mut self, by: Vec2) {
        self.centre -= kurbo::Vec2::new(by.x.into(), by.y.into()) * self.points();
        self.is_fitted = false;
    }

    /// Zooms so that what is `at` this far from the middle of the canvas stays there
    fn zoom_at(&mut self, at: Vec2, factor: f64) {
        let at = kurbo::Vec2::new(at.x.into(), at.y.into());
        let fixed = self.centre + at * self.points();
        self.zoom = (self.zoom * factor).clamp(*self.zooms.start(), *self.zooms.end());
        self.centre = fixed - at * self.points();
        self.is_fitted = false;
    }

    /// The centre and the zoom on a canvas of this size. A fitted canvas keeps its own only when it looks, which it may
    /// not have done yet, or not at this size.
    fn place(&self, bounds: kurbo::Rect, size: Vec2) -> (Point, f64) {
        match self.is_fitted && bounds.area() > 0.0 {
            true => (bounds.center(), self.zoom_for(bounds, size)),
            false => (self.centre, self.zoom),
        }
    }

    /// World units in a screen point now
    fn points(&self) -> f64 {
        self.unit / self.zoom
    }

    /// The largest zoom that shows all of a box
    fn zoom_for(&self, bounds: kurbo::Rect, size: Vec2) -> f64 {
        let room = (size - Vec2::splat(2.0 * self.margin)).max(Vec2::splat(1.0));
        let across = f64::from(room.x) * self.unit / bounds.width().max(self.unit);
        let down = f64::from(room.y) * self.unit / bounds.height().max(self.unit);
        across
            .min(down)
            .clamp(*self.zooms.start(), *self.zooms.end())
    }
}

/// A canvas in one frame: where it is on the screen and what it looks at
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    id: Id,
    /// On whole pixels
    rect: Rect,
    centre: Point,
    world_per_point: f64,
    pixels_per_point: f32,
    pass: u64,
}

impl Sight {
    /// The canvas on the screen
    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// The screen position of a place on the drawing
    pub fn to_screen(&self, p: Point) -> Pos2 {
        let from_centre = (p - self.centre) / self.world_per_point;
        self.rect.center() + vec2(from_centre.x as f32, from_centre.y as f32)
    }

    /// The place on the drawing under a screen position
    pub fn to_world(&self, p: Pos2) -> Point {
        let from_centre = p - self.rect.center();
        let from_centre = kurbo::Vec2::new(from_centre.x.into(), from_centre.y.into());
        self.centre + from_centre * self.world_per_point
    }

    /// The screen rectangle of a box on the drawing
    pub fn rect_to_screen(&self, r: kurbo::Rect) -> Rect {
        let (min, max) = (Point::new(r.x0, r.y0), Point::new(r.x1, r.y1));
        Rect::from_min_max(self.to_screen(min), self.to_screen(max))
    }

    /// World units in a screen point
    pub fn world_per_point(&self) -> f64 {
        self.world_per_point
    }

    /// What a layer is drawn with
    pub fn view(&self) -> View {
        self.view_in(self.rect)
    }

    /// What a layer is drawn with where only `seen` of the canvas is on the screen
    fn view_in(&self, seen: Rect) -> View {
        let scale = f64::from(self.pixels_per_point) / self.world_per_point;
        let size = seen.size() * self.pixels_per_point;
        let middle = (self.rect.center() - seen.min) * self.pixels_per_point;
        let middle = kurbo::Vec2::new(middle.x.into(), middle.y.into());
        let transform = Affine::translate(middle)
            * Affine::scale(scale)
            * Affine::translate(-self.centre.to_vec2());
        // No screen has more pixels than the type holds
        let pixels = |points: f32| points.round().clamp(1.0, f32::from(u16::MAX)) as u16;
        View::new((pixels(size.x), pixels(size.y)), transform)
    }

    /// The part of the canvas in `clip`, out to whole pixels
    fn seen(&self, clip: Rect) -> Rect {
        let pixels = self.pixels_per_point;
        let clip = self.rect.intersect(clip);
        let min = (clip.min * pixels).floor() / pixels;
        let max = (clip.max * pixels).ceil() / pixels;
        Rect::from_min_max(min, max).intersect(self.rect)
    }

    /// Puts a layer into the picture, over what the painter has already. `name` is the layer's place in this canvas:
    /// it keeps its texture under it from frame to frame. Give the lowest layer the canvas's ground and the others
    /// [`Color::TRANSPARENT`]. Only what the painter's clip rectangle lets through is drawn, so a canvas in a scrolled
    /// panel may be higher than any texture.
    pub fn paint(
        &self,
        painter: &Painter,
        name: &'static str,
        layer: &Arc<Layer>,
        background: Color,
    ) {
        if layer.items().is_empty() && background == Color::TRANSPARENT {
            return;
        }
        let seen = self.seen(painter.clip_rect());
        if !seen.is_positive() {
            return;
        }
        let origin = seen.min * self.pixels_per_point;
        let showing = Showing {
            key: (self.id, name),
            layer: Arc::clone(layer),
            view: self.view_in(seen),
            background,
            origin: [origin.x.round() as i32, origin.y.round() as i32],
            pass: self.pass,
        };
        let callback = egui_wgpu::Callback::new_paint_callback(seen, showing);
        painter
            .with_clip_rect(seen.intersect(painter.clip_rect()))
            .add(callback);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    /// A thousand units a point
    fn canvas() -> Canvas {
        Canvas::new(1000.0, 0.05..=40.0)
    }

    fn sight(canvas: &Canvas) -> Sight {
        Sight {
            id: Id::NULL,
            rect: Rect::from_min_size(pos2(200.0, 100.0), vec2(1000.0, 700.0)),
            centre: canvas.centre,
            world_per_point: canvas.points(),
            pixels_per_point: 2.0,
            pass: 0,
        }
    }

    const PAPER: kurbo::Rect = kurbo::Rect::new(0.0, 0.0, 297_000.0, 210_000.0);
    /// Fits a canvas of 1000 by 700 points at zoom 1
    const WIDE: kurbo::Rect = kurbo::Rect::new(0.0, 0.0, 952_000.0, 652_000.0);

    #[test]
    fn a_place_goes_to_the_screen_and_back() {
        let mut canvas = canvas();
        canvas.reveal(PAPER, PAPER, vec2(1000.0, 700.0));
        let sight = sight(&canvas);
        let place = Point::new(81_280.0, 50_800.0);
        let back = sight.to_world(sight.to_screen(place));
        assert!(back.distance(place) < 1.0, "{back:?}");
    }

    #[test]
    fn the_view_has_the_pixels_where_the_points_are() {
        let sight = sight(&canvas());
        let view = sight.view();
        assert_eq!((view.width, view.height), (2000, 1400));
        let place = Point::new(-3000.0, 7000.0);
        let on_screen = (sight.to_screen(place) - sight.rect.min) * 2.0;
        let pixel = view.transform * place;
        assert_eq!((pixel.x as f32, pixel.y as f32), (on_screen.x, on_screen.y));
    }

    #[test]
    fn a_canvas_partly_on_the_screen_has_its_pixels_in_the_same_places() {
        let sight = sight(&canvas());
        let clip = Rect::from_min_max(pos2(0.0, 300.2), pos2(900.0, 500.0));
        let seen = sight.seen(clip);
        assert_eq!(
            seen,
            Rect::from_min_max(pos2(200.0, 300.0), pos2(900.0, 500.0))
        );
        let view = sight.view_in(seen);
        assert_eq!((view.width, view.height), (1400, 400));
        let place = Point::new(-3000.0, 7000.0);
        let on_screen = (sight.to_screen(place) - seen.min) * 2.0;
        let pixel = view.transform * place;
        assert_eq!((pixel.x as f32, pixel.y as f32), (on_screen.x, on_screen.y));
        let beside = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        assert!(!sight.seen(beside).is_positive());
    }

    #[test]
    fn a_canvas_can_have_its_own_margin() {
        let mut canvas = canvas().with_margin(0.0);
        canvas.reveal(WIDE, WIDE, vec2(952.0, 652.0));
        assert_eq!(canvas.zoom(), 1.0);
    }

    #[test]
    fn a_reading_starts_at_the_top_and_at_the_left_of_a_wide_drawing() {
        let mut canvas = canvas().with_margin(10.0);
        let size = vec2(1000.0, 700.0);
        let high = kurbo::Rect::new(0.0, 0.0, 200_000.0, 9e6);
        canvas.read(2.0, high, size);
        assert!(!canvas.is_fitted());
        let at = sight(&canvas).to_screen(Point::new(100_000.0, 0.0)) - pos2(200.0, 100.0);
        assert_eq!(at, vec2(500.0, 10.0));
        canvas.read(2.0, high.scale_from_origin(10.0), size);
        let at = sight(&canvas).to_screen(Point::ZERO) - pos2(200.0, 100.0);
        assert_eq!(at, vec2(10.0, 10.0));
    }

    #[test]
    fn a_zoom_keeps_the_place_under_the_pointer() {
        let mut canvas = canvas();
        let pointer = pos2(450.0, 320.0);
        let before = sight(&canvas).to_world(pointer);
        canvas.zoom_at(pointer - sight(&canvas).rect.center(), 3.0);
        assert_eq!(canvas.zoom(), 3.0);
        assert!(sight(&canvas).to_world(pointer).distance(before) < 1e-6);
    }

    #[test]
    fn a_steered_drawing_moves_by_screen_points_at_every_zoom() {
        let rect = sight(&canvas()).rect;
        let place = Point::new(9000.0, -4000.0);
        for zoom in [0.25, 1.0, 8.0] {
            let mut canvas = canvas();
            canvas.zoom_at(Vec2::ZERO, zoom);
            let before = sight(&canvas).to_screen(place);
            canvas.steer(vec2(30.0, -20.0), (1.0, rect.center()), (PAPER, rect));
            let by = sight(&canvas).to_screen(place) - before;
            assert!((by - vec2(30.0, -20.0)).length() < 0.01, "{by:?} at {zoom}");
            assert_eq!(canvas.zoom(), zoom);
        }
    }

    #[test]
    fn a_steered_zoom_starts_from_the_fitted_place_and_keeps_what_is_at_the_position() {
        let rect = sight(&canvas()).rect;
        let at = pos2(450.0, 320.0);
        // It has not looked yet
        let mut canvas = canvas();
        canvas.steer(Vec2::ZERO, (1.0, at), (WIDE, rect));
        assert!(canvas.is_fitted(), "nothing moved it");
        canvas.steer(Vec2::ZERO, (2.0, at), (WIDE, rect));
        assert!(!canvas.is_fitted());
        assert_eq!(canvas.zoom(), 2.0);
        // Fitted at zoom 1, the middle of the drawing was in the middle of the canvas
        let from_middle = at - rect.center();
        let from_middle = kurbo::Vec2::new(from_middle.x.into(), from_middle.y.into()) * 1000.0;
        let under = sight(&canvas).to_world(at);
        assert!(
            under.distance(WIDE.center() + from_middle) < 1e-6,
            "{under:?}"
        );
    }

    #[test]
    fn the_zoom_stays_in_its_range() {
        let mut canvas = canvas();
        canvas.zoom_at(Vec2::ZERO, 1e6);
        assert_eq!(canvas.zoom(), 40.0);
        canvas.zoom_at(Vec2::ZERO, 1e-9);
        assert_eq!(canvas.zoom(), 0.05);
    }

    #[test]
    fn a_reveal_shows_the_box_and_does_not_zoom_in() {
        let mut canvas = canvas();
        let size = vec2(1000.0, 700.0);
        let small = kurbo::Rect::new(5000.0, 5000.0, 6000.0, 6000.0);
        canvas.reveal(small, WIDE, size);
        assert_eq!(canvas.zoom(), 1.0);
        let large = PAPER.scale_from_origin(10.0);
        canvas.reveal(large, WIDE, size);
        let sight = sight(&canvas);
        assert!(sight.rect.contains_rect(sight.rect_to_screen(large)));
    }

    #[test]
    fn a_reveal_on_a_fitted_canvas_starts_from_the_fitted_zoom() {
        let size = vec2(1000.0, 700.0);
        let drawing = WIDE.scale_from_origin(4.0);
        let beside = kurbo::Rect::new(-9000.0, 0.0, -8000.0, 1000.0);
        let mut canvas = canvas();
        // It has not looked yet
        canvas.reveal(beside, drawing, size);
        assert_eq!(canvas.zoom(), 0.25);
        assert!(canvas.shows(beside, drawing, size));
        // It looked at another size: half as large, it fits at half the zoom or less
        canvas.fit();
        canvas.reveal(beside, drawing, size / 2.0);
        assert!(canvas.zoom() < 0.125);
    }

    #[test]
    fn a_box_shows_when_all_of_it_is_on_the_canvas() {
        let mut canvas = canvas();
        let size = vec2(1000.0, 700.0);
        let corner = kurbo::Rect::new(0.0, 0.0, 9000.0, 9000.0);
        assert!(canvas.shows(corner, PAPER, size), "a new canvas is fitted");
        assert!(!canvas.shows(corner - kurbo::Vec2::new(1e6, 0.0), PAPER, size));
        canvas.reveal(corner + kurbo::Vec2::new(1e6, 0.0), WIDE, size);
        assert!(!canvas.shows(corner, PAPER, size));
        // Half of it is beyond the edge
        canvas.reveal(corner + kurbo::Vec2::new(500_000.0, 0.0), WIDE, size);
        assert!(!canvas.shows(corner, PAPER, size));
    }
}
