//! Parts without power in the shown power state (VIEW-14): grey when off, in a dotted frame when berc cannot tell.
//! With everything on there are such parts too: one held off for good, one on a rail whose source is not known.

use super::{AROUND, Overlay, Showing, rounded};
use crate::session::{Query, Session};
use crate::views::sheets::inks::paint;
use crate::views::sheets::scene::SheetScene;
use crate::views::sheets::shapes::{LINE, boxed};
use better_erc::analysis::scene::ItemKind;
use better_erc::workspace::query::{SheetItem, Supply};
use better_erc::workspace::{ItemRef, Scope, Selection};
use paint_list::kurbo::{BezPath, Shape};
use paint_list::{Item, Stroke};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(super) struct Power;

/// How much of the paper's colour lies over a part without power: its texts can still be read
const VEIL: f32 = 0.65;

/// How far a box's path may be from the box, nanometres; its lines are straight, so it is exact
const TOLERANCE: f64 = 1.0;

/// The parts that are not known to have power, each with the reason
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Unpowered {
    off: BTreeMap<ItemRef, String>,
    /// Parts for which berc cannot tell
    unknown: BTreeMap<ItemRef, String>,
}

impl Unpowered {
    /// The reason of the first of `items` that has one, in the words of the Power view
    fn reason(&self, items: &[ItemRef]) -> Option<String> {
        items.iter().find_map(|item| {
            let off = self.off.get(item).map(|why| format!("Off: {why}"));
            let in_doubt = || {
                let why = self.unknown.get(item)?;
                Some(format!("berc cannot tell whether it is on: {why}"))
            };
            off.or_else(in_doubt)
        })
    }
}

/// The parts of the boards that are not known to have power in the chosen state
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct UnpoweredQuery;

impl Query for UnpoweredQuery {
    type Answer = Unpowered;

    fn run(&self, on: &Selection) -> Unpowered {
        let mut out = Unpowered::default();
        for row in on.parts() {
            let (parts, reason) = match row.supply {
                Some(Supply::Off { reason, .. }) => (&mut out.off, reason),
                Some(Supply::Unknown { reason, .. }) => (&mut out.unknown, reason),
                // A part on no rail has no supply to lose
                Some(Supply::On) | None => continue,
            };
            parts.insert(row.part.item, reason);
        }
        out
    }
}

/// What the layer shows
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Shown {
    /// The first answer is on its way
    Nothing,
    Parts(Arc<Unpowered>),
    /// The query failed: it is known of no part whether it has power
    NoAnswer,
}

impl Overlay for Power {
    const NAME: &'static str = "power";
    type Key = Shown;

    fn key(on: &Showing<'_>) -> Shown {
        let reply = on.session.ask(on.scope, &UnpoweredQuery);
        match (reply.error, reply.value) {
            (Some(_), _) => Shown::NoAnswer,
            (None, Some(parts)) => Shown::Parts(parts),
            (None, None) => Shown::Nothing,
        }
    }

    fn build(shown: &Shown, scene: &SheetScene) -> Vec<Item> {
        let (off, unknown) = match shown {
            Shown::Nothing => return Vec::new(),
            Shown::Parts(parts) => (
                symbols(scene, |i| parts.off.contains_key(i)),
                symbols(scene, |i| parts.unknown.contains_key(i)),
            ),
            Shown::NoAnswer => (BTreeSet::new(), symbols(scene, |_| true)),
        };
        let mut items = Vec::new();
        items.extend(veil(scene, &off));
        items.extend(unknown.iter().filter_map(|s| dotted(scene, *s)));
        items
    }
}

/// Why it is not known which parts have power; `None` when it is
pub(super) fn failure(session: &Session, scope: &Scope) -> Option<String> {
    session.ask(scope, &UnpoweredQuery).error
}

/// Why the first of `items` that is off or in doubt is so, as a line for a tooltip; `None` when none is, and when the
/// query failed, which [`failure`] tells
pub(super) fn reason(session: &Session, scope: &Scope, items: &[ItemRef]) -> Option<String> {
    let reply = session.ask(scope, &UnpoweredQuery);
    let parts = reply.value.filter(|_| reply.error.is_none())?;
    parts.reason(items)
}

/// The symbols of the parts that `is_meant` picks, by their place in the drawing: every unit of a part on the sheet
fn symbols(scene: &SheetScene, is_meant: impl Fn(&ItemRef) -> bool) -> BTreeSet<usize> {
    let items = scene.drawing.items().iter();
    // These two stand for the part, the pins and their texts for a pin
    let of_part = items.filter(|i| matches!(i.kind, ItemKind::Body | ItemKind::Field));
    let meant = of_part.filter(|i| i.items.iter().any(&is_meant));
    meant.filter_map(|i| i.symbol).collect()
}

/// The paper's colour over all that is drawn of these symbols; `None` without any. It is one path, so that what lies
/// in two boxes, as a pin's name in the body, is not covered twice.
fn veil(scene: &SheetScene, symbols: &BTreeSet<usize>) -> Option<Item> {
    let items = scene.drawing.items().iter();
    let covered = items.filter(|i| i.symbol.is_some_and(|s| symbols.contains(&s)));
    let mut path = BezPath::new();
    for item in covered {
        // The box of a pin is a line without a width
        let around = boxed(item.rect).inflate(LINE as f64, LINE as f64);
        path.extend(around.path_elements(TOLERANCE));
    }
    let colour = paint(scene.inks.paper.gamma_multiply(VEIL));
    (!symbols.is_empty()).then(|| Item::fill(path, colour))
}

/// A dotted frame around the body of a symbol, or around its fields when it has none
fn dotted(scene: &SheetScene, symbol: usize) -> Option<Item> {
    let of_symbol = || {
        let items = scene.drawing.items().iter();
        items.filter(move |i| i.symbol == Some(symbol))
    };
    let boxes = |kind: ItemKind| {
        let of_kind = of_symbol().filter(move |i: &&SheetItem| i.kind == kind);
        of_kind.map(|i| boxed(i.rect)).reduce(|a, b| a.union(b))
    };
    let frame = boxes(ItemKind::Body).or_else(|| boxes(ItemKind::Field))?;
    let line = Stroke::new(AROUND / 2.0).dashed([1.0, 2.0]);
    let around = rounded(frame.inflate(AROUND, AROUND));
    Some(Item::stroke(around, line, paint(scene.inks.quiet)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::{PARTS, scene};
    use better_erc::workspace::query::SwitchOff;
    use better_erc::workspace::{OpenSpec, ProjectName, Workspace, WorkspaceOptions};
    use paint_list::kurbo::{Affine, Rect};
    use paint_list::{Layer, Op, View};
    use paint_vello::Cpu;
    use std::path::Path;
    use std::time::Duration;

    /// Only a hang takes this long
    const HANG: Duration = Duration::from_secs(120);

    /// The MCU on the root sheet switches +3V3_SENS, which supplies some of the parts on the sheet `Sensors`
    const SENSORS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";

    /// A workspace with one test schematic
    fn opened(design: &str) -> (Workspace, ProjectName) {
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
        let (workspace, _events) = Workspace::new(WorkspaceOptions {
            watch: false,
            ..WorkspaceOptions::default()
        });
        let path = sources.join(format!("{design}.kicad_sch"));
        let project = workspace.open(OpenSpec::new(path));
        assert!(workspace.wait_idle(HANG), "a load hangs");
        (workspace, project)
    }

    /// The answer for the sensors design in the state that takes away +3V3_SENS and the fewest other rails
    fn without_sensors() -> Unpowered {
        let (workspace, project) = opened(SENSORS);
        let graphs = workspace.select(&Scope::default()).power();
        let mut rails = graphs.iter().flat_map(|g| &g.rails);
        let rail = rails.find(|r| r.net.name == "+3V3_SENS").unwrap();
        let SwitchOff::Possible { states } = &rail.switch_off else {
            panic!("{:?}", rail.switch_off);
        };
        workspace
            .set_power_state(&project, Some(&states[0]))
            .unwrap();
        UnpoweredQuery.run(&workspace.select(&Scope::default()))
    }

    fn body<'a>(scene: &'a SheetScene, name: &str) -> &'a SheetItem {
        let mut items = scene.drawing.items().iter();
        let found = items.find(|i| i.kind == ItemKind::Body && i.name == name);
        found.unwrap_or_else(|| panic!("no body of {name}"))
    }

    /// The part of a body, with a reason
    fn because(body: &SheetItem) -> BTreeMap<ItemRef, String> {
        let items = body.items.iter();
        items
            .map(|i| (i.clone(), "J1 is absent".to_owned()))
            .collect()
    }

    /// The parts of the sheet whose body and fields the layer covers, sorted. A symbol without graphics has no body.
    fn covered(layer: &[Item], scene: &SheetScene) -> Vec<String> {
        let is_covered = |item: &SheetItem| {
            let at = boxed(item.rect).center();
            layer.iter().any(|i| match i.op() {
                Op::Fill { path, .. } => path.contains(at),
                _ => false,
            })
        };
        let mut parts: BTreeMap<&ItemRef, bool> = BTreeMap::new();
        let items = scene.drawing.items().iter();
        for item in items.filter(|i| matches!(i.kind, ItemKind::Body | ItemKind::Field)) {
            for part in item.items.iter() {
                *parts.entry(part).or_insert(true) &= is_covered(item);
            }
        }
        let names = parts.into_iter().filter(|(_, is_covered)| *is_covered);
        let mut names: Vec<String> = names
            .map(|(part, _)| part.to_string().rsplit('/').next().unwrap().to_owned())
            .collect();
        names.sort();
        names
    }

    /// The largest difference of a colour channel from the paper within `area`, with these layers drawn
    fn contrast(scene: &SheetScene, layers: &[&Layer], area: Rect) -> u8 {
        let scale = 200.0 / area.width();
        let size = (200, (area.height() * scale).ceil() as u16);
        let to_px = Affine::scale(scale) * Affine::translate(-area.origin().to_vec2());
        let paper = scene.inks.paper;
        let picture = Cpu::new().picture(&View::new(size, to_px), paint(paper), layers);
        let picture = picture.unwrap();
        let pixels = picture.rgba.as_chunks::<4>().0.iter();
        let far = pixels.flat_map(|p| (0..3).map(|c| p[c].abs_diff(paper[c])));
        far.max().unwrap()
    }

    #[test]
    fn a_state_greys_the_parts_of_the_rail_it_takes_away_and_no_others() {
        let shown = Shown::Parts(Arc::new(without_sensors()));
        let sensors = scene(SENSORS, "Sensors", egui::Theme::Dark);
        let layer = Power::build(&shown, &sensors);
        // R1, R2 and U7 are on +3V3, which stays on
        assert_eq!(covered(&layer, &sensors), ["R3", "R4", "U4", "U5", "U6"]);
        let root = scene(SENSORS, "i2c-11_sensors_on_second_sheet", egui::Theme::Dark);
        assert_eq!(covered(&Power::build(&shown, &root), &root), [""; 0]);
    }

    /// The names of the parts that are off and of those in doubt, with no state chosen
    fn with_everything_on(design: &str) -> [Vec<String>; 2] {
        let (workspace, _project) = opened(design);
        let parts = UnpoweredQuery.run(&workspace.select(&Scope::default()));
        [parts.off, parts.unknown].map(|of| {
            let names = of.keys().map(ToString::to_string);
            let names = names.map(|n| n.rsplit('/').next().unwrap().to_owned());
            names.collect()
        })
    }

    #[test]
    fn with_everything_on_a_part_may_be_off_or_in_doubt() {
        // Its supply +1V8 comes from an enable loop, which never starts
        let [off, unknown] = with_everything_on("seq-2_enable_loops");
        let r3 = "R3".to_owned();
        assert!(off.contains(&r3), "{off:?}");
        assert!(!unknown.contains(&r3), "{unknown:?}");
        // What switches their supply +3V3_SW is not known
        let [off, unknown] = with_everything_on("rail-5_unsourced_rail");
        for name in ["U6", "U7"].map(str::to_owned) {
            assert!(unknown.contains(&name), "{name}: {unknown:?}");
            assert!(!off.contains(&name), "{name}: {off:?}");
        }
        let nothing: [Vec<String>; 2] = Default::default();
        assert_eq!(with_everything_on(SENSORS), nothing, "each rail is on");
    }

    #[test]
    fn a_part_says_why_it_is_off_or_in_doubt() {
        let reason = |design: &str, names: &[&str]| {
            let (workspace, _project) = opened(design);
            let items = names.iter().map(|n| format!("{design}:{design}/{n}"));
            let items: Vec<ItemRef> = items.map(|i| i.parse().unwrap()).collect();
            let parts = UnpoweredQuery.run(&workspace.select(&Scope::default()));
            parts.reason(&items)
        };
        let off = reason("seq-2_enable_loops", &["R3"]).unwrap();
        assert!(off.starts_with("Off: "), "{off}");
        let doubt = "berc cannot tell whether it is on: what switches Q1 is not known: nothing sets Q1.1 (G)";
        let unsourced = "rail-5_unsourced_rail";
        assert_eq!(reason(unsourced, &["U6"]).as_deref(), Some(doubt));
        // The first item has none
        assert_eq!(reason(unsourced, &["U6.1", "U7"]).as_deref(), Some(doubt));
        assert_eq!(reason(unsourced, &["U6.1"]), None);
        assert_eq!(reason(unsourced, &[]), None);
    }

    #[test]
    fn a_grey_part_is_covered_with_its_pins_and_fields() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let part = body(&scene, "R501");
        let parts = Unpowered {
            off: because(part),
            unknown: BTreeMap::new(),
        };
        let layer = Power::build(&Shown::Parts(Arc::new(parts)), &scene);
        let [veil] = layer.as_slice() else {
            panic!("{layer:?}");
        };
        let items = scene.drawing.items().iter();
        for item in items.filter(|i| i.symbol == part.symbol) {
            let rect = boxed(item.rect);
            let all = veil.bounds().union(rect);
            assert_eq!(all, veil.bounds(), "{:?} {}", item.kind, item.name);
        }
        assert_eq!(covered(&layer, &scene), ["R501"]);
    }

    #[test]
    fn a_grey_part_is_drawn_faint_and_its_neighbour_as_before() {
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let scene = scene(PARTS, PARTS, theme);
            let (off, on) = (body(&scene, "U506"), body(&scene, "U502"));
            let parts = Unpowered {
                off: because(off),
                unknown: BTreeMap::new(),
            };
            let veil = Layer::new(Power::build(&Shown::Parts(Arc::new(parts)), &scene));
            let seen = |part: &SheetItem| {
                let area = boxed(part.rect);
                let plain = contrast(&scene, &[&scene.picture], area);
                (plain, contrast(&scene, &[&scene.picture, &veil], area))
            };
            let (plain, veiled) = seen(off);
            assert!(veiled > 0, "it can still be read");
            assert!(
                f32::from(veiled) < 0.5 * f32::from(plain),
                "{theme:?}: {veiled} of {plain}"
            );
            let (plain, beside) = seen(on);
            assert_eq!(beside, plain, "{theme:?}");
        }
    }

    #[test]
    fn a_part_in_doubt_has_a_frame_and_is_not_grey() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let part = body(&scene, "R501");
        let parts = Unpowered {
            off: BTreeMap::new(),
            unknown: because(part),
        };
        let layer = Power::build(&Shown::Parts(Arc::new(parts)), &scene);
        let [frame] = layer.as_slice() else {
            panic!("{layer:?}");
        };
        assert!(matches!(frame.op(), Op::Stroke { stroke, .. } if !stroke.dashes.is_empty()));
        assert!(frame.bounds().contains(boxed(part.rect).center()));
        assert_eq!(covered(&layer, &scene), [""; 0]);
    }

    #[test]
    fn a_failed_query_leaves_every_part_in_doubt() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let layer = Power::build(&Shown::NoAnswer, &scene);
        let items = scene.drawing.items().iter();
        let of_parts = items.filter(|i| i.kind == ItemKind::Body && !i.items.is_empty());
        assert_eq!(layer.len(), of_parts.count());
        assert_eq!(covered(&layer, &scene), [""; 0]);
    }

    #[test]
    fn with_every_part_on_the_layer_is_empty() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        assert!(Power::build(&Shown::Nothing, &scene).is_empty());
        let all_on = Shown::Parts(Arc::default());
        assert!(Power::build(&all_on, &scene).is_empty());
    }
}
