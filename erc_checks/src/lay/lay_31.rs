//! `LAY-31` Hot loop of a converter too large

use super::side_name;
use crate::meta::*;
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::copper::{bbox, pad_copper, pads_gap};
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::layout::{BoardData, Footprint, LayerKind, Layout, PadId, Side};
use erc_model::passive::Technology;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Lay31;

static META: CheckMeta = CheckMeta {
    id: "LAY-31",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::Layout,
        Need::Board(BoardData::Pads),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "distance",
            default: 6.0,
            unit: "mm",
            doc: "how far the capacitor of the loop may be from a pin of the switch, along the copper, before it is listed",
            choices: &[],
        },
        Param {
            name: "far",
            default: 20.0,
            unit: "mm",
            doc: "how far from the switch a capacitor no longer closes the loop, from pad edge to pad edge",
            choices: &[],
        },
        Param {
            name: "node_area",
            default: 100.0,
            unit: "mm²",
            doc: "how much copper a switch node may have on all layers before it is listed",
            choices: &[],
        },
    ],
};

/// The smallest capacitor that carries the pulses of the loop, F (SNVA054C, section 4: 0.1 to 0.47 µF)
const CAP_MIN_F: f64 = 0.1e-6;

/// Below this a value is rounding, as a share
const VALUE_SLACK: f64 = 0.99;

/// A switch node has copper to spare when it has this many times the box around its pads
const NODE_BOXES: f64 = 2.0;

/// The capacitor is on the side that AN-1229 and the ROHM guide ask for
const SAME_SIDE_DOC: &str =
    "TI SNVA054C (AN-1229), section 5; ROHM 60AN066E Rev.004, input capacitor placement";

pub(super) fn placed(layout: &Layout, part: PartId) -> Option<&Footprint> {
    layout.footprints.iter().find(|f| f.part == Some(part))
}

/// The pads of the pins on the board, by their number
pub(super) fn pads_of(cx: &Ctx, layout: &Layout, pins: &[PinId]) -> Vec<PadId> {
    let b = cx.board();
    let mut out = Vec::new();
    for pin in pins.iter().map(|p| b.pin(*p)) {
        let Some(f) = placed(layout, pin.part) else {
            continue;
        };
        let ids = f.pads.iter().copied();
        out.extend(ids.filter(|id| layout.pad(*id).number == pin.number));
    }
    out
}

/// The other parts that switch the current at a converter's switch node: its external transistors and its rectifier
pub(super) fn switches(cx: &Ctx, c: &Converter, node: NetId) -> Vec<Edge> {
    let edges = cx.conduction().edges_at(node).filter(|e| {
        let is_switch = matches!(e.element, Element::Diode | Element::Transistor { .. });
        is_switch && e.part != c.part && cx.fitted(e.part)
    });
    edges.copied().collect()
}

/// The pulsed loop of a converter: from a net to ground through its switch and its rectifier
struct HotLoop {
    /// The net of the capacitor that closes it
    net: NetId,
    /// Which capacitor that is
    role: &'static str,
    high: Vec<PinId>,
    low: Vec<PinId>,
}

/// Names of the supply pins that carry the pulsed current, the surest first: beside `PVIN` a `VIN` only feeds the
/// control circuit, as `AVIN` does beside `VIN`
const POWER_SUPPLIES: &[&[&str]] = &[&["PVIN", "PVDD", "PVCC", "VINP"], &["VIN", "IN", "VI"]];

/// The same for the ground pins, beside an `AGND`
const POWER_GROUNDS: &[&[&str]] = &[&["PGND", "GNDP", "PVSS", "PWRGND"]];

/// Whether a word of a pin name, without the number after it, is one of these
fn is_named(name: &str, names: &[&str]) -> bool {
    let name = name.to_uppercase();
    let mut words = name.split(|c: char| !c.is_ascii_alphanumeric());
    words.any(|w| names.contains(&w.trim_end_matches(|c: char| c.is_ascii_digit())))
}

/// A converter's own pins on a net with one of these uses. Where some are named as those of the power stage, the
/// others are left out, but for an exposed pad.
fn own_pins(
    cx: &Ctx,
    c: &Converter,
    is_on: &dyn Fn(NetId) -> bool,
    uses: &[PinUse],
    power: &[&[&str]],
) -> Vec<PinId> {
    let b = cx.board();
    let pins = b.part(c.part).pins.iter().copied();
    let all: Vec<PinId> = pins
        .filter(|p| {
            b.pin(*p).net.is_some_and(is_on)
                && cx.pins().what(*p).is_some_and(|u| uses.contains(&u))
        })
        .collect();
    let named = |p: PinId, names: &[&str]| is_named(b.pin(p).function_text(), names);
    let Some(names) = power
        .iter()
        .copied()
        .find(|n| all.iter().any(|p| named(*p, n)))
    else {
        return all;
    };
    let is_pad = |p: PinId| cx.pins().what(p) == Some(PinUse::ExposedPad);
    all.into_iter()
        .filter(|p| named(*p, names) || is_pad(*p))
        .collect()
}

/// The loops of a converter. None where the schematic does not show both switches: a current shunt under the low-side
/// transistor, a transformer, an inductor inside the part.
fn hot_loops(cx: &Ctx, c: &Converter) -> Vec<HotLoop> {
    let Some(node) = c.switch_node else {
        return Vec::new();
    };
    let mut at_node = cx.conduction().edges_at(node);
    if !at_node.any(|e| matches!(e.element, Element::Inductor)) {
        return Vec::new();
    }
    let input = c.power_input.map(|net| (net, "input"));
    let output = c.output.map(|net| (net, "output"));
    let nets = match c.kind {
        ConverterKind::Buck => vec![input],
        ConverterKind::Boost => vec![output],
        ConverterKind::BuckBoost => vec![input, output],
        _ => return Vec::new(),
    };
    let outside = switches(cx, c, node);
    // A converter with two switch nodes and switches of its own outside: which belong together is not known
    if c.kind == ConverterKind::BuckBoost && !outside.is_empty() {
        return Vec::new();
    }
    let ground = |net: NetId| cx.power().is_ground(net);
    let mut out = Vec::new();
    for (net, role) in nets.into_iter().flatten() {
        if outside
            .iter()
            .any(|e| e.far(node) != net && !ground(e.far(node)))
        {
            continue;
        }
        let pins_to = |to: &dyn Fn(NetId) -> bool| -> Vec<PinId> {
            let edges = outside.iter().filter(|e| to(e.far(node)));
            edges.map(|e| e.pin_at(e.far(node))).collect()
        };
        let mut high = pins_to(&|n| n == net);
        if high.is_empty() {
            let uses = [PinUse::Supply, PinUse::PowerOutput];
            high = own_pins(cx, c, &|n| n == net, &uses, POWER_SUPPLIES);
        }
        let mut low = pins_to(&ground);
        if low.is_empty() {
            let uses = [PinUse::Ground, PinUse::ExposedPad];
            low = own_pins(cx, c, &ground, &uses, POWER_GROUNDS);
        }
        if !high.is_empty() && !low.is_empty() {
            out.push(HotLoop {
                net,
                role,
                high,
                low,
            });
        }
    }
    out
}

/// A capacitor of the loop, as it is placed
#[derive(Clone)]
struct Placed {
    part: PartId,
    value: Option<f64>,
    /// From the switch to the capacitor and back, along the copper, nm
    legs: (f64, f64),
    /// The same from pad to pad, straight, nm
    gaps: (f64, f64),
    /// The pads of the loop: the capacitor's, the switch's, and back
    pads: [PadId; 4],
    same_side: bool,
}

impl Placed {
    fn leg(&self) -> f64 {
        self.legs.0.max(self.legs.1)
    }

    fn gap(&self) -> f64 {
        self.gaps.0.max(self.gaps.1)
    }
}

/// Whether a capacitor can carry the pulses: ceramic or film as far as known, and large enough where its value reads
fn carries(cx: &Ctx, part: PartId, farads: Option<f64>) -> bool {
    let polarized = matches!(
        cx.classes().get(part),
        PartClass::Capacitor { polarized: true }
    );
    let technology = cx.passive_tech().get(part).and_then(|p| p.technology());
    cx.fitted(part)
        && !polarized
        && !technology.is_some_and(Technology::is_polarized)
        && farads.is_none_or(|f| f >= CAP_MIN_F * VALUE_SLACK)
}

/// The two pads closest to each other, along the copper, with that length and the straight gap. A file that states no
/// tracks or no fills cannot tell the way: straight then, and so for pads farther apart than `far`. No way is shorter
/// than the gap, so the search ends at the first gap that is no better than the best way.
fn closest(
    copper: &BoardCopper,
    from: &[PadId],
    to: &[PadId],
    far: f64,
) -> Option<(PadId, PadId, f64, f64)> {
    let layout = copper.layout();
    let states = [BoardData::Copper, BoardData::Fills];
    let routed = states.iter().all(|d| layout.states.has(*d));
    let pairs = from.iter().flat_map(|a| to.iter().map(move |b| (*a, *b)));
    let mut pairs: Vec<(PadId, PadId, f64)> = pairs
        .map(|(a, b)| (a, b, pads_gap(layout.pad(a), layout.pad(b)).max(0.0)))
        .collect();
    pairs.sort_by(|x, y| x.2.total_cmp(&y.2));
    let mut best: Option<(PadId, PadId, f64, f64)> = None;
    for (a, b, gap) in pairs {
        if best.is_some_and(|found| gap >= found.2 || gap > far) {
            break;
        }
        let way = if routed && gap <= far {
            copper.reach(a, b)
        } else {
            gap
        };
        if best.is_none_or(|found| way < found.2) {
            best = Some((a, b, way, gap));
        }
    }
    best
}

/// The pin that a pad belongs to, among these; the first one where none does
fn pin_of(cx: &Ctx, layout: &Layout, pins: &[PinId], pad: PadId) -> PinId {
    let mut all = pins.iter().copied();
    all.find(|p| pads_of(cx, layout, &[*p]).contains(&pad))
        .unwrap_or(pins[0])
}

/// The capacitors that can close the loop, each with its way to the switch: along the copper up to `far`, nm
fn capacitors(cx: &Ctx, copper: &BoardCopper, of: &HotLoop, far: f64) -> Vec<Placed> {
    let layout = copper.layout();
    let (high, low) = (pads_of(cx, layout, &of.high), pads_of(cx, layout, &of.low));
    let sides = |pads: &[PadId], side: Side| {
        pads.iter()
            .any(|id| layout.pad(*id).on_side(LayerKind::Copper, side))
    };
    let mut out = Vec::new();
    for edge in cx.conduction().edges_at(of.net) {
        let Element::Capacitor(value) = edge.element else {
            continue;
        };
        let ground = edge.far(of.net);
        if !cx.power().is_ground(ground) || !carries(cx, edge.part, value) {
            continue;
        }
        let hot = pads_of(cx, layout, &[edge.pin_at(of.net)]);
        let cold = pads_of(cx, layout, &[edge.pin_at(ground)]);
        let (Some(there), Some(back)) = (
            closest(copper, &hot, &high, far),
            closest(copper, &cold, &low, far),
        ) else {
            continue;
        };
        out.push(Placed {
            part: edge.part,
            value,
            legs: (there.2, back.2),
            gaps: (there.3, back.3),
            pads: [there.0, there.1, back.1, back.0],
            same_side: Side::BOTH
                .into_iter()
                .any(|s| sides(&hot, s) && sides(&high, s)),
        });
    }
    out
}

/// What is wrong with the best capacitor of a loop
enum Fault {
    /// On the other side of the board only
    Side(Side),
    /// None near enough to matter
    Far,
    /// Farther than asked for
    Long,
}

/// The capacitor that closes a loop best, and what is wrong with it; `None` where no capacitor can close it
fn weigh(cx: &Ctx, copper: &BoardCopper, of: &HotLoop) -> Option<(Placed, Option<Fault>)> {
    let nm = |name| cx.param(&META, name) * NM_PER_MM;
    let (distance, far) = (nm("distance"), nm("far"));
    let caps = capacitors(cx, copper, of, far);
    let best = |same_side: bool| {
        caps.iter()
            .filter(|p| p.same_side == same_side && p.gap() <= far)
            .min_by(|a, b| a.leg().total_cmp(&b.leg()))
    };
    let (cap, fault) = match (best(true), best(false)) {
        (Some(cap), _) if cap.leg() <= distance => (cap, None),
        (Some(cap), _) => (cap, Some(Fault::Long)),
        (None, Some(cap)) => {
            let side = placed(copper.layout(), cap.part)?.side;
            (cap, Some(Fault::Side(side)))
        }
        (None, None) => {
            let cap = caps.iter().min_by(|a, b| a.gap().total_cmp(&b.gap()))?;
            (cap, Some(Fault::Far))
        }
    };
    Some((cap.clone(), fault))
}

/// The finding on the loop of a converter, with the capacitor that closes it best
fn judge(cx: &Ctx, copper: &BoardCopper, c: &Converter, of: &HotLoop) -> Option<Finding> {
    let (cap, fault) = weigh(cx, copper, of)?;
    Some(report(cx, copper, c, of, &cap, &fault?))
}

/// The supply pins of a part whose capacitor this check judges: all of a loop it finds fault with, and of a right one
/// the pin it measured to. Not that pin where the file has tracks and no fills: this check takes the straight line
/// then, which says nothing of the track. Empty where the check does not run.
pub(super) fn judged_pins(cx: &Ctx, part: PartId) -> BTreeSet<PinId> {
    let mut out = BTreeSet::new();
    let Some(copper) = cx.copper().filter(|_| cx.runs(META.id)) else {
        return out;
    };
    let states = &copper.layout().states;
    let by_track = states.has(BoardData::Fills) || !states.has(BoardData::Copper);
    let converters = cx.power_tree().converters.iter();
    for c in converters.filter(|c| c.part == part && cx.fitted(c.part)) {
        for of in hot_loops(cx, c) {
            match weigh(cx, copper, &of) {
                Some((_, Some(_))) => out.extend(of.high),
                Some((cap, None)) if by_track => {
                    out.insert(pin_of(cx, copper.layout(), &of.high, cap.pads[1]));
                }
                _ => {}
            }
        }
    }
    out
}

fn report(
    cx: &Ctx,
    copper: &BoardCopper,
    c: &Converter,
    of: &HotLoop,
    cap: &Placed,
    fault: &Fault,
) -> Finding {
    let b = cx.board();
    let who = &b.part(c.part).designator;
    let name = &b.part(cap.part).designator;
    let net = &b.net(of.net).name;
    let role = of.role;
    let len = |nm: f64| cx.units().len(nm.round() as i64);
    // The pins that the lengths are measured to
    let layout = copper.layout();
    let [_, at_high, at_low, _] = cap.pads;
    let high = pin_of(cx, layout, &of.high, at_high);
    let low = pin_of(cx, layout, &of.low, at_low);
    let ends = format!("{} and {}", b.pin_name(high), b.pin_name(low));
    let board = || Provenance::Board {
        file: copper.layout().file.clone(),
    };
    let guide = || Provenance::Derived {
        rule: SAME_SIDE_DOC.to_owned(),
    };
    let mut f = cx
        .finding(&META)
        .part(c.part)
        .net(of.net)
        .related_parts([cap.part])
        .related_pins([high, low]);
    f = match fault {
        Fault::Side(side) => f
            .message(format!(
                "the {role} capacitor of {who} on {net}, {name}, is on the {} of the board, and {ends} are on the other side: the pulsed current goes through vias",
                side_name(*side)
            ))
            .fact("capacitor", "on the side of the switch, without vias on the way", guide()),
        Fault::Far => f
            .message(format!(
                "no {role} capacitor of {who} on {net} is near {ends}: {name} is the nearest, {} away",
                len(cap.gap())
            ))
            .fact(
                "far",
                format!("at most {}", len(cx.param(&META, "far") * NM_PER_MM)),
                cx.param_source(&META, "far"),
            ),
        Fault::Long => f
            .message(format!(
                "the {role} capacitor of {who} on {net}, {name}, is {} from {} and {} from {} along the copper",
                len(cap.legs.0),
                b.pin_name(high),
                len(cap.legs.1),
                b.pin_name(low)
            ))
            .fact(
                "distance",
                format!("at most {}", len(cx.param(&META, "distance") * NM_PER_MM)),
                cx.param_source(&META, "distance"),
            )
            .candidate(),
    };
    f = f.fact(
        format!("{name} to {who}"),
        format!("{} and {} straight", len(cap.gaps.0), len(cap.gaps.1)),
        board(),
    );
    if cap.value.is_none() {
        f = f.fact(format!("{name} value"), "does not read", board());
    }
    if let Some(around) = copper.loop_through(&cap.pads).filter(|l| !l.by_outline) {
        let text = format!("{:.0} mm², {} round", around.mm2, len(around.length));
        f = f.fact("loop", text, board());
    }
    f.fix(format!(
        "put a ceramic capacitor of 0.1 µF or more across {ends}, on the same side of the board, with a ground plane on the next layer"
    ))
    .build()
}

/// The finding on a switch node with much more copper than its pads need
fn wide_node(cx: &Ctx, copper: &BoardCopper, c: &Converter, node: NetId) -> Option<Finding> {
    let layout = copper.layout();
    if !layout.states.has(BoardData::Copper) {
        return None;
    }
    let pads = copper.pads_of(node);
    let pieces: Vec<_> = pads
        .iter()
        .flat_map(|id| pad_copper(layout.pad(*id)))
        .collect();
    let around: Rect = bbox(&pieces)?;
    let needed = around.width() as f64 * around.height() as f64 / NM_PER_MM.powi(2);
    let most = cx.param(&META, "node_area");
    let area = copper.net_mm2(node)?;
    if area <= most.max(needed * NODE_BOXES) {
        return None;
    }
    let b = cx.board();
    let board = || Provenance::Board {
        file: layout.file.clone(),
    };
    let (who, net) = (&b.part(c.part).designator, &b.net(node).name);
    Some(
        cx.finding(&META)
            .part(c.part)
            .net(node)
            .message(format!(
                "the switch node of {who}, {net}, has {area:.0} mm² of copper on all layers; the box around its pads is {needed:.0} mm²"
            ))
            .fact(
                "node_area",
                format!("at most {most} mm²"),
                cx.param_source(&META, "node_area"),
            )
            .fact(format!("{net} copper"), format!("{area:.0} mm²"), board())
            .fix(
                "keep the node to the copper that its current and the heat need, on the side of the converter only",
            )
            .candidate()
            .build(),
    )
}

impl Check for Lay31 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each buck, boost and buck-boost converter with a switch node and an inductor outside, the capacitor that
    /// closes the loop through the switches best, and the copper of the switch node
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(copper) = cx.copper() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for c in &cx.power_tree().converters {
            if !cx.fitted(c.part) {
                continue;
            }
            let loops = hot_loops(cx, c);
            out.extend(loops.iter().filter_map(|l| judge(cx, copper, c, l)));
            if let Some(node) = c.switch_node.filter(|_| !loops.is_empty()) {
                out.extend(wide_node(cx, copper, c, node));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay31));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, report_with, with_project};

    const SCHEMATIC: &str = "lay-31_hot_loops";

    // U3 has its capacitor on the bottom only, U4's is 24 mm away. Listed: U2 and U8 with a ceramic capacitor 10 mm
    // away (an electrolytic one beside U8 does not close the loop), U5, a boost converter, with its output capacitor
    // 15 mm away, U7 with a switch node on two layers, and U9, whose near capacitor is at AVIN and AGND. Right: U1, and U6 with its output capacitor at the diode.
    #[test]
    fn loops_and_switch_nodes() {
        let report = report_with(&super::Lay31, SCHEMATIC, &with_project(SCHEMATIC));
        let names = |of: &[crate::Finding]| -> Vec<String> {
            let mut names: Vec<String> = of
                .iter()
                .map(|f| f.fingerprint_names().to_owned())
                .collect();
            names.sort();
            names
        };
        let warned = ["LAY-31:net /+12V_3|part U3", "LAY-31:net /+12V_4|part U4"];
        assert_eq!(names(&report.findings), warned);
        let listed = [
            "LAY-31:net /+12V_2|part U2",
            "LAY-31:net /+12V_5|part U5",
            "LAY-31:net /+12V_8|part U8",
            "LAY-31:net /+12V_9|part U9",
            "LAY-31:net /SW7|part U7",
        ];
        assert_eq!(names(&report.candidates), listed);
        // The pins of the power stage that the lengths are measured to: the nearer one of the two named PGND
        let of_u9 = (report.candidates.iter())
            .find(|f| f.fingerprint_names().ends_with("part U9"))
            .map_or("", |f| f.message.as_str());
        assert!(of_u9.contains("U9.5") && of_u9.contains("U9.7"), "{of_u9}");
    }

    #[test]
    fn names_of_the_power_stage() {
        let supply = |name: &str| {
            let tiers = super::POWER_SUPPLIES.iter();
            tiers
                .copied()
                .position(|names| super::is_named(name, names))
        };
        assert_eq!(supply("PVIN1"), Some(0));
        assert_eq!(supply("VIN"), Some(1));
        assert_eq!(supply("AVIN"), None);
        let is_ground = |name: &str| super::is_named(name, super::POWER_GROUNDS[0]);
        assert!(is_ground("PGND2"));
        assert!(!is_ground("AGND") && !is_ground("GND"));
    }

    #[test]
    fn quiet_with_other_limits() {
        let mut opts = with_project(SCHEMATIC);
        for (key, value) in [("distance", 30.0), ("far", 40.0), ("node_area", 400.0)] {
            opts.config.set(&format!("LAY-31.{key}"), value).unwrap();
        }
        let found = fingerprints_with(&super::Lay31, SCHEMATIC, &opts);
        assert_eq!(found, ["LAY-31:net /+12V_3|part U3"]);
    }
}
