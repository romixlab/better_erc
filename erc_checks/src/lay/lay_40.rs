//! `LAY-40` Part, via or copper step in a flex bend

use super::lay_9::outline_box;
use super::{NM_PER_MM, distance};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::project_file::bends::{BendDef, Flexing};
use crate::project_file::nets::toml_key;
use crate::text::{and_list, first_of};
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::board::copper::{Copper, measured_copper};
use erc_model::layout::{BoardData, Footprint, LayerRole, Layout, Pad, Pt, Track};
use erc_model::{NetId, PartId, Provenance, Subject, pt_mm};
use std::collections::BTreeSet;

pub struct Lay40;

static META: CheckMeta = CheckMeta {
    id: "LAY-40",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Copper),
        Need::Project("bends"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "angle",
        default: 5.0,
        unit: "degrees",
        doc: "how far from a right angle a track may cross a bend",
        choices: &[],
    }],
};

/// What only touches the edge of a bend is not in it, nm
const ROUNDING_NM: f64 = 1_000.0;

/// The shortest way of a track in a bend that is looked at, nm
const WAY_NM_MIN: f64 = 10_000.0;

/// How many names a message lists
const NAMES_MAX: usize = 6;

/// The smallest inside radius of a bend as a multiple of the thickness, for one, two and more copper layers: IPC-2223
/// as the page quotes it
const STATIC_RATIOS: [f64; 3] = [6.0, 6.0, 12.0];
const DYNAMIC_RATIOS: [f64; 3] = [100.0, 150.0, 200.0];

/// The part of the board that one bend takes
struct Zone<'c> {
    name: &'c str,
    def: &'c BendDef,
    /// One end of the bend line
    from: Pt,
    /// The direction of the line, of length 1
    along: (f64, f64),
    /// nm
    length: f64,
    /// Half of what the bend takes across its line, nm
    half: f64,
    area: Copper,
}

impl<'c> Zone<'c> {
    fn of(name: &'c str, def: &'c BendDef) -> Zone<'c> {
        let [from, to] = def.line_mm.map(|(x, y)| pt_mm(x, y));
        let length = distance(from, to).max(1.0);
        let along = (
            (to.x - from.x) as f64 / length,
            (to.y - from.y) as f64 / length,
        );
        let half = (def.across_mm() / 2.0 * NM_PER_MM - ROUNDING_NM).max(ROUNDING_NM);
        let corner = |u: f64, v: f64| {
            Pt::new(
                from.x + (along.0 * u - along.1 * v).round() as i64,
                from.y + (along.1 * u + along.0 * v).round() as i64,
            )
        };
        let area = Copper::area(vec![
            corner(0.0, -half),
            corner(length, -half),
            corner(length, half),
            corner(0.0, half),
        ]);
        Zone {
            name,
            def,
            from,
            along,
            length,
            half,
            area,
        }
    }

    /// A place by its way along the line and its distance from it, nm
    fn local(&self, at: Pt) -> (f64, f64) {
        let (x, y) = ((at.x - self.from.x) as f64, (at.y - self.from.y) as f64);
        (
            x * self.along.0 + y * self.along.1,
            y * self.along.0 - x * self.along.1,
        )
    }

    fn holds(&self, at: Pt) -> bool {
        let (u, v) = self.local(at);
        (0.0..=self.length).contains(&u) && v.abs() <= self.half
    }

    fn touches(&self, copper: &Copper) -> bool {
        self.area.nearest(copper).is_some_and(|n| n.gap <= 0.0)
    }

    /// The part of a straight line that lies in the bend
    fn clip(&self, a: Pt, b: Pt) -> Option<[Pt; 2]> {
        let ((ua, va), (ub, vb)) = (self.local(a), self.local(b));
        let (mut from, mut to) = (0.0_f64, 1.0_f64);
        for (at, step, low, high) in [
            (ua, ub - ua, 0.0, self.length),
            (va, vb - va, -self.half, self.half),
        ] {
            if step.abs() < 1.0 {
                if at < low || at > high {
                    return None;
                }
                continue;
            }
            let (x, y) = ((low - at) / step, (high - at) / step);
            from = from.max(x.min(y));
            to = to.min(x.max(y));
        }
        let place = |t: f64| {
            Pt::new(
                a.x + ((b.x - a.x) as f64 * t).round() as i64,
                a.y + ((b.y - a.y) as f64 * t).round() as i64,
            )
        };
        (from < to).then(|| [place(from), place(to)])
    }

    /// The stretches of a track in the bend, each with how far from a right angle it crosses the line, degrees
    fn stretches(&self, track: &Track) -> Vec<([Pt; 2], f64)> {
        let line = Copper::track(track).points;
        line.windows(2)
            .filter_map(|two| {
                let [a, b] = self.clip(two[0], two[1])?;
                let way = distance(a, b);
                // The direction of the whole piece: a cut end is rounded
                let whole = distance(two[0], two[1]);
                let (u, v) = (self.local(two[0]).0, self.local(two[1]).0);
                (way >= WAY_NM_MIN)
                    .then(|| ([a, b], ((v - u).abs() / whole).min(1.0).asin().to_degrees()))
            })
            .collect()
    }

    /// The source of one of its keys in the project file
    fn source(&self, cx: &Ctx, key: &str) -> Provenance {
        let name = toml_key(self.name);
        cx.config().source(&format!("bends.{name}.{key}"))
    }
}

/// A track in a bend, for the message
struct Crossing<'l> {
    track: &'l Track,
    at: Pt,
    /// From a right angle, degrees
    off: f64,
}

/// The pads of a footprint in the bend, or its body over it
fn is_in(cx: &Ctx, layout: &Layout, zone: &Zone, f: &Footprint) -> bool {
    let copper = |p: &Pad| measured_copper(p).unwrap_or_else(|| vec![Copper::point(p.at)]);
    let pads: Vec<&Pad> = layout.pads_of(f).filter(|p| p.is_copper()).collect();
    if pads
        .iter()
        .any(|p| copper(p).iter().any(|c| zone.touches(c)))
    {
        return true;
    }
    // A part that stands across the bend with its pads on both sides of it
    let is_placed = f.part.is_some_and(|p| cx.fitted(p)) && !f.attrs.exclude_from_pos_files;
    let (one, other): (Vec<&Pad>, Vec<&Pad>) =
        pads.iter().copied().partition(|p| zone.local(p.at).1 > 0.0);
    is_placed
        && one
            .iter()
            .any(|a| other.iter().any(|b| zone.clip(a.at, b.at).is_some()))
}

/// The nets of the schematic by the names that copper of the board carries
fn nets_of<'n>(cx: &Ctx, names: impl Iterator<Item = &'n Option<String>>) -> BTreeSet<NetId> {
    let names: BTreeSet<&str> = names.filter_map(|n| n.as_deref()).collect();
    names
        .into_iter()
        .filter_map(|n| cx.board().net_by_name(n))
        .collect()
}

/// A finding on the nets, or on the board where the copper has none
fn on_nets<'f, 'a>(cx: &'f Ctx<'a>, zone: &Zone, nets: &BTreeSet<NetId>) -> FindingBuilder<'f, 'a> {
    let out = cx.finding(&META).key(zone.name);
    if nets.is_empty() {
        out.subject(Subject::Board(cx.board_id))
    } else {
        out.nets(nets.iter().copied())
    }
}

fn names(cx: &Ctx, nets: &BTreeSet<NetId>) -> String {
    let names: Vec<&str> = nets
        .iter()
        .map(|n| cx.board().net(*n).name.as_str())
        .collect();
    if names.is_empty() {
        "copper without a net".to_owned()
    } else {
        first_of(&names, NAMES_MAX)
    }
}

fn from_board(layout: &Layout) -> Provenance {
    Provenance::Board {
        file: layout.file.clone(),
    }
}

/// The parts with pads in the bend or a body across it
fn parts(cx: &Ctx, layout: &Layout, zone: &Zone) -> Option<Finding> {
    let found: Vec<&Footprint> = layout
        .footprints
        .iter()
        .filter(|f| is_in(cx, layout, zone, f))
        .collect();
    let first = found.first()?;
    let parts: BTreeSet<PartId> = found.iter().filter_map(|f| f.part).collect();
    let references: BTreeSet<&str> = found
        .iter()
        .map(|f| f.reference.as_str())
        .filter(|r| !r.is_empty())
        .collect();
    let references: Vec<&str> = references.into_iter().collect();
    let (said, verb) = match references.len() {
        0 => ("a footprint without a reference".to_owned(), "lies"),
        1 => (references[0].to_owned(), "lies"),
        _ => (first_of(&references, NAMES_MAX), "lie"),
    };
    let out = cx.finding(&META).key(zone.name);
    let out = if parts.is_empty() {
        out.subject(Subject::Board(cx.board_id))
    } else {
        out.parts(parts)
    };
    Some(
        out.message(format!(
            "{said} {verb} in the bend {}, at {}",
            zone.name,
            cx.units().xy(first.at.x, first.at.y)
        ))
        .fact("parts in the bend", found.len(), from_board(layout))
        .fact("bend line", line(cx, zone), zone.source(cx, "line"))
        .fix("move the part to a place that stays flat, or move the bend")
        .build(),
    )
}

/// The ends of the bend line, as a message says them
fn line(cx: &Ctx, zone: &Zone) -> String {
    let [a, b] = zone.def.line_mm.map(|(x, y)| pt_mm(x, y));
    let u = cx.units();
    format!("{} to {}", u.xy(a.x, a.y), u.xy(b.x, b.y))
}

fn vias(cx: &Ctx, layout: &Layout, zone: &Zone) -> Option<Finding> {
    let found: Vec<_> = layout
        .vias
        .iter()
        .filter(|v| zone.touches(&Copper::via(v)))
        .collect();
    let first = found.first()?;
    let nets = nets_of(cx, found.iter().map(|v| &v.net_name));
    let (count, verb) = match found.len() {
        1 => ("a via".to_owned(), "lies"),
        n => (format!("{n} vias"), "lie"),
    };
    Some(
        on_nets(cx, zone, &nets)
            .key("via")
            .message(format!(
                "{count} of {} {verb} in the bend {}, at {}",
                names(cx, &nets),
                zone.name,
                cx.units().xy(first.at.x, first.at.y)
            ))
            .fact("vias in the bend", found.len(), from_board(layout))
            .fact("bend line", line(cx, zone), zone.source(cx, "line"))
            .fix("move the via to a place that stays flat: its barrel cracks when the board around it bends")
            .build(),
    )
}

/// The stiffeners that reach into the bend
fn stiffeners(cx: &Ctx, zone: &Zone) -> Option<Finding> {
    let found: Vec<&String> = cx
        .config()
        .stiffeners
        .iter()
        .filter(|(_, s)| {
            let corners = s.outline_mm.iter().map(|(x, y)| pt_mm(*x, *y)).collect();
            zone.touches(&Copper::area(corners))
        })
        .map(|(name, _)| name)
        .collect();
    let first = found.first()?;
    let (word, verb) = if found.len() == 1 {
        ("stiffener", "reaches")
    } else {
        ("stiffeners", "reach")
    };
    let key = format!("stiffeners.{}.outline", toml_key(first));
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .key(zone.name)
            .key("stiffener")
            .message(format!(
                "the {word} {} {verb} into the bend {}",
                and_list(&found),
                zone.name
            ))
            .fact("stiffener", first, cx.config().source(&key))
            .fact("bend line", line(cx, zone), zone.source(cx, "line"))
            .fix("end the stiffener before the bend begins")
            .build(),
    )
}

/// The tracks that do not cross the bend at a right angle
fn slanted(cx: &Ctx, layout: &Layout, zone: &Zone, crossings: &[Crossing]) -> Option<Finding> {
    let allowed = cx.param(&META, "angle");
    let found: Vec<&Crossing> = crossings.iter().filter(|c| c.off > allowed).collect();
    let worst = found.iter().max_by(|a, b| a.off.total_cmp(&b.off))?;
    let nets = nets_of(cx, found.iter().map(|c| &c.track.net_name));
    let verb = if nets.len() > 1 { "run" } else { "runs" };
    Some(
        on_nets(cx, zone, &nets)
            .key("angle")
            .severity(Severity::Warning)
            .message(format!(
                "{} {verb} through the bend {} up to {:.0}° off a right angle, on {} at {}",
                names(cx, &nets),
                zone.name,
                worst.off,
                worst.track.layer,
                cx.units().xy(worst.at.x, worst.at.y)
            ))
            .fact(
                "off a right angle",
                format!("{:.1}°", worst.off),
                from_board(layout),
            )
            .fact(
                "allowed",
                format!("{allowed}°"),
                cx.param_source(&META, "angle"),
            )
            .fact("bend line", line(cx, zone), zone.source(cx, "line"))
            .fix("cross the bend straight, at a right angle to its line, and turn outside it")
            .build(),
    )
}

/// Where two tracks of different widths join in the bend, with the two widths, the smaller first
fn steps(zone: &Zone, crossings: &[Crossing]) -> Vec<(Pt, [i64; 2], usize)> {
    let mut out = Vec::new();
    for (i, a) in crossings.iter().enumerate() {
        for b in &crossings[i + 1..] {
            let (a, b) = (a.track, b.track);
            if a.net_name != b.net_name || a.layer.role != b.layer.role || a.width == b.width {
                continue;
            }
            let joins = |end: Pt, other: &Track| {
                let line = Copper::track(other).centreline();
                let near = line.nearest(&Copper::point(end));
                zone.holds(end) && near.is_some_and(|n| n.gap <= ROUNDING_NM)
            };
            let at = [(a.start, b), (a.end, b), (b.start, a), (b.end, a)]
                .into_iter()
                .find(|(end, other)| joins(*end, other));
            if let Some((at, _)) = at {
                out.push((at, [a.width.min(b.width), a.width.max(b.width)], i));
            }
        }
    }
    out
}

/// The tracks that change their width in the bend
fn stepped(cx: &Ctx, layout: &Layout, zone: &Zone, crossings: &[Crossing]) -> Option<Finding> {
    let found = steps(zone, crossings);
    let (at, [narrow, wide], i) = found
        .iter()
        .max_by_key(|(_, [narrow, wide], _)| wide - narrow)?;
    let nets = nets_of(
        cx,
        found.iter().map(|(_, _, i)| &crossings[*i].track.net_name),
    );
    let verb = if nets.len() > 1 { "change" } else { "changes" };
    let u = cx.units();
    Some(
        on_nets(cx, zone, &nets)
            .key("width")
            .severity(Severity::Warning)
            .message(format!(
                "{} {verb} the track width in the bend {}: {} to {} on {} at {}",
                names(cx, &nets),
                zone.name,
                u.len(*narrow),
                u.len(*wide),
                crossings[*i].track.layer,
                u.xy(at.x, at.y)
            ))
            .fact(
                "widths",
                format!("{} and {}", u.len(*narrow), u.len(*wide)),
                from_board(layout),
            )
            .fact("bend line", line(cx, zone), zone.source(cx, "line"))
            .fix("keep one width through the bend and change it where the board stays flat")
            .build(),
    )
}

/// How many copper layers a bend has
struct Layers {
    count: usize,
    /// With the zones that reach into the bend and have no current fill, whose copper may be there
    at_most: usize,
    source: Provenance,
}

/// The copper layers of a bend: what the project states, else the layers with copper in it
fn layers(cx: &Ctx, layout: &Layout, zone: &Zone, crossings: &[Crossing]) -> Layers {
    if let Some(n) = zone.def.layers {
        return Layers {
            count: n as usize,
            at_most: n as usize,
            source: zone.source(cx, "layers"),
        };
    }
    let tracks = crossings.iter().map(|c| c.track.layer.role);
    let pours = cx
        .pours()
        .iter()
        .filter(|p| p.area.nearest(&zone.area, 0.0).is_some());
    let (filled, open): (Vec<_>, Vec<_>) = pours.partition(|p| p.filled);
    let mut on: BTreeSet<LayerRole> = tracks.chain(filled.iter().map(|p| p.layer.role)).collect();
    let count = on.len().max(1);
    on.extend(open.iter().map(|p| p.layer.role));
    Layers {
        count,
        at_most: on.len().max(1),
        source: from_board(layout),
    }
}

/// A radius below the smallest one for the thickness and the layers
fn radius(cx: &Ctx, layout: &Layout, zone: &Zone, crossings: &[Crossing]) -> Option<Finding> {
    let def = zone.def;
    let Some(thickness) = def.thickness_mm else {
        cx.note(format!(
            "LAY-40 does not judge the radius of the bend {}: state its `thickness` under `[bends.{}]`",
            zone.name,
            toml_key(zone.name)
        ));
        return None;
    };
    let Layers {
        count: layers,
        at_most,
        source: counted,
    } = layers(cx, layout, zone, crossings);
    // A bend that does not say how often it moves is held to the smaller radius, which every bend needs
    let is_dynamic = def.flexing == Some(Flexing::Dynamic);
    let ratios = if is_dynamic {
        DYNAMIC_RATIOS
    } else {
        STATIC_RATIOS
    };
    let ratio_of = |layers: usize| ratios[layers.clamp(1, ratios.len()) - 1];
    let (ratio, source) = match def.ratio {
        Some(ratio) => (ratio, zone.source(cx, "ratio")),
        None => (
            ratio_of(layers),
            Provenance::Derived {
                rule: "IPC-2223".into(),
            },
        ),
    };
    let smallest = ratio * thickness;
    let is_enough = |smallest: f64| def.radius_mm >= smallest * (1.0 - 1e-6);
    if is_enough(smallest) {
        if def.ratio.is_none() && !is_enough(ratio_of(at_most) * thickness) {
            cx.note(format!(
                "LAY-40 does not judge the radius of the bend {}: zones without a current fill reach into it, and with \
                 their copper it may have {at_most} layers, which need a larger radius. Fill the zones and save the \
                 board, or state `layers` under `[bends.{}]`",
                zone.name,
                toml_key(zone.name)
            ));
        }
        return None;
    }
    let u = cx.units();
    let len = |mm: f64| u.len((mm * NM_PER_MM).round() as i64);
    let kind = if is_dynamic { "moving" } else { "fixed" };
    let plural = if layers == 1 { "" } else { "s" };
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .key(zone.name)
            .key("radius")
            .message(format!(
                "the bend {} has a radius of {}, and a {kind} bend with {layers} copper layer{plural} and a thickness \
                 of {} needs {}",
                zone.name,
                len(def.radius_mm),
                len(thickness),
                len(smallest)
            ))
            .fact("radius", len(def.radius_mm), zone.source(cx, "radius"))
            .fact("thickness", len(thickness), zone.source(cx, "thickness"))
            .fact("copper layers", layers, counted)
            .fact("radius over thickness", ratio, source)
            .fix("bend the board around a larger radius, or make it thinner or with fewer copper layers there")
            .build(),
    )
}

/// Whether the bend lies on the board at all; a board without an outline says nothing
fn is_on_board(layout: &Layout, zone: &Zone) -> bool {
    let (Some((low, high)), Some(own)) = (outline_box(layout), zone.area.bbox()) else {
        return true;
    };
    Rect::of(low, high).touches(own)
}

impl Check for Lay40 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each bend the project states, the strip of the board it takes: one finding each for the parts, the vias
    /// and the stiffeners in it, the tracks that do not cross it at a right angle, those that change their width in
    /// it, and a radius too small for the thickness and the copper layers.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (name, def) in &cx.config().bends {
            let zone = Zone::of(name, def);
            if !is_on_board(layout, &zone) {
                cx.note(format!(
                    "LAY-40: the bend {name} lies outside the board; its `line` is in the coordinates of the board file"
                ));
            }
            let crossings = crossings(layout, &zone);
            out.extend(parts(cx, layout, &zone));
            out.extend(vias(cx, layout, &zone));
            out.extend(stiffeners(cx, &zone));
            out.extend(slanted(cx, layout, &zone, &crossings));
            out.extend(stepped(cx, layout, &zone, &crossings));
            out.extend(radius(cx, layout, &zone, &crossings));
        }
        out
    }
}

/// The tracks with a stretch in the bend, each where it is farthest from a right angle
fn crossings<'l>(layout: &'l Layout, zone: &Zone) -> Vec<Crossing<'l>> {
    layout
        .tracks
        .iter()
        .filter(|t| t.layer.is_copper())
        .filter_map(|track| {
            let stretches = zone.stretches(track);
            let ([a, b], off) = stretches.into_iter().max_by(|x, y| x.1.total_cmp(&y.1))?;
            Some(Crossing {
                track,
                at: Rect::of(a, b).center(),
                off,
            })
        })
        .collect()
}

inventory::submit!(Registered(&Lay40));

#[cfg(test)]
mod tests {
    use super::Zone;
    use crate::project_file::bends::BendDef;
    use crate::testing::{design, fingerprints, fingerprints_with, report_with, with_project};
    use crate::{RunOptions, run_with};
    use erc_model::layer::kicad;
    use erc_model::pt_mm;

    // A two-layer flex with two bends. In `hinge` lie R1, a via of /GND, a change of width of /SIG_B, a slanted piece
    // of /SIG_C and the edge of a stiffener, and its radius is 1 mm where 1.2 mm are needed. Right: the straight track
    // of /SIG_D, and all that crosses or stands beside `fold`.
    const SCHEMATIC: &str = "lay-40_flex_tail";

    #[test]
    fn what_lies_in_a_bend() {
        let found = fingerprints(&super::Lay40, SCHEMATIC);
        let wanted = [
            "LAY-40:board lay-40_flex_tail",
            "LAY-40:board lay-40_flex_tail",
            "LAY-40:net /GND",
            "LAY-40:net /SIG_B",
            "LAY-40:net /SIG_C",
            "LAY-40:part R1",
        ];
        assert_eq!(found, wanted);
    }

    #[test]
    fn the_radius_follows_the_statement() {
        let of_board = |opts: &RunOptions| {
            fingerprints_with(&super::Lay40, SCHEMATIC, opts)
                .iter()
                .filter(|f| f.contains("board"))
                .count()
        };
        let mut opts = with_project(SCHEMATIC);
        opts.config.stiffeners.clear();
        assert_eq!(of_board(&opts), 1);
        // The maker allows less
        opts.config.bends.get_mut("hinge").unwrap().ratio = Some(5.0);
        assert_eq!(of_board(&opts), 0);
        // Without a thickness the radius is not judged, and a note says so
        let hinge = opts.config.bends.get_mut("hinge").unwrap();
        (hinge.ratio, hinge.thickness_mm) = (None, None);
        let report = report_with(&super::Lay40, SCHEMATIC, &opts);
        let noted = |n: &str| n.starts_with("LAY-40 does not judge the radius of the bend hinge");
        assert!(report.notes.iter().any(|n| noted(&n.message)));
        assert_eq!(of_board(&opts), 0);
    }

    #[test]
    fn zones_without_a_fill_leave_the_radius_open() {
        let plane = |layer: &str| erc_model::layout::Zone {
            name: None,
            net_name: Some("/GND".into()),
            layers: kicad::layer_sets(&[layer]),
            outline: [
                (100.0, 100.0),
                (160.0, 100.0),
                (160.0, 120.0),
                (100.0, 120.0),
            ]
            .map(|(x, y)| pt_mm(x, y))
            .to_vec(),
            priority: 0,
            connect_pads: "thermal".into(),
            clearance: None,
            min_thickness: None,
            thermal_gap: None,
            thermal_bridge_width: None,
            keepout: Vec::new(),
            filled: false,
            fills: Vec::new(),
        };
        let mut board = design(SCHEMATIC);
        let layout = board.boards[0].layout.as_mut().unwrap();
        layout.zones.extend(["In1.Cu", "In2.Cu"].map(plane));
        // Enough for two layers, which need 1.2 mm, and not for four, which need 2.4 mm
        let mut opts = with_project(SCHEMATIC);
        opts.config.bends.get_mut("hinge").unwrap().radius_mm = 1.5;
        let noted = |opts: &RunOptions| {
            let report = run_with(&[&super::Lay40], &board, opts).unwrap();
            let start = "LAY-40 does not judge the radius of the bend hinge: zones";
            report.notes.iter().any(|n| n.message.starts_with(start))
        };
        assert!(noted(&opts));
        opts.config.bends.get_mut("hinge").unwrap().layers = Some(2);
        assert!(!noted(&opts));
    }

    #[test]
    fn not_run_without_a_bend() {
        let report = report_with(&super::Lay40, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-40"));
    }

    #[test]
    fn a_bend_cuts_a_line() {
        let def = BendDef {
            line_mm: [(0.0, 0.0), (10.0, 10.0)],
            radius_mm: 1.0,
            angle_deg: 90.0,
            width_mm: Some(2.0),
            thickness_mm: None,
            layers: None,
            flexing: None,
            ratio: None,
        };
        let zone = Zone::of("slant", &def);
        assert!(zone.holds(pt_mm(5.0, 5.0)));
        assert!(!zone.holds(pt_mm(5.0, 7.0)));
        // Straight across the slanted line: 2 mm of it are in the bend
        let [a, b] = zone.clip(pt_mm(0.0, 10.0), pt_mm(10.0, 0.0)).unwrap();
        let way = super::distance(a, b);
        assert!((way - 2e6).abs() < 5e3, "{way}");
        // Past the end of the line, and beside it
        assert!(zone.clip(pt_mm(10.0, 14.0), pt_mm(14.0, 10.0)).is_none());
        assert!(zone.clip(pt_mm(0.0, 2.0), pt_mm(8.0, 10.0)).is_none());
    }
}
