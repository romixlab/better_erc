//! What the tool in use is about to do: what it moves as it would be there, new wires and texts, the frame of a
//! selection, and the place the pointer snapped to.

use super::{Overlay, Showing, lit};
use crate::views::sheets::inks::paint;
use crate::views::sheets::scene::SheetScene;
use crate::views::sheets::shapes::{LINE, boxed, point, polyline, solid};
use crate::views::sheets::words::{self, Words};
use better_erc::analysis::scene::ItemKind;
use better_erc::edit::{ItemId, Preview, SnapKind, SnapPoint, Taking};
use better_erc::model::geometry::{DrawnField, HAlign, Rect, Segment};
use better_erc::model::layout::Pt;
use better_erc::workspace::query::SheetItem;
use paint_list::kurbo::Circle;
use paint_list::{Item, Stroke, Typesetter};

pub(super) struct ToolPreview;

/// The width of an outline, pixels
const PX: f64 = 1.5;
/// The height of the capitals of a new text, KiCad's default, nanometres
const TEXT: i64 = 1_270_000;
/// From a new text to the wire it is on, nanometres
const ABOVE: i64 = 254_000;
/// How far the mark of a snapped place reaches from it, nanometres
const MARK: i64 = 635_000;

impl Overlay for ToolPreview {
    const NAME: &'static str = "preview";
    type Key = Preview;

    fn key(on: &Showing<'_>) -> Self::Key {
        on.preview.clone()
    }

    fn build(preview: &Self::Key, scene: &SheetScene) -> Vec<Item> {
        if *preview == Preview::default() {
            return Vec::new();
        }
        let mut ghost = Ghost {
            scene,
            typesetter: None,
            items: Vec::new(),
        };
        for (id, by) in &preview.moved {
            ghost.item(id, *by);
        }
        for (symbol, field, by) in &preview.moved_fields {
            ghost.fields(symbol, *by, |f| f.name == *field);
        }
        for wire in &preview.wires {
            ghost.wire(*wire);
        }
        for (at, text) in &preview.texts {
            ghost.text(*at, text);
        }
        if let Some(frame) = preview.frame {
            ghost.frame(frame, preview.taking);
        }
        if let Some(place) = preview.snapped {
            ghost.mark(place);
        }
        ghost.items
    }
}

/// Draws what is not there yet, in the colour of the selection
struct Ghost<'a> {
    scene: &'a SheetScene,
    /// Made for the first text: most previews have none, and this one is made again at every step of a drag
    typesetter: Option<Typesetter>,
    items: Vec<Item>,
}

impl Ghost<'_> {
    /// An item with all that belongs to it, at its new place
    fn item(&mut self, id: &ItemId, by: Pt) {
        let ink = self.scene.inks.selected;
        let items = self.scene.drawing.items().iter();
        let own = items.filter(|i| i.uuid == id.0 && is_outlined(i.kind));
        let moved_items = own.map(|i| SheetItem {
            rect: moved_box(i.rect, by),
            line: i.line.map(|l| Segment::new(moved(l.a, by), moved(l.b, by))),
            ..i.clone()
        });
        self.items.extend(moved_items.map(|i| lit(&i, PX, ink)));
        self.fields(id, by, |_| true);
    }

    /// The shown fields of a symbol that are `wanted`, at their new place
    fn fields(&mut self, id: &ItemId, by: Pt, wanted: impl Fn(&DrawnField) -> bool) {
        let scene = self.scene;
        let drawing = &scene.drawing;
        let symbols = drawing.geometry().symbols.iter().enumerate();
        for (at, symbol) in symbols.filter(|(_, s)| s.uuid == id.0) {
            for field in symbol.fields.iter().filter(|f| !f.hidden && wanted(f)) {
                let text = drawing.field_text(at, field);
                let words = Words {
                    text: &text,
                    bbox: moved_box(field.text.bbox, by),
                    ..Words::from(&field.text)
                };
                self.words(words);
            }
        }
    }

    fn wire(&mut self, wire: Segment) {
        let ink = paint(self.scene.inks.selected);
        let line = polyline(&[wire.a, wire.b]);
        self.items.push(Item::stroke(line, outline(), ink));
    }

    /// A new text to the right of its connection point, and above the wire it is on
    fn text(&mut self, at: Pt, text: &str) {
        let width = TEXT * text.chars().count() as i64;
        let bottom = at.y - ABOVE;
        let words = Words {
            text,
            height: TEXT,
            bbox: Rect::of(Pt::new(at.x, bottom - TEXT), Pt::new(at.x + width, bottom)),
            vertical: false,
            halign: HAlign::Left,
            is_bold: false,
            is_italic: false,
        };
        self.words(words);
    }

    fn words(&mut self, words: Words<'_>) {
        let typesetter = self.typesetter.get_or_insert_with(|| {
            words::typesetter().expect("the app has its fonts in the binary")
        });
        let item = words.set(typesetter, self.scene.inks.selected);
        self.items.extend(item);
    }

    /// Dashed for a frame that also takes what it touches
    fn frame(&mut self, frame: Rect, taking: Taking) {
        let ink = paint(self.scene.inks.selected);
        let line = match taking {
            Taking::Whole => outline(),
            Taking::Touched => outline().dashed([6.0, 4.0]),
        };
        self.items.push(Item::stroke(boxed(frame), line, ink));
    }

    /// A ring around a place something is connected at, a cross at a point of the grid
    fn mark(&mut self, place: SnapPoint) {
        let ink = paint(self.scene.inks.selected);
        let at = place.at;
        if place.kind != SnapKind::Grid {
            let ring = Circle::new(point(at), MARK as f64);
            self.items.push(Item::stroke(ring, outline(), ink));
            return;
        }
        let end = |x: i64, y: i64| Pt::new(at.x + x * MARK, at.y + y * MARK);
        for ends in [[end(-1, 0), end(1, 0)], [end(0, -1), end(0, 1)]] {
            self.items
                .push(Item::stroke(polyline(&ends), outline(), ink));
        }
    }
}

/// Whether an item is outlined where it goes. The fields of a symbol are drawn as texts, and the texts of a pin are
/// left out: a box around each would hide the pin.
fn is_outlined(kind: ItemKind) -> bool {
    !matches!(
        kind,
        ItemKind::Field | ItemKind::PinName | ItemKind::PinNumber
    )
}

fn outline() -> Stroke {
    Stroke {
        px_min: PX,
        ..solid(LINE)
    }
}

fn moved(p: Pt, by: Pt) -> Pt {
    Pt::new(p.x + by.x, p.y + by.y)
}

fn moved_box(r: Rect, by: Pt) -> Rect {
    Rect::of(moved(r.min, by), moved(r.max, by))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::{PARTS, scene};
    use paint_list::Layer;
    use paint_list::kurbo;

    /// Ten steps of the grid to the right, four down
    const BY: Pt = Pt::new(12_700_000, 5_080_000);

    fn bounds(preview: &Preview, scene: &SheetScene) -> kurbo::Rect {
        Layer::new(ToolPreview::build(preview, scene)).bounds()
    }

    fn assert_near(a: kurbo::Rect, b: kurbo::Rect) {
        let apart = [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1];
        assert!(apart.iter().all(|d| d.abs() < 10.0), "{a:?} and {b:?}");
    }

    fn body(scene: &SheetScene, name: &str) -> SheetItem {
        let mut items = scene.drawing.items().iter();
        let found = items.find(|i| i.kind == ItemKind::Body && i.name == name);
        found.expect("the part is on the sheet").clone()
    }

    #[test]
    fn a_moved_part_is_drawn_where_it_goes() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let part = body(&scene, "R501");
        let at = |by| Preview {
            moved: vec![(ItemId(part.uuid.clone()), by)],
            ..Preview::default()
        };
        let before = bounds(&at(Pt::default()), &scene);
        assert!(before.contains_rect(boxed(part.rect)), "{before:?}");
        let by = point(BY).to_vec2();
        assert_near(bounds(&at(BY), &scene), before + by);
    }

    #[test]
    fn a_moved_field_is_drawn_without_its_part() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let part = body(&scene, "R501");
        let preview = Preview {
            moved_fields: vec![(ItemId(part.uuid.clone()), "Value".into(), BY)],
            ..Preview::default()
        };
        let items = ToolPreview::build(&preview, &scene);
        assert_eq!(items.len(), 1);
        let symbols = &scene.drawing.geometry().symbols;
        let symbol = &symbols[part.symbol.expect("a body has its symbol")];
        let mut fields = symbol.fields.iter();
        let field = fields.find(|f| f.name == "Value").unwrap();
        let to = boxed(moved_box(field.text.bbox, BY));
        assert!(to.contains(items[0].bounds().center()), "{items:?}");
    }

    #[test]
    fn new_wires_a_frame_and_the_snapped_place_are_drawn() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let (a, b) = (Pt::new(0, 0), Pt::new(12_700_000, 0));
        let of = |preview: Preview| ToolPreview::build(&preview, &scene).len();
        assert_eq!(of(Preview::default()), 0);
        let wires = Preview {
            wires: vec![Segment::new(a, b)],
            ..Preview::default()
        };
        assert_eq!(of(wires), 1);
        let frame = Preview {
            frame: Some(Rect::of(a, BY)),
            ..Preview::default()
        };
        assert_eq!(of(frame), 1);
        for (kind, count) in [(SnapKind::Pin, 1), (SnapKind::Grid, 2)] {
            let snapped = Preview {
                snapped: Some(SnapPoint { at: a, kind }),
                ..Preview::default()
            };
            assert_eq!(of(snapped), count, "{kind:?}");
        }
    }

    #[test]
    fn a_new_text_is_above_its_connection_point() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let preview = Preview {
            texts: vec![(BY, "SDA".into())],
            ..Preview::default()
        };
        let middle = bounds(&preview, &scene).center();
        let at = point(BY);
        assert!(middle.x > at.x && middle.y < at.y, "{middle:?}");
    }
}
