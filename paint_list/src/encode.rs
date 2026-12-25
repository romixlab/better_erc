//! From world units to pixels: what a view shows of a layer, sent to a renderer.

use crate::item::{Fragment, Item, Op, Stroke};
use crate::layer::Layer;
use crate::picture::PictureLevel;
use crate::text::{Glyph, TextBlock};
use kurbo::{Affine, BezPath, Rect};
use peniko::{Color, Fill, FontData};

/// Font sizes below this get their outlines fitted to the pixel rows, pixels
pub const HINTED_BELOW: f64 = 12.0;
/// Room around the view, for lines that are drawn wider than their own width; pixels
const MARGIN: f64 = 2.0;

/// What is looked at, and the size of the picture
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Pixels
    pub width: u16,
    pub height: u16,
    /// From world units to pixels
    pub transform: Affine,
    /// Texts whose font is smaller than this on the screen are left out, pixels
    pub text_px_min: f64,
}

impl View {
    pub fn new((width, height): (u16, u16), transform: Affine) -> View {
        View {
            width,
            height,
            transform,
            text_px_min: 4.0,
        }
    }

    /// The box in world units that shows
    pub fn seen(&self) -> Rect {
        let size = Rect::new(0.0, 0.0, f64::from(self.width), f64::from(self.height));
        self.transform
            .inverse()
            .transform_rect_bbox(size.inflate(MARGIN, MARGIN))
    }
}

/// Glyphs to draw, already at their size
#[derive(Clone, Copy, Debug)]
pub struct GlyphRun<'a> {
    pub font: &'a FontData,
    pub coords: &'a [i16],
    /// Pixels
    pub font_size: f32,
    /// Degrees
    pub slant: Option<f32>,
    /// Whether to fit the outlines to the pixel rows
    pub is_hinted: bool,
    /// At font size 1: their positions are to be multiplied by the font size
    pub glyphs: &'a [Glyph],
}

/// A renderer, as the list sees it. Every transform goes to pixels.
pub trait Sink {
    fn fill(&mut self, transform: Affine, path: &BezPath, rule: Fill, colour: Color);
    fn stroke(&mut self, transform: Affine, path: &BezPath, stroke: &kurbo::Stroke, colour: Color);
    fn glyphs(&mut self, transform: Affine, run: &GlyphRun<'_>, colour: Color);
    /// A picture whose pixels are 1 by 1 before the transform, thinned by `opacity`
    fn image(&mut self, transform: Affine, picture: &PictureLevel, opacity: f32);
    /// What follows shows only inside of the path, until [`Sink::pop_clip`]
    fn push_clip(&mut self, transform: Affine, path: &BezPath);
    fn pop_clip(&mut self);
}

impl Layer {
    /// Sends what the view shows to a renderer, from the back to the front
    pub fn encode(&self, view: &View, sink: &mut dyn Sink) {
        let mut encoder = Encoder { view, sink };
        for item in self.touching(view.seen()) {
            encoder.item(item, view.transform, 1.0);
        }
    }
}

struct Encoder<'a> {
    view: &'a View,
    sink: &'a mut dyn Sink,
}

impl Encoder<'_> {
    fn item(&mut self, item: &Item, to_px: Affine, opacity: f32) {
        let ink = |colour: Color| colour.multiply_alpha(opacity);
        match item.op() {
            Op::Fill { path, rule, colour } => {
                self.sink.fill(to_px, path, *rule, ink(*colour));
            }
            Op::Stroke {
                path,
                stroke,
                colour,
            } => {
                let stroke = resolved(stroke, scale(to_px));
                self.sink.stroke(to_px, path, &stroke, ink(*colour));
            }
            Op::Text {
                block,
                transform,
                colour,
            } => self.text(block, to_px * *transform, ink(*colour)),
            Op::Image { picture, transform } => {
                let to_px = to_px * *transform;
                let shown = picture.at_scale(scale(to_px));
                let (width, height) = picture.size();
                let grown = |full: u16, own: u16| f64::from(full) / f64::from(own);
                let from_shown = Affine::scale_non_uniform(
                    grown(width, shown.width()),
                    grown(height, shown.height()),
                );
                self.sink.image(to_px * from_shown, shown, opacity);
            }
            Op::Clip { path, items } => {
                self.sink.push_clip(to_px, path);
                self.items(items, to_px, opacity);
                self.sink.pop_clip();
            }
            Op::Place {
                fragment,
                transform,
                opacity: own,
            } => self.fragment(fragment, to_px * *transform, opacity * own),
        }
    }

    fn items(&mut self, items: &[Item], to_px: Affine, opacity: f32) {
        let size = (f64::from(self.view.width), f64::from(self.view.height));
        let shown = Rect::from_origin_size((0.0, 0.0), size).inflate(MARGIN, MARGIN);
        for item in items {
            let bounds = to_px.transform_rect_bbox(item.bounds());
            // Not `Rect::overlaps`: a line along an axis has a box without an area
            let is_shown = bounds.x0 <= shown.x1
                && bounds.x1 >= shown.x0
                && bounds.y0 <= shown.y1
                && bounds.y1 >= shown.y0;
            if is_shown {
                self.item(item, to_px, opacity);
            }
        }
    }

    fn fragment(&mut self, fragment: &Fragment, to_px: Affine, opacity: f32) {
        let bounds = fragment.bounds();
        let px = bounds.width().max(bounds.height()) * scale(to_px);
        self.items(fragment.at_size(px), to_px, opacity);
    }

    fn text(&mut self, block: &TextBlock, to_px: Affine, colour: Color) {
        let font_size = scale(to_px);
        if font_size < self.view.text_px_min {
            return;
        }
        // The size goes in the font size, so that the outline is made at the size it shows in
        let mut placed = to_px * Affine::scale(1.0 / font_size);
        let [a, b, c, d, x, y] = placed.as_coeffs();
        let is_upright = b.abs() < 1e-6 && c.abs() < 1e-6 && a > 0.0 && d > 0.0;
        let is_hinted = is_upright && font_size < HINTED_BELOW;
        if is_hinted {
            // Exactly upright, on a pixel row: else the fitted outlines are blurred again
            placed = Affine::translate((x, y.round()));
        }
        for run in &block.runs {
            let run = GlyphRun {
                font: &run.font,
                coords: &run.coords,
                font_size: font_size as f32,
                slant: run.slant,
                is_hinted,
                glyphs: &run.glyphs,
            };
            self.sink.glyphs(placed, &run, colour);
        }
    }
}

/// How many pixels a unit has
fn scale(to_px: Affine) -> f64 {
    to_px.determinant().abs().sqrt()
}

/// The stroke in the item's units, wide enough to be seen
fn resolved(stroke: &Stroke, px_per_unit: f64) -> kurbo::Stroke {
    let width = stroke.width.max(stroke.px_min / px_per_unit);
    let solid = kurbo::Stroke::new(width);
    match stroke.dashes.is_empty() {
        true => solid,
        // Round ends would close the gaps
        false => solid
            .with_caps(kurbo::Cap::Butt)
            .with_dashes(0.0, stroke.dashes.iter().map(|d| d * width)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::Level;
    use kurbo::Line;
    use std::sync::Arc;

    /// Writes down what it is told to draw
    #[derive(Default)]
    struct Log {
        lines: Vec<String>,
    }

    impl Sink for Log {
        fn fill(&mut self, to_px: Affine, path: &BezPath, _: Fill, colour: Color) {
            let r = to_px.transform_rect_bbox(kurbo::Shape::bounding_box(path));
            let alpha = colour.components[3];
            self.lines
                .push(format!("fill {:.0} {:.0} {alpha}", r.x0, r.y0));
        }
        fn stroke(&mut self, to_px: Affine, _: &BezPath, stroke: &kurbo::Stroke, _: Color) {
            let px = stroke.width * scale(to_px);
            let dashes = stroke.dash_pattern.len();
            self.lines.push(format!("stroke {px:.1} {dashes}"));
        }
        fn glyphs(&mut self, to_px: Affine, run: &GlyphRun<'_>, _: Color) {
            let y = to_px.translation().y;
            self.lines.push(format!(
                "glyphs {:.1} {} {y:.1}",
                run.font_size, run.is_hinted
            ));
        }
        fn image(&mut self, to_px: Affine, picture: &PictureLevel, opacity: f32) {
            let own = Rect::new(0.0, 0.0, picture.width().into(), picture.height().into());
            let r = to_px.transform_rect_bbox(own);
            let (from, to) = (r.origin(), (r.x1, r.y1));
            let width = picture.width();
            self.lines.push(format!(
                "image {width} {:.0} {:.0} {:.0} {:.0} {opacity}",
                from.x, from.y, to.0, to.1
            ));
        }
        fn push_clip(&mut self, _: Affine, _: &BezPath) {
            self.lines.push("clip".into());
        }
        fn pop_clip(&mut self) {
            self.lines.push("unclip".into());
        }
    }

    fn drawn(items: Vec<Item>, view: &View) -> Vec<String> {
        let mut log = Log::default();
        Layer::new(items).encode(view, &mut log);
        log.lines
    }

    fn view(zoom: f64) -> View {
        View::new((100, 100), Affine::scale(zoom))
    }

    fn square(at: f64) -> Item {
        Item::fill(Rect::new(at, at, at + 10.0, at + 10.0), Color::BLACK)
    }

    #[test]
    fn only_what_the_view_shows_is_drawn() {
        let items = || vec![square(0.0), square(500.0), square(50.0)];
        assert_eq!(drawn(items(), &view(1.0)), ["fill 0 0 1", "fill 50 50 1"]);
        assert_eq!(drawn(items(), &view(0.1)).len(), 3);
    }

    #[test]
    fn a_thin_line_keeps_a_pixel_and_its_dashes() {
        let line = |stroke| Item::stroke(Line::new((0.0, 5.0), (50.0, 5.0)), stroke, Color::BLACK);
        let items = || {
            vec![
                line(Stroke::new(2.0)),
                line(Stroke::new(2.0).dashed([8.0, 4.0])),
            ]
        };
        assert_eq!(drawn(items(), &view(1.0)), ["stroke 2.0 0", "stroke 2.0 2"]);
        assert_eq!(drawn(items(), &view(0.1)), ["stroke 1.0 0", "stroke 1.0 2"]);
    }

    #[test]
    fn a_placed_fragment_is_drawn_at_its_place_thinned_and_in_its_version() {
        let fragment = Arc::new(Fragment::new(vec![
            Level {
                px_from: 8.0,
                items: vec![square(0.0), square(0.0)],
            },
            Level {
                px_from: 0.0,
                items: vec![square(0.0)],
            },
        ]));
        let place = |x: f64| {
            Item::new(Op::Place {
                fragment: Arc::clone(&fragment),
                transform: Affine::translate((x, 0.0)),
                opacity: 0.5,
            })
        };
        let twice = [
            "fill 20 0 0.5",
            "fill 20 0 0.5",
            "fill 40 0 0.5",
            "fill 40 0 0.5",
        ];
        assert_eq!(drawn(vec![place(20.0), place(40.0)], &view(1.0)), twice);
        assert_eq!(drawn(vec![place(20.0)], &view(0.5)), ["fill 10 0 0.5"]);
    }

    #[test]
    fn a_text_is_left_out_when_small_and_hinted_on_a_pixel_row_below_twelve_pixels() {
        let block = TextBlock {
            runs: vec![crate::Run {
                font: FontData::new(peniko::Blob::new(Arc::new([])), 0),
                coords: Vec::new(),
                slant: None,
                glyphs: Vec::new(),
            }],
            width: 3.0,
            ascent: 1.0,
            ..TextBlock::default()
        };
        let block = Arc::new(block);
        let text = |turn: f64| {
            let at = Affine::translate((20.0, 20.3)) * Affine::rotate(turn) * Affine::scale(10.0);
            vec![Item::text(Arc::clone(&block), at, Color::BLACK)]
        };
        assert_eq!(drawn(text(0.0), &view(0.3)), [] as [&str; 0]);
        assert_eq!(drawn(text(0.0), &view(1.0)), ["glyphs 10.0 true 20.0"]);
        assert_eq!(drawn(text(0.0), &view(2.0)), ["glyphs 20.0 false 40.6"]);
        let upwards = -std::f64::consts::FRAC_PI_2;
        assert_eq!(drawn(text(upwards), &view(1.0)), ["glyphs 10.0 false 20.3"]);
    }

    #[test]
    fn a_picture_is_drawn_at_the_size_nearest_to_its_own() {
        let picture = crate::Picture::new((8, 8), vec![255; 8 * 8 * 4]).unwrap();
        let item = Item::image(picture, Rect::new(10.0, 20.0, 26.0, 36.0));
        assert_eq!(item.bounds(), Rect::new(10.0, 20.0, 26.0, 36.0));
        let items = || vec![item.clone()];
        assert_eq!(drawn(items(), &view(1.0)), ["image 8 10 20 26 36 1"]);
        // A pixel of it is half a pixel of the screen
        assert_eq!(drawn(items(), &view(0.25)), ["image 4 2 5 6 9 1"]);
    }

    #[test]
    fn a_clip_is_closed_after_its_items() {
        let clip = Item::new(Op::Clip {
            path: kurbo::Shape::to_path(&Rect::new(0.0, 0.0, 20.0, 20.0), 0.1),
            items: vec![square(5.0)],
        });
        let lines = drawn(vec![clip, square(30.0)], &view(1.0));
        assert_eq!(lines, ["clip", "fill 5 5 1", "unclip", "fill 30 30 1"]);
    }
}
