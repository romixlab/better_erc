//! `LAY-37` Board feature below the fab's limits

mod fabs;

use super::NM_PER_MM;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::board::copper::{Copper, bbox, measured_copper};
use erc_analysis::board::fab::{Drilled, holes, inner_corners, mask_webs, tight_gaps};
use erc_analysis::board::graph::BoardCopper;
use erc_model::layout::{BoardData, Layout, Pad, Pt};
use erc_model::{NetId, PartId, Provenance, Subject};
use fabs::{Fab, WORDS};
use std::collections::BTreeMap;

pub struct Lay37;

static META: CheckMeta = CheckMeta {
    id: "LAY-37",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Copper),
        Need::Project("LAY-37.fab"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "fab",
            default: 0.0,
            unit: "",
            doc: "the fab whose limits hold; own: only the limits set below",
            choices: WORDS,
        },
        Param {
            name: "track",
            default: 0.0,
            unit: "mm",
            doc: "narrowest track; 0 takes the fab's limit, as in each line below",
            choices: &[],
        },
        Param {
            name: "gap",
            default: 0.0,
            unit: "mm",
            doc: "narrowest gap between copper of two nets",
            choices: &[],
        },
        Param {
            name: "drill",
            default: 0.0,
            unit: "mm",
            doc: "smallest finished round hole",
            choices: &[],
        },
        Param {
            name: "ring",
            default: 0.0,
            unit: "mm",
            doc: "narrowest copper around a plated hole, by the drawn pad and its finished hole",
            choices: &[],
        },
        Param {
            name: "aspect",
            default: 0.0,
            unit: "",
            doc: "deepest plated through hole, as the thickness of the board over the finished width of the hole",
            choices: &[],
        },
        Param {
            name: "web",
            default: 0.0,
            unit: "mm",
            doc: "narrowest solder mask between two openings",
            choices: &[],
        },
        Param {
            name: "corner",
            default: 0.0,
            unit: "mm",
            doc: "smallest radius of an inner corner of the board's edge or of an opening in it",
            choices: &[],
        },
    ],
};

/// A shortfall the message would not show, nm: a width written as the limit is not below it
const ROUNDING_NM: f64 = 1_000.0;

/// How far KiCad's straight pieces for the curves of a fill may be off, nm: twice the 5 µm it draws them to
const FILL_ERROR_NM: f64 = 10_000.0;

/// How much deeper than the limit a hole must be to count, in widths of the hole: less than that the message, with one
/// decimal, would not show
const ASPECT_ROUNDING: f64 = 0.05;

/// How far outside the balls of a BGA its tracks still have the finer limit, nm
const BGA_AROUND_NM: i64 = 1_000_000;

/// What is compared with a limit of its own
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Track,
    Gap,
    Drill,
    Slot,
    Ring,
    Aspect,
    Web,
    Corner,
}

impl Kind {
    const ALL: [Kind; 8] = [
        Kind::Track,
        Kind::Gap,
        Kind::Drill,
        Kind::Slot,
        Kind::Ring,
        Kind::Aspect,
        Kind::Web,
        Kind::Corner,
    ];

    /// The key of its finding, one and several of them, and what is measured
    fn words(self) -> (&'static str, [&'static str; 2], &'static str) {
        match self {
            Kind::Track => ("track", ["track piece", "track pieces"], "width"),
            Kind::Gap => (
                "gap",
                ["gap between two nets", "gaps between two nets"],
                "width",
            ),
            Kind::Drill => ("drill", ["hole", "holes"], "diameter"),
            Kind::Slot => ("slot", ["slot", "slots"], "width"),
            Kind::Ring => ("ring", ["copper ring", "copper rings"], "width"),
            Kind::Aspect => ("aspect", ["hole", "holes"], "depth"),
            Kind::Web => (
                "web",
                ["web of solder mask", "webs of solder mask"],
                "width",
            ),
            Kind::Corner => (
                "corner",
                ["inner corner of the edge", "inner corners of the edge"],
                "radius",
            ),
        }
    }

    fn fix(self) -> &'static str {
        match self {
            Kind::Track => "widen the track, or take a fab or a service that makes it",
            Kind::Gap => "move the copper apart, or take a fab or a service that makes the gap",
            Kind::Drill => "a wider hole, with a pad that keeps its ring around it",
            Kind::Slot => "widen the slot, or ask the fab how it makes this one",
            Kind::Ring => "a larger pad or a smaller hole",
            Kind::Aspect => "a wider hole or a thinner board",
            Kind::Web => {
                "smaller openings in the mask or pads farther apart; where no web is wanted, one opening over both"
            }
            Kind::Corner => {
                "draw the radius of the tool into the corner, and see that what goes in there clears it; or widen \
                 the corner with a round relief"
            }
        }
    }
}

/// The place farthest below a limit
struct Worst<'l> {
    value: f64,
    limit: f64,
    /// Whether the limit is one of the project file
    own: bool,
    at: Pt,
    what: String,
    nets: Vec<&'l str>,
    pads: Vec<&'l Pad>,
}

/// What of one kind is below its limit
#[derive(Default)]
struct Found<'l> {
    count: usize,
    worst: Option<Worst<'l>>,
}

impl<'l> Found<'l> {
    fn add(&mut self, worst: Worst<'l>) {
        self.count += 1;
        let short = |w: &Worst| w.value / w.limit;
        if self.worst.as_ref().is_none_or(|w| short(&worst) < short(w)) {
            self.worst = Some(worst);
        }
    }
}

/// The limits that hold for a board: those of the project file, else those of the fab
struct Limits<'c, 'a> {
    cx: &'c Ctx<'a>,
    fab: &'static Fab,
}

/// A limit in nm, or a plain ratio, and whether the project file states it
#[derive(Clone, Copy)]
struct Limit {
    value: f64,
    own: bool,
}

impl Limits<'_, '_> {
    /// A length from the setting `name`, else the fab's, nm
    fn length(&self, name: &str, fab: Option<f64>) -> Option<Limit> {
        let limit = self.ratio(name, fab)?;
        Some(Limit {
            value: limit.value * NM_PER_MM,
            ..limit
        })
    }

    fn ratio(&self, name: &str, fab: Option<f64>) -> Option<Limit> {
        let set = Some(self.cx.param(&META, name)).filter(|v| *v > 0.0);
        let value = set.or(fab)?;
        Some(Limit {
            value,
            own: set.is_some(),
        })
    }
}

/// The boxes around the pads of each BGA
fn bga_boxes(layout: &Layout) -> Vec<draw_check::Rect> {
    let bga = layout.footprints.iter();
    bga.filter(|f| f.lib_id.to_uppercase().contains("BGA"))
        .filter_map(|f| {
            let balls = layout.pads_of(f).filter_map(measured_copper);
            let balls: Vec<Copper> = balls.flatten().collect();
            Some(bbox(&balls)?.grown(BGA_AROUND_NM))
        })
        .collect()
}

/// The tracks and gaps of each copper layer
fn copper<'l>(
    cx: &Ctx<'l>,
    limits: &Limits,
    board: &BoardCopper<'l>,
    tracks: &mut Found<'l>,
    gaps: &mut Found<'l>,
) {
    let layout = board.layout();
    let bga = bga_boxes(layout);
    for layer in &board.layers {
        let thickness = board.thickness(layer.role).map(|nm| nm as f64 / 1000.0);
        let row = limits.fab.copper(layer.side().is_some(), thickness);
        // A place between the balls of a BGA has the finer limit
        let at_place = |limit: Limit, at: Pt| match limits.fab.bga {
            Some(fine) if !limit.own && bga.iter().any(|b| b.contains(at)) => {
                limit.value.min(fine * NM_PER_MM)
            }
            _ => limit.value,
        };
        if let Some(limit) = limits.length("track", row.map(|r| r.track)) {
            for track in layout.tracks.iter().filter(|t| t.layer.role == layer.role) {
                let ends = [track.start, track.end];
                let least = ends.map(|p| at_place(limit, p));
                let least = least[0].min(least[1]);
                let value = track.width as f64;
                if value > 0.0 && value < least - ROUNDING_NM {
                    tracks.add(Worst {
                        value,
                        limit: least,
                        own: limit.own,
                        at: track.mid.unwrap_or(track.start),
                        what: format!("on {layer}"),
                        nets: track.net_name.as_deref().into_iter().collect(),
                        pads: Vec::new(),
                    });
                }
            }
        }
        if let Some(limit) = limits.length("gap", row.map(|r| r.gap))
            && layout.states.has(BoardData::Nets)
        {
            // The same two nets often run side by side for many pieces of track: that is one gap
            let mut pairs: BTreeMap<[&str; 2], Worst> = BTreeMap::new();
            for tight in tight_gaps(board, layer.role, limit.value) {
                let at = tight.near.middle();
                let least = at_place(limit, at);
                let error = if tight.poured {
                    FILL_ERROR_NM
                } else {
                    ROUNDING_NM
                };
                let value = tight.near.gap;
                let mut nets = tight.nets;
                nets.sort_unstable();
                if value >= least - error || pairs.get(&nets).is_some_and(|w| w.value <= value) {
                    continue;
                }
                let worst = Worst {
                    value,
                    limit: least,
                    own: limit.own,
                    at,
                    what: format!("on {layer}"),
                    nets: nets.to_vec(),
                    pads: Vec::new(),
                };
                pairs.insert(nets, worst);
            }
            pairs.into_values().for_each(|w| gaps.add(w));
        }
    }
    // The zones that are not measured are named once
    cx.pours();
}

/// The place of a hole, for a finding
fn hole_at<'l>(layout: &'l Layout, hole: &Drilled<'l>, value: f64, limit: Limit) -> Worst<'l> {
    let via = layout.vias.iter().find(|v| v.at == hole.at);
    let net = match hole.pad {
        Some(pad) => pad.net_name.as_deref(),
        None => via.and_then(|v| v.net_name.as_deref()),
    };
    let what = match (hole.via, hole.plated) {
        (true, _) => "a via",
        (false, true) => "a plated hole",
        (false, false) => "a hole without plating",
    };
    Worst {
        value,
        limit: limit.value,
        own: limit.own,
        at: hole.at,
        what: what.into(),
        nets: net.into_iter().collect(),
        pads: hole.pad.into_iter().collect(),
    }
}

/// The smallest hole of its sort that the fab makes, mm
fn fab_drill(fab: &Fab, layout: &Layout, hole: &Drilled) -> Option<f64> {
    if !hole.plated {
        return fab.bare_drill;
    }
    let least = if hole.via {
        fab.via_drill
    } else {
        fab.pin_drill
    }?;
    // A smaller drill for thin boards: a thickness that is not stated may be one
    let is_thin = |max: f64| {
        let thickness = layout.thickness.filter(|t| *t > 0);
        thickness.is_none_or(|t| t as f64 <= max * NM_PER_MM + ROUNDING_NM)
    };
    Some(match fab.thin {
        Some((drill, max)) if is_thin(max) => least.min(drill),
        _ => least,
    })
}

/// Whether the copper around a hole is meant to be there: a pad as large as its hole is a way to draw a hole without
/// copper, with a number or without one
fn is_ring_meant(hole: &Drilled, drawn: f64) -> bool {
    hole.pad.is_none() || drawn > 0.0
}

/// Whether a hole is deeper than the limit, both in widths of the hole
fn is_too_deep(depth: f64, limit: f64) -> bool {
    depth > limit + ASPECT_ROUNDING
}

/// The drills, slots, rings and depths of the holes
#[derive(Default)]
struct Holes<'l> {
    drill: Found<'l>,
    slot: Found<'l>,
    ring: Found<'l>,
    aspect: Found<'l>,
}

fn measure_holes<'l>(limits: &Limits, board: &BoardCopper<'l>) -> Holes<'l> {
    let (layout, fab) = (board.layout(), limits.fab);
    let mut out = Holes::default();
    // The ring is the same on all layers, so the thinnest copper decides
    let outside = board.layers.first().and_then(|l| {
        let thickness = board.thickness(l.role).map(|nm| nm as f64 / 1000.0);
        fab.copper(true, thickness)
    });
    let oversize = fab.oversize * NM_PER_MM;
    for hole in holes(layout).iter().filter(|h| !h.laser) {
        let width = hole.width as f64;
        if hole.is_slot() {
            let limit = if hole.plated { fab.slot } else { fab.bare_slot };
            let limit = limit.map(|mm| Limit {
                value: mm * NM_PER_MM,
                own: false,
            });
            if let Some(limit) = limit.filter(|l| width < l.value - ROUNDING_NM) {
                out.slot.add(hole_at(layout, hole, width, limit));
            }
        } else if let Some(limit) = limits
            .length("drill", fab_drill(fab, layout, hole))
            .filter(|l| width < l.value - ROUNDING_NM)
        {
            out.drill.add(hole_at(layout, hole, width, limit));
        }
        if !hole.plated {
            continue;
        }
        let stated = if hole.via {
            fab.via_ring
        } else {
            outside.and_then(|r| r.ring)
        };
        if let Some(limit) = limits.length("ring", stated)
            && let Some(drawn) = hole.ring
            && is_ring_meant(hole, drawn)
        {
            let value = (drawn - if limit.own { 0.0 } else { oversize / 2.0 }).max(0.0);
            if value < limit.value - ROUNDING_NM {
                out.ring.add(hole_at(layout, hole, value, limit));
            }
        }
        if let Some(limit) = limits.ratio("aspect", fab.aspect)
            && let Some(depth) = layout.thickness.filter(|t| *t > 0)
            && hole.through
        {
            let tool = width + if limit.own { 0.0 } else { oversize };
            let value = depth as f64 / tool;
            if is_too_deep(value, limit.value) {
                // The deepest hole is the worst one
                let turned = Limit {
                    value: 1.0 / limit.value,
                    own: limit.own,
                };
                out.aspect.add(hole_at(layout, hole, 1.0 / value, turned));
            }
        }
    }
    out
}

fn webs<'l>(limits: &Limits, layout: &'l Layout) -> Found<'l> {
    let mut out = Found::default();
    let Some(limit) = limits.length("web", limits.fab.web) else {
        return out;
    };
    for web in mask_webs(layout, limit.value - ROUNDING_NM) {
        let pads: Vec<&Pad> = web.pads.into_iter().flatten().collect();
        out.add(Worst {
            value: web.width,
            limit: limit.value,
            own: limit.own,
            at: web.at,
            what: format!("on the {}", super::side_name(web.side)),
            nets: Vec::new(),
            pads,
        });
    }
    out
}

fn corners<'l>(cx: &Ctx<'l>, limits: &Limits, layout: &'l Layout) -> Found<'l> {
    let mut out = Found::default();
    let edge = limits.length("corner", limits.fab.edge_radius);
    let cutout = limits.length("corner", limits.fab.cutout_radius);
    if edge.is_none() && cutout.is_none() {
        return out;
    }
    let Some(corners) = inner_corners(layout) else {
        cx.note(
            "LAY-37: the edge of the board is not closed, so its inner corners are not measured"
                .into(),
        );
        return out;
    };
    for corner in corners {
        let limit = if corner.cutout { cutout } else { edge };
        if let Some(limit) = limit.filter(|l| corner.radius < l.value - ROUNDING_NM) {
            out.add(Worst {
                value: corner.radius,
                limit: limit.value,
                own: limit.own,
                at: corner.at,
                what: if corner.cutout {
                    "in an opening of the board".into()
                } else {
                    "at the rim of the board".into()
                },
                nets: Vec::new(),
                pads: Vec::new(),
            });
        }
    }
    out
}

/// The finding on one kind
fn finding(cx: &Ctx, layout: &Layout, fab: &Fab, kind: Kind, found: &Found) -> Option<Finding> {
    let worst = found.worst.as_ref()?;
    let u = cx.units();
    let (key, nouns, measure) = kind.words();
    let figure = |v: f64| match kind {
        Kind::Aspect => format!("{} times the width", (10.0 / v).round() / 10.0),
        Kind::Corner if v <= 0.0 => "no radius".into(),
        _ => u.fine_len(v.round() as i64),
    };
    let nets: Vec<NetId> = worst
        .nets
        .iter()
        .filter_map(|n| cx.board().net_by_name(n))
        .collect();
    let parts: Vec<PartId> = worst
        .pads
        .iter()
        .filter_map(|p| layout.footprint(p.footprint).part)
        .collect();
    let mut names: Vec<&str> = nets
        .iter()
        .map(|n| cx.board().net(*n).name.as_str())
        .collect();
    names.dedup();
    let mut of_parts: Vec<&str> = parts
        .iter()
        .map(|p| cx.board().part(*p).designator.as_str())
        .collect();
    of_parts.dedup();
    let mut owner = String::new();
    if !names.is_empty() {
        owner.push_str(&format!(" of {}", and_list(&names)));
    }
    if !of_parts.is_empty() {
        owner.push_str(&format!(" ({})", and_list(&of_parts)));
    }
    let noun = nouns[usize::from(found.count > 1)];
    let limit = figure(worst.limit);
    let maker = if worst.own || fab.name.is_empty() {
        "the project file asks for".to_owned()
    } else {
        format!("{} makes", fab.name)
    };
    let (beyond, down_to) = match kind {
        Kind::Aspect => ("deeper than", "the deepest"),
        _ => ("below", "the least"),
    };
    let place = u.xy(worst.at.x, worst.at.y);
    let message = format!(
        "{} {noun} {beyond} the {measure} of {limit} that {maker}; {down_to} is {}, {}{owner} at {place}",
        found.count,
        figure(worst.value),
        worst.what,
    );
    let source = if worst.own {
        cx.param_source(&META, key)
    } else {
        Provenance::Vendor {
            name: format!("{}, {}", fab.name, fab.page),
        }
    };
    let mut out = cx
        .finding(&META)
        .subject(Subject::Board(cx.board_id))
        .key(key)
        .related_nets(nets)
        .related_parts(parts)
        .message(message)
        .fact("limit", limit, source)
        .fact(
            "worst",
            figure(worst.value),
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .input(format!("{key}.limit"), figure(worst.limit))
        .input(format!("{key}.worst"), figure(worst.value))
        .fix(kind.fix());
    if kind == Kind::Aspect
        && let Some(depth) = layout.thickness
    {
        let source = Provenance::Board {
            file: layout.file.clone(),
        };
        out = out.fact("board thickness", u.len(depth), source);
    }
    // The fab mills the corner rounder than it is drawn: the board is made, and something may not fit
    if kind == Kind::Corner {
        out = out.severity(Severity::Warning);
    }
    Some(out.build())
}

/// Notes the measures that the board file has no data for
fn note_lacks(cx: &Ctx, layout: &Layout, limits: &Limits) {
    let fab = limits.fab;
    let wanted = [
        (BoardData::Nets, "gaps", true),
        (BoardData::Drills, "holes", true),
        (
            BoardData::Mask,
            "solder mask",
            limits.ratio("web", fab.web).is_some(),
        ),
        (
            BoardData::Outline,
            "inner corners",
            limits.ratio("corner", fab.cutout_radius).is_some(),
        ),
    ];
    let lacks: Vec<&str> = wanted
        .iter()
        .filter(|(data, _, asked)| *asked && !layout.states.has(*data))
        .map(|(_, what, _)| *what)
        .collect();
    if !lacks.is_empty() {
        cx.note(format!(
            "LAY-37 does not measure the {}: the board file does not state them",
            and_list(&lacks)
        ));
    }
    let depth = limits.ratio("aspect", fab.aspect).is_some();
    if depth && layout.thickness.is_none_or(|t| t <= 0) {
        cx.note(
            "LAY-37 does not compare the depth of the holes: the board file states no thickness"
                .into(),
        );
    }
}

impl Check for Lay37 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each kind of feature against the limit that the project file sets, else the one of the chosen fab: one finding
    /// for a kind, at the place farthest below the limit, with the count. A limit that the fab does not state is not
    /// compared.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let layout = board.layout();
        let word = cx.choice(&META, "fab");
        let Some(fab) = fabs::of(word, board.layers.len()) else {
            cx.note(format!(
                "LAY-37: {word} states no limits for a board with {} copper layers",
                board.layers.len()
            ));
            return Vec::new();
        };
        let limits = Limits { cx, fab };
        note_lacks(cx, layout, &limits);
        let (mut tracks, mut gaps) = (Found::default(), Found::default());
        copper(cx, &limits, board, &mut tracks, &mut gaps);
        let holes = if layout.states.has(BoardData::Drills) {
            measure_holes(&limits, board)
        } else {
            Holes::default()
        };
        let web = if layout.states.has(BoardData::Mask) {
            webs(&limits, layout)
        } else {
            Found::default()
        };
        let corner = if layout.states.has(BoardData::Outline) {
            corners(cx, &limits, layout)
        } else {
            Found::default()
        };
        Kind::ALL
            .into_iter()
            .filter_map(|kind| {
                let found = match kind {
                    Kind::Track => &tracks,
                    Kind::Gap => &gaps,
                    Kind::Drill => &holes.drill,
                    Kind::Slot => &holes.slot,
                    Kind::Ring => &holes.ring,
                    Kind::Aspect => &holes.aspect,
                    Kind::Web => &web,
                    Kind::Corner => &corner,
                };
                finding(cx, layout, fab, kind, found)
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lay37));

#[cfg(test)]
mod tests {
    use super::fabs::{FABS, WORDS, of};
    use crate::RunOptions;
    use crate::testing::{fingerprints, report_with, with_project};

    // A 2.4 mm board at a fab that makes 0.1016 mm tracks, 0.127 mm gaps, 0.2 mm holes as deep as 8 times their
    // width, rings of 0.127 mm, slots of 0.5 mm and webs of 0.1016 mm, with a tool of 0.5 mm radius set for the edge
    #[test]
    fn one_finding_for_each_kind() {
        let options = with_project("lay-37_below_the_limits");
        let report = report_with(&super::Lay37, "lay-37_below_the_limits", &options);
        let found: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        let kinds = [
            "1 track piece below the width of 0.1016 mm",
            "1 gap between two nets below the width of 0.127 mm",
            "1 hole below the diameter of 0.2 mm",
            "2 slots below the width of 0.5 mm",
            "1 copper ring below the width of 0.127 mm",
            "2 holes deeper than the depth of 8 times the width",
            "1 web of solder mask below the width of 0.1016 mm",
            "2 inner corners of the edge below the radius of 0.5 mm",
        ];
        assert_eq!(found.len(), kinds.len(), "{found:?}");
        for kind in kinds {
            assert!(found.iter().any(|m| m.contains(kind)), "{kind}: {found:?}");
        }
    }

    // The same circuit drawn to the limits
    #[test]
    fn nothing_at_the_limits() {
        let found = fingerprints(&super::Lay37, "lay-37_at_the_limits");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn not_run_without_a_fab() {
        let none = RunOptions::default();
        let report = report_with(&super::Lay37, "lay-37_below_the_limits", &none);
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-37"));
    }

    fn board_of(text: &str) -> erc_model::layout::Layout {
        erc_kicad::pcb::read(text, "b.kicad_pcb").unwrap().0
    }

    // Two pads 0.06 mm apart, in a footprint that allows bridges in the mask and in one that does not
    #[test]
    fn webs_in_a_footprint_that_allows_bridges() {
        let webs = |attr: &str| {
            let layout = board_of(&format!(
                r#"(kicad_pcb (version 20240108)
                (layers (0 "F.Cu" signal) (31 "B.Cu" signal) (39 "F.Mask" user)) (net 1 "A") (net 2 "B")
                (footprint "U" (layer "F.Cu") (at 0 0) (attr smd{attr})
                  (pad "1" smd rect (at 0 0) (size 0.2 1) (layers "F.Cu" "F.Mask") (net 1 "A"))
                  (pad "2" smd rect (at 0.26 0) (size 0.2 1) (layers "F.Cu" "F.Mask") (net 2 "B"))))"#
            ));
            super::mask_webs(&layout, 100_000.0).len()
        };
        assert_eq!(webs(""), 1);
        assert_eq!(webs(" allow_soldermask_bridges"), 0);
    }

    // A mechanical hole drawn as a pad without a number, as large as its drill, and a via without a ring
    #[test]
    fn a_pad_as_large_as_its_hole_has_no_ring() {
        let layout = board_of(
            r#"(kicad_pcb (version 20240108)
            (layers (0 "F.Cu" signal) (31 "B.Cu" signal)) (net 1 "A")
            (footprint "H" (layer "F.Cu") (at 0 0)
              (pad "" thru_hole circle (at 0 0) (size 3.2 3.2) (drill 3.2) (layers "*.Cu")))
            (via (at 9 0) (size 0.3) (drill 0.3) (layers "F.Cu" "B.Cu") (net 1)))"#,
        );
        let meant: Vec<(bool, bool)> = super::holes(&layout)
            .iter()
            .map(|h| (h.pad.is_some(), super::is_ring_meant(h, 0.0)))
            .collect();
        assert_eq!(meant.len(), 2, "{meant:?}");
        assert!(meant.contains(&(true, false)), "{meant:?}");
        assert!(meant.contains(&(false, true)), "{meant:?}");
    }

    // 1.6062 mm through a hole of 0.2 mm reads as 8 times the width
    #[test]
    fn a_depth_that_reads_as_the_limit_is_within_it() {
        assert!(!super::is_too_deep(8.031, 8.0));
        assert!(super::is_too_deep(8.1, 8.0));
    }

    #[test]
    fn each_fab_has_its_word() {
        assert!(FABS.iter().all(|f| WORDS.contains(&f.word)));
        for word in WORDS {
            assert!(of(word, 2).is_some(), "{word}");
        }
        assert!(of("aisler", 6).is_none());
    }

    // Inner layers have limits of their own, copper of an unknown weight those of the thinnest, and copper heavier
    // than the page has none
    #[test]
    fn limits_by_copper() {
        let fab = of("pcbway", 4).unwrap();
        let gap = |outside, um| fab.copper(outside, um).map(|c| c.gap);
        assert_eq!(gap(true, Some(35.0)), Some(0.1524));
        assert_eq!(gap(false, Some(35.0)), Some(0.127));
        assert_eq!(gap(true, None), Some(0.127));
        assert_eq!(gap(true, Some(210.0)), None);
    }
}
