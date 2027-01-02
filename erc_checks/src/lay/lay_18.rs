//! `LAY-18` No keep-out under the antenna or around the crystal

use super::NM_PER_MM;
use super::lay_43::{shown, way};
use crate::meta::*;
use crate::rf::rf_ports::is_antenna;
use crate::text::{and_list, first_of};
use crate::{Ctx, Finding};
use erc_analysis::board::copper::{Pour, pad_outlines, pads, pads_gap, poured, tracks, vias};
use erc_analysis::board::path::{Hole, Leg};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_model::layout::{
    BoardData, Footprint, FootprintId, Geom, LayerKind, Layout, PadId, Pt, Side,
};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay18;

static META: CheckMeta = CheckMeta {
    id: "LAY-18",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
        Need::Board(BoardData::Fills),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "crystal_clearance",
            default: 0.25,
            unit: "mm",
            doc: "how close to a crystal, from the edge of its pads, another signal may run with no ground between them",
            choices: &[],
        },
        Param {
            name: "pin_distance",
            default: 12.0,
            unit: "mm",
            doc: "the farthest a crystal may be from the pins of its oscillator, from pad edge to pad edge",
            choices: &[],
        },
    ],
};

/// Closer than this counts as touching, nm
const TOUCHING_NM: f64 = 1.0;

/// How many items a message names before it counts the rest
const NAMED_MAX: usize = 6;

/// The convex outline around some points
fn hull(mut points: Vec<Pt>) -> Vec<Pt> {
    points.sort_unstable();
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let turns_right = |a: Pt, b: Pt, c: Pt| {
        let (ab, ac) = ((b.x - a.x, b.y - a.y), (c.x - a.x, c.y - a.y));
        i128::from(ab.0) * i128::from(ac.1) <= i128::from(ab.1) * i128::from(ac.0)
    };
    let half = |points: &mut dyn Iterator<Item = Pt>| {
        let mut side: Vec<Pt> = Vec::new();
        for p in points {
            while let [.., a, b] = side.as_slice() {
                if !turns_right(*a, *b, p) {
                    break;
                }
                side.pop();
            }
            side.push(p);
        }
        side.pop();
        side
    };
    let mut out = half(&mut points.iter().copied());
    out.extend(half(&mut points.iter().rev().copied()));
    out
}

fn centre(outline: &[Pt]) -> Pt {
    let n = outline.len().max(1) as i64;
    Pt::new(
        outline.iter().map(|p| p.x).sum::<i64>() / n,
        outline.iter().map(|p| p.y).sum::<i64>() / n,
    )
}

/// The corners of the copper drawn in a footprint, besides its pads
fn drawn_copper(f: &Footprint) -> Vec<Pt> {
    f.graphics
        .iter()
        .filter(|s| s.layer.kind() == LayerKind::Copper)
        .flat_map(|s| match &s.geom {
            Geom::Line(a, b) | Geom::Rect(a, b) => vec![*a, *b],
            Geom::Circle { center, .. } => vec![*center],
            Geom::Arc { start, mid, end } => vec![*start, *mid, *end],
            Geom::Poly(corners) => corners.clone(),
            Geom::Bezier(controls) => controls.to_vec(),
        })
        .collect()
}

/// A part on the board and the place its copper takes
struct Placed<'l> {
    id: FootprintId,
    footprint: &'l Footprint,
    outline: Vec<Pt>,
    /// The nets of its pads, by the board
    nets: BTreeSet<&'l str>,
}

impl<'l> Placed<'l> {
    fn of(layout: &'l Layout, part: PartId) -> Option<Placed<'l>> {
        let i = layout
            .footprints
            .iter()
            .position(|f| f.part == Some(part))?;
        let f = &layout.footprints[i];
        let own = || f.pads.iter().map(move |id| layout.pad(*id));
        let mut points: Vec<Pt> = own().flat_map(pad_outlines).flatten().collect();
        points.extend(drawn_copper(f));
        let outline = hull(points);
        (outline.len() > 2).then(|| Placed {
            id: FootprintId::from_index(i),
            footprint: f,
            outline,
            nets: own().filter_map(|p| p.net_name.as_deref()).collect(),
        })
    }

    /// Whether its copper spans a body: one plain pad is where a wire is soldered
    fn has_body(&self, layout: &Layout) -> bool {
        self.footprint.pads.len() > 1
            || !drawn_copper(self.footprint).is_empty()
            || self
                .footprint
                .pads
                .iter()
                .any(|id| layout.pad(*id).shape == "custom")
    }
}

/// `a on F.Cu and B.Cu`: what is there, by name, with its layers
type OnLayers = BTreeMap<String, Vec<String>>;

fn named(found: &OnLayers) -> String {
    let items: Vec<String> = found
        .iter()
        .map(|(what, layers)| format!("{what} on {}", and_list(layers)))
        .collect();
    first_of(&items, NAMED_MAX)
}

/// The signals that run under or beside a crystal, layer by layer from its own side down to the first ground pour
fn beside_crystal<'l>(
    cx: &Ctx,
    layout: &'l Layout,
    pours: &[Pour<'l>],
    crystal: &Placed,
    within: f64,
) -> (OnLayers, BTreeSet<&'l str>) {
    let b = cx.board();
    let ground = |net: Option<&str>| {
        net.and_then(|n| b.net_by_name(n))
            .is_some_and(|n| cx.power().is_ground(n))
    };
    let mut layers = layout.copper();
    if crystal.footprint.side == Side::Back {
        layers.reverse();
    }
    let middle = [centre(&crystal.outline)];
    let mut found = OnLayers::new();
    let mut nets = BTreeSet::new();
    for layer in layers {
        let here: BTreeSet<&'l str> = tracks(layout, layer.role, &crystal.outline, within)
            .filter_map(|t| t.net_name.as_deref())
            .filter(|net| !crystal.nets.contains(*net) && !ground(Some(*net)))
            .collect();
        for net in &here {
            found
                .entry((*net).to_owned())
                .or_default()
                .push(layer.name.to_string());
        }
        nets.extend(here);
        let through: BTreeSet<&'l str> = vias(layout, &crystal.outline, within)
            .filter(|v| v.on(layer.role))
            .filter_map(|v| v.net_name.as_deref())
            .filter(|net| !crystal.nets.contains(*net) && !ground(Some(*net)))
            .collect();
        for net in through {
            // A net whose track is said already needs no second word
            if !found.contains_key(net) {
                let on = found.entry(format!("a via of {net}")).or_default();
                on.push(layer.name.to_string());
            }
            nets.insert(net);
        }
        let pour = poured(layout, pours, layer.role, &middle, TOUCHING_NM)
            .into_iter()
            .map(|p| p.zone)
            .max_by_key(|z| z.priority);
        if pour.is_some_and(|z| ground(z.net_name.as_deref())) {
            break;
        }
    }
    (found, nets)
}

/// The copper under an antenna that is not its own: pours over its middle, tracks and pads anywhere under it
fn under_antenna<'l>(
    layout: &'l Layout,
    pours: &[Pour<'l>],
    antenna: &Placed,
) -> (OnLayers, BTreeSet<&'l str>, BTreeSet<PartId>) {
    let middle = [centre(&antenna.outline)];
    let foreign = |net: Option<&str>| net.is_none_or(|n| !antenna.nets.contains(n));
    let mut found = OnLayers::new();
    let mut nets = BTreeSet::new();
    let mut parts = BTreeSet::new();
    for layer in layout.copper() {
        let mut here: BTreeSet<String> = BTreeSet::new();
        for pour in poured(layout, pours, layer.role, &middle, TOUCHING_NM) {
            if let Some(net) = pour.zone.net_name.as_deref() {
                here.insert(format!("the zone of {net}"));
                nets.insert(net);
            }
        }
        for t in tracks(layout, layer.role, &antenna.outline, TOUCHING_NM) {
            let net = t.net_name.as_deref();
            if let Some(net) = net.filter(|_| foreign(net)) {
                here.insert(format!("a track of {net}"));
                nets.insert(net);
            }
        }
        for p in pads(
            layout,
            antenna.id,
            layer.role,
            &antenna.outline,
            TOUCHING_NM,
        ) {
            let owner = layout.footprint(p.footprint);
            if foreign(p.net_name.as_deref()) {
                here.insert(format!("a pad of {}", owner.reference));
                parts.extend(owner.part);
            }
        }
        for what in here {
            found.entry(what).or_default().push(layer.name.to_string());
        }
    }
    (found, nets, parts)
}

fn ids(cx: &Ctx, nets: &BTreeSet<&str>) -> Vec<NetId> {
    nets.iter()
        .filter_map(|n| cx.board().net_by_name(n))
        .collect()
}

/// The load capacitors of a crystal: the fitted capacitors with one pin on a net of the crystal and the other on
/// ground
fn load_capacitors(cx: &Ctx, crystal: PartId) -> Vec<PartId> {
    let b = cx.board();
    let nets = |part: PartId| -> Vec<NetId> {
        let pins = b.part(part).pins.iter();
        pins.filter_map(|p| b.pin(*p).net).collect()
    };
    let is_ground = |n: &NetId| cx.power().is_ground(*n);
    let own: Vec<NetId> = nets(crystal)
        .into_iter()
        .filter(|n| !is_ground(n))
        .collect();
    cx.components()
        .filter(|p| cx.fitted(*p) && cx.classes().get(*p).is_capacitor())
        .filter(|p| {
            let ends = nets(*p);
            ends.len() == 2 && ends.iter().any(|n| own.contains(n)) && ends.iter().any(is_ground)
        })
        .collect()
}

/// A line between a crystal and the chip with its oscillator
struct Line {
    net: NetId,
    chip: PinId,
    /// From the crystal to the pin, pad edge to pad edge in a straight line, nm
    gap: f64,
    /// The vias on the way, over a series resistor too; `None` where no copper joins the two
    vias: Option<usize>,
}

/// The pads of a pin on the board
fn pads_of(cx: &Ctx, layout: &Layout, pin: PinId) -> Vec<PadId> {
    let p = cx.board().pin(pin);
    let placed = layout.footprints.iter().find(|f| f.part == Some(p.part));
    let pads = placed.map_or(&[][..], |f| &f.pads[..]);
    let is_own = |id: &PadId| layout.pad(*id).number == p.number;
    pads.iter().copied().filter(is_own).collect()
}

/// The vias on the shortest way in copper between two pins of a net
fn vias_between(cx: &Ctx, from: PinId, to: PinId) -> Option<usize> {
    let path = way(cx, cx.copper()?, from, to)?;
    let is_via = |leg: &&Leg| {
        matches!(
            leg,
            Leg::Through {
                hole: Hole::Via(_),
                ..
            }
        )
    };
    Some(path.holes().filter(is_via).count())
}

/// The resistors on a net of a crystal, each with the net behind it; none to a supply or ground
fn series(cx: &Ctx, net: NetId) -> Vec<(Edge, NetId)> {
    if cx.power().is_power_net(net) {
        return Vec::new();
    }
    let edges = cx.conduction().edges_at(net);
    let resistors = edges.filter(|e| matches!(e.element, Element::Resistor(_)));
    resistors
        .map(|e| (*e, e.far(net)))
        .filter(|(_, far)| !cx.power().is_power_net(*far))
        .collect()
}

/// The lines of a crystal to the nearest chip on each of its nets, straight or over one series resistor
fn lines(cx: &Ctx, layout: &Layout, crystal: PartId) -> Vec<Line> {
    let b = cx.board();
    let is_chip = |pin: &PinId| {
        let part = b.pin(*pin).part;
        cx.fitted(part) && cx.classes().get(part).is_ic()
    };
    let mut out: Vec<Line> = Vec::new();
    for pin in &b.part(crystal).pins {
        let Some(net) = b.pin(*pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
            continue;
        };
        if out.iter().any(|line| line.net == net) {
            continue;
        }
        let gap = |chip: PinId| {
            let ends = pads_of(cx, layout, chip);
            let own = pads_of(cx, layout, *pin);
            let gaps = own.iter().flat_map(|a| {
                let gap = move |b: &PadId| pads_gap(layout.pad(*a), layout.pad(*b));
                ends.iter().map(gap)
            });
            gaps.min_by(f64::total_cmp)
        };
        let straight = net_pins(b, net).filter(is_chip).filter_map(|chip| {
            Some(Line {
                net,
                chip,
                gap: gap(chip)?,
                vias: vias_between(cx, *pin, chip),
            })
        });
        let resistors = series(cx, net).into_iter().filter(|(_, far)| {
            // The feedback resistor goes to the other net of the crystal
            let is_across = b
                .part(crystal)
                .pins
                .iter()
                .any(|p| b.pin(*p).net == Some(*far));
            !is_across
        });
        let over = resistors.flat_map(|(edge, far)| {
            net_pins(b, far).filter(is_chip).filter_map(move |chip| {
                let first = vias_between(cx, *pin, edge.pin_at(net));
                let second = vias_between(cx, edge.pin_at(far), chip);
                Some(Line {
                    net,
                    chip,
                    gap: gap(chip)?,
                    vias: first.zip(second).map(|(a, b)| a + b),
                })
            })
        });
        out.extend(straight.chain(over).min_by(|a, b| a.gap.total_cmp(&b.gap)));
    }
    out
}

/// What is wrong with the way from a crystal to its chip
#[derive(Default)]
struct Way {
    said: Vec<String>,
    fixes: Vec<&'static str>,
    chips: Vec<PinId>,
    nets: Vec<NetId>,
    /// The farthest pin, nm
    far: Option<f64>,
}

/// The pins of the oscillator farther than `pin_distance` from a crystal, and its lines that go through vias
fn way_to_chip(cx: &Ctx, layout: &Layout, part: PartId) -> Way {
    let b = cx.board();
    let name = &b.part(part).designator;
    let max = cx.param(&META, "pin_distance") * NM_PER_MM;
    let lines = lines(cx, layout, part);
    let mut out = Way::default();
    let far: Vec<&Line> = lines.iter().filter(|l| l.gap > max).collect();
    if !far.is_empty() {
        let pins: Vec<String> = far
            .iter()
            .map(|l| format!("{} from {}", shown(cx, l.gap), b.pin_name(l.chip)))
            .collect();
        out.said
            .push(format!("the crystal {name} is {}", and_list(&pins)));
        out.fixes
            .push("move the crystal beside the pins of its oscillator");
        out.far = far.iter().map(|l| l.gap).max_by(f64::total_cmp);
    }
    let changing: Vec<&Line> = lines
        .iter()
        .filter(|l| l.vias.is_some_and(|n| n > 0))
        .collect();
    if !changing.is_empty() {
        let nets: Vec<&str> = changing
            .iter()
            .map(|l| b.net(l.net).name.as_str())
            .collect();
        out.said.push(format!(
            "the lines between the crystal {name} and its chip go through vias: {}",
            and_list(&nets)
        ));
        out.fixes
            .push("keep the crystal, its lines and the chip on one side of the board, with no via between them");
    }
    for line in far.into_iter().chain(changing) {
        if !out.chips.contains(&line.chip) {
            out.chips.push(line.chip);
            out.nets.push(line.net);
        }
    }
    out
}

fn crystal(cx: &Ctx, layout: &Layout, pours: &[Pour], part: PartId) -> Option<Finding> {
    let mut place = Placed::of(layout, part)?;
    // Behind a resistor at the crystal the line is still that of its oscillator
    let b = cx.board();
    for net in b.part(part).pins.iter().filter_map(|pin| b.pin(*pin).net) {
        for (_, far) in series(cx, net) {
            place.nets.insert(b.net(far).name.as_str());
        }
    }
    let clearance = cx.param(&META, "crystal_clearance");
    let (found, mut nets) = beside_crystal(cx, layout, pours, &place, clearance * NM_PER_MM);
    let mut said = Vec::new();
    if !found.is_empty() {
        said.push(format!(
            "signals run under or beside the crystal {} with no ground between: {}",
            cx.board().part(part).designator,
            named(&found)
        ));
    }
    let mut loads = Vec::new();
    for load in load_capacitors(cx, part) {
        let Some(mut under) = Placed::of(layout, load) else {
            continue;
        };
        under.nets.extend(place.nets.iter().copied());
        let (found, here) = beside_crystal(cx, layout, pours, &under, TOUCHING_NM);
        if found.is_empty() {
            continue;
        }
        said.push(format!(
            "signals run under {}, a load capacitor of the crystal {}, with no ground between: {}",
            cx.board().part(load).designator,
            cx.board().part(part).designator,
            named(&found)
        ));
        nets.extend(here);
        loads.push(load);
    }
    let mut fixes = Vec::new();
    if !said.is_empty() {
        fixes.push(
            "route the signals around the crystal and its load capacitors, with a ground pour under them on the \
             next layer",
        );
    }
    let way = way_to_chip(cx, layout, part);
    said.extend(way.said);
    fixes.extend(way.fixes);
    if said.is_empty() {
        return None;
    }
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_nets(ids(cx, &nets).into_iter().chain(way.nets))
        .related_parts(loads)
        .related_pins(way.chips)
        .message(said.join("; "));
    if !nets.is_empty() {
        f = f.fact("signals", nets.len(), source.clone()).fact(
            "crystal_clearance",
            cx.units().len((clearance * NM_PER_MM).round() as i64),
            cx.param_source(&META, "crystal_clearance"),
        );
    }
    if let Some(far) = way.far {
        f = f.fact("distance", shown(cx, far), source).fact(
            "pin_distance",
            shown(cx, cx.param(&META, "pin_distance") * NM_PER_MM),
            cx.param_source(&META, "pin_distance"),
        );
    }
    Some(f.fix(fixes.join("; ")).build())
}

fn antenna(cx: &Ctx, layout: &Layout, pours: &[Pour], part: PartId) -> Option<Finding> {
    let place = Placed::of(layout, part).filter(|p| p.has_body(layout))?;
    let (found, nets, parts) = under_antenna(layout, pours, &place);
    if found.is_empty() {
        return None;
    }
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    Some(
        cx.finding(&META)
            .part(part)
            .related_nets(ids(cx, &nets))
            .related_parts(parts)
            .message(format!(
                "copper under the antenna {}: {}",
                cx.board().part(part).designator,
                named(&found)
            ))
            .fact("copper", named(&found), source)
            .fix(
                "a rule area under the antenna, on every copper layer, that keeps out pours, tracks and pads, as large \
                 as the antenna's datasheet asks for",
            )
            .build(),
    )
}

/// Whether an antenna needs a ground plane under it: a patch, by its footprint, symbol or description
fn wants_ground(cx: &Ctx, layout: &Layout, part: PartId) -> bool {
    let p = cx.board().part(part);
    let placed = layout.footprints.iter().find(|f| f.part == Some(part));
    [
        p.lib_id.as_str(),
        p.field("Description").unwrap_or(""),
        placed.map_or("", |f| f.lib_id.as_str()),
        placed.map_or("", |f| f.value.as_str()),
    ]
    .iter()
    .any(|t| t.to_lowercase().contains("patch"))
}

impl Check for Lay18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted crystal with a track or a via of another signal under it or within `crystal_clearance`, or under one
    /// of its load capacitors, with no ground pour on a layer between, one farther than `pin_distance` from its chip or
    /// joined to it over vias, and each antenna with a pour, a track or a pad of
    /// another part under it. Patch antennas, which need a ground plane, and antennas soldered to one pad are left
    /// out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let pours = cx.pours();
        let mut out = Vec::new();
        for part in cx.components() {
            if cx.fitted(part) && cx.classes().get(part) == PartClass::Crystal {
                out.extend(crystal(cx, layout, pours, part));
            } else if is_antenna(cx, part) && !wants_ground(cx, layout, part) {
                out.extend(antenna(cx, layout, pours, part));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay18));

#[cfg(test)]
mod tests {
    use super::hull;
    use erc_model::pt_mm;

    // Y1: /SIG between its pads on its own side. Y2: /SIG under it on the bottom, and no ground between. Y3: the
    // same with a ground pour on an inner layer between (right). Y4: /SIG 1 mm beside it (right). AE1: the ground
    // pour of the bottom under it. AE2: the same with a rule area that keeps it out (right).
    #[test]
    fn crystals_and_antennas() {
        let found = crate::testing::fingerprints(&super::Lay18, "lay-18_keepouts");
        assert_eq!(
            found,
            ["LAY-18:part AE1", "LAY-18:part Y1", "LAY-18:part Y2"],
            "{found:?}"
        );
    }

    // C1 of Y1: /SIG between its pads. Y2: /SIG 1 mm beside C3, and under C4 on the bottom with a ground pour between
    // (right).
    #[test]
    fn tracks_under_load_capacitors() {
        let found = crate::testing::fingerprints(&super::Lay18, "lay-18_load_capacitors");
        assert_eq!(found, ["LAY-18:part Y1"], "{found:?}");
    }

    // Y1: 20 mm from U1. Y2: both lines over vias to the other side and back. Y3: a via of /SIG at its edge. Right:
    // Y4, close to U4 with nothing near, and Y5, whose own line passes its edge behind the resistor R1.
    #[test]
    fn the_way_to_the_chip() {
        let found = crate::testing::fingerprints(&super::Lay18, "lay-18_way_to_chip");
        assert_eq!(
            found,
            ["LAY-18:part Y1", "LAY-18:part Y2", "LAY-18:part Y3"],
            "{found:?}"
        );
    }

    #[test]
    fn convex_outlines() {
        let points = [
            (0.0, 0.0),
            (2.0, 0.0),
            (1.0, 1.0),
            (2.0, 2.0),
            (0.0, 2.0),
            (1.0, 0.0),
        ];
        let outline = hull(points.map(|(x, y)| pt_mm(x, y)).to_vec());
        assert_eq!(outline.len(), 4, "{outline:?}");
        assert!(!outline.contains(&pt_mm(1.0, 1.0)));
    }
}
