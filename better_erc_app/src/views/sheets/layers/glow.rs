//! The glow of the nets that are on in the shown state (VIEW-66), under every other layer. A net for which berc cannot
//! tell has a dashed line in a quiet colour; one that is off has nothing.
//!
//! It is drawn once for a state and a sheet. What moves along the wires is no part of it: `charge.rs`.

use super::{Overlay, Showing};
use crate::views::sheets::inks::paint;
use crate::views::sheets::scene::SheetScene;
use crate::views::sheets::shapes::point;
use better_erc::workspace::query::{PoweredWires, SheetPower};
use paint_list::kurbo::BezPath;
use paint_list::{Item, Stroke};
use std::sync::Arc;

pub(super) struct Glow;

/// One line of the glow: its width in nanometres and at least pixels, and how much of the colour it has
#[derive(Clone, Copy, Debug)]
struct Halo {
    width: f64,
    px: f64,
    strength: f32,
}

/// From the outside to the wire, each over the last one. Together they are weak enough that a text under them stays
/// legible.
const HALOS: [Halo; 3] = [
    Halo {
        width: 2_400_000.0,
        px: 9.0,
        strength: 0.06,
    },
    Halo {
        width: 1_400_000.0,
        px: 6.0,
        strength: 0.07,
    },
    Halo {
        width: 700_000.0,
        px: 3.5,
        strength: 0.08,
    },
];

/// The line of a net in doubt
const DOUBT: Halo = Halo {
    width: 900_000.0,
    px: 4.0,
    strength: 0.3,
};

/// Its dashes and gaps, in line widths
const DASHES: [f64; 2] = [1.5, 1.5];

/// The nets with power, by the answer they come from; `None` without the glow
#[derive(Clone, Debug)]
pub(super) struct Shown(Option<Arc<SheetPower>>);

impl PartialEq for Shown {
    /// An answer stays the same one until the design or the state changes
    fn eq(&self, other: &Shown) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Overlay for Glow {
    const NAME: &'static str = "glow";
    type Key = Shown;

    fn key(on: &Showing<'_>) -> Shown {
        Shown(on.powered.power.clone().filter(|_| on.powered.glows))
    }

    fn build(shown: &Shown, scene: &SheetScene) -> Vec<Item> {
        let wires = || shown.0.iter().flat_map(|p| &p.wires);
        let mut items = Vec::new();
        if let Some(path) = path(wires().filter(|w| w.is_on)) {
            items.extend(HALOS.map(|halo| {
                let ink = paint(scene.inks.wire.gamma_multiply(halo.strength));
                Item::stroke(path.clone(), halo.stroke(), ink)
            }));
        }
        if let Some(path) = path(wires().filter(|w| !w.is_on)) {
            let ink = paint(scene.inks.quiet.gamma_multiply(DOUBT.strength));
            items.push(Item::stroke(path, DOUBT.stroke().dashed(DASHES), ink));
        }
        items
    }
}

impl Halo {
    fn stroke(self) -> Stroke {
        Stroke {
            px_min: self.px,
            ..Stroke::new(self.width)
        }
    }
}

/// The lines of these wires, `None` without any. They are one path, so that no place is covered twice where they meet.
fn path<'a>(wires: impl Iterator<Item = &'a PoweredWires>) -> Option<BezPath> {
    let mut path = BezPath::new();
    for line in wires.flat_map(|w| &w.lines) {
        path.move_to(point(line.a));
        path.line_to(point(line.b));
    }
    (!path.elements().is_empty()).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::inks::Inks;
    use crate::views::sheets::support::{CHARGE, inks, of_file};
    use better_erc::kicad::theme::kicad_default;
    use better_erc::model::Pt;
    use better_erc::model::geometry::Segment;
    use egui::Color32;
    use paint_list::kurbo::{Affine, Point};
    use paint_list::{Layer, Op, View};
    use paint_vello::Cpu;
    use std::path::Path;
    use ve_theme::Tokens;
    use ve_theme::contrast::{AA_TEXT, contrast};

    const THEMES: [egui::Theme; 2] = [egui::Theme::Light, egui::Theme::Dark];

    /// The least contrast of a mark or a large text (WCAG 2)
    const AA_MARK: f32 = 3.0;

    fn charge(theme: egui::Theme) -> (SheetScene, SheetPower) {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(CHARGE);
        of_file(&file, "charge", |on, sheet| {
            let drawing = on.sheet(sheet).unwrap();
            let power = on.sheet_power(sheet).unwrap();
            (SheetScene::new(drawing, inks(theme)), power)
        })
    }

    fn glow(scene: &SheetScene, power: SheetPower) -> Layer {
        Layer::new(Glow::build(&Shown(Some(Arc::new(power))), scene))
    }

    /// The colour of a point on the paper, millimetres, with this layer alone
    fn colour(scene: &SheetScene, layer: &Layer, (x, y): (f64, f64)) -> [u8; 3] {
        // Ten pixels to the millimetre, with the point in the middle of the picture
        let at = Point::new(x * 1e6, y * 1e6);
        let to_px = Affine::translate((10.0, 10.0))
            * Affine::scale(1e-5)
            * Affine::translate(-at.to_vec2());
        let view = View::new((20, 20), to_px);
        let picture = Cpu::new().picture(&view, paint(scene.inks.paper), &[layer]);
        let picture = picture.unwrap();
        let [r, g, b, _] = picture.rgba.as_chunks::<4>().0[20 * 10 + 10];
        [r, g, b]
    }

    /// A colour with these lines of the glow over it
    fn under(halos: &[Halo], ink: Color32, wire: Color32) -> Color32 {
        halos.iter().fold(ink, |under, halo| {
            let mix = |a: u8, b: u8| {
                let (a, b) = (f32::from(a), f32::from(b));
                (a + (b - a) * halo.strength).round() as u8
            };
            Color32::from_rgb(
                mix(under.r(), wire.r()),
                mix(under.g(), wire.g()),
                mix(under.b(), wire.b()),
            )
        })
    }

    #[test]
    fn a_text_under_the_glow_stays_legible_in_every_theme() {
        let kicad = Inks::from_theme(&kicad_default(), &Tokens::for_theme(egui::Theme::Light));
        for inks in THEMES.map(inks).into_iter().chain([kicad]) {
            // The innermost line is on the wire, where no text is: a label stands above it
            let near = &HALOS[..2];
            let paper = under(near, inks.paper, inks.wire);
            for text in [inks.text, inks.reference, inks.value] {
                let found = contrast(under(near, text, inks.wire), paper);
                assert!(found >= AA_TEXT, "{text:?}: {found}");
            }
            let paper = under(&HALOS, inks.paper, inks.wire);
            let number = under(&HALOS, inks.pin_number, inks.wire);
            // The selection is drawn over the glow
            for mark in [number, inks.selected] {
                let found = contrast(mark, paper);
                assert!(found >= AA_MARK, "{mark:?}: {found}");
            }
        }
    }

    #[test]
    fn a_net_that_is_on_one_in_doubt_and_one_that_is_off_look_different() {
        for theme in THEMES {
            let (scene, power) = charge(theme);
            let layer = glow(&scene, power);
            let paper = scene.inks.paper;
            let paper = [paper.r(), paper.g(), paper.b()];
            // On the wire of +5V, and a millimetre beside it
            assert_ne!(colour(&scene, &layer, (50.0, 48.26)), paper);
            assert_ne!(colour(&scene, &layer, (50.0, 49.26)), paper);
            // No wire is there
            assert_eq!(colour(&scene, &layer, (50.0, 75.0)), paper);
            let dashed = layer.items().iter().filter(|i| match i.op() {
                Op::Stroke { stroke, .. } => !stroke.dashes.is_empty(),
                _ => false,
            });
            assert_eq!(dashed.count(), 1, "+1V8 is in doubt");
            assert_ne!(scene.inks.quiet, scene.inks.wire);
        }
    }

    #[test]
    fn without_power_there_is_nothing_to_draw() {
        let (scene, _) = charge(egui::Theme::Light);
        assert!(glow(&scene, SheetPower::default()).items().is_empty());
        assert!(Glow::build(&Shown(None), &scene).is_empty());
    }

    #[test]
    fn a_net_in_doubt_has_the_dashed_line_alone() {
        let (scene, _) = charge(egui::Theme::Light);
        let line = Segment::new(Pt::new(0, 0), Pt::new(10_000_000, 0));
        let wires = PoweredWires {
            net: Arc::new([]),
            is_on: false,
            lines: vec![line],
            runs: Vec::new(),
        };
        let of = |is_on| {
            let wires = vec![PoweredWires {
                is_on,
                ..wires.clone()
            }];
            glow(&scene, SheetPower { wires }).items().len()
        };
        assert_eq!((of(false), of(true)), (1, HALOS.len()));
    }

    #[test]
    fn the_layer_is_built_again_for_another_answer_only() {
        let answer = Arc::new(SheetPower::default());
        let shown = Shown(Some(Arc::clone(&answer)));
        assert_eq!(shown, Shown(Some(answer)));
        assert_ne!(shown, Shown(Some(Arc::new(SheetPower::default()))));
        assert_ne!(shown, Shown(None));
    }
}
