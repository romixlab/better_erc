//! `LAY-2` Part or test point outside its area

use super::bodies::body;
use super::lay_6_marks::{places, polyline};
use super::side_name;
use crate::meta::*;
use crate::text::first_of;
use crate::{Ctx, Finding};
use draw_check::{Rect, Segment};
use erc_analysis::board::body::{Body, file_source};
use erc_analysis::board::copper::pad_outlines;
use erc_model::layout::{BoardData, Footprint, LayerKind, LayerRole, Layout, Nm, Pt, Side, Zone};
use erc_model::{PartClass, PartId, Provenance, natural_cmp};
use std::collections::BTreeMap;

pub struct Lay2;

const INSIDE: &str = "inside";
const OUTSIDE: &str = "outside";

static META: CheckMeta = CheckMeta {
    id: "LAY-2",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Positions),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: INSIDE,
            default: 0.0,
            unit: TEXT,
            doc: "which parts must be in which area, as `PARTS in AREA; PARTS in AREA`: designators separated by commas, a `*` at the end stands for any ending; the area is the name of a zone or rule area of the board, or a rectangle in mm (`10,10 to 90,60`)",
            choices: &[],
        },
        Param {
            name: OUTSIDE,
            default: 0.0,
            unit: TEXT,
            doc: "which parts must stay out of which area, written the same way",
            choices: &[],
        },
    ],
};

/// How deep a part may reach into an area that it only touches, nm: a courtyard drawn along the edge of the area
const TOUCH_NM: f64 = 50_000.0;

/// The distance between two places looked at along an outline, nm
const STEP_NM: f64 = 200_000.0;

/// How far outside an area's edge the centre of a pad may lie and still be on it, nm
const EDGE_NM: f64 = 1_000.0;

/// Parts written out in a message; the finding carries every one
const NAMES_MAX: usize = 8;

/// The inside of lines that close, in any order
struct Region(Vec<Segment>);

impl Region {
    fn new(outlines: impl IntoIterator<Item = Vec<Pt>>) -> Option<Region> {
        let mut edges = Vec::new();
        for outline in outlines {
            edges.extend(outline.windows(2).map(|p| Segment::new(p[0], p[1])));
        }
        (!edges.is_empty()).then_some(Region(edges))
    }

    /// Of an outline given by its corners, the first of them not repeated at the end
    fn of_corners(mut corners: Vec<Pt>) -> Option<Region> {
        corners.extend(corners.first().copied());
        Region::new([corners])
    }

    /// An even-odd count of the edges to the right of `at`
    fn holds(&self, at: Pt) -> bool {
        let right = |e: &&Segment| {
            (e.a.y > at.y) != (e.b.y > at.y) && {
                let along = (at.y - e.a.y) as f64 / (e.b.y - e.a.y) as f64;
                (at.x as f64) < e.a.x as f64 + along * (e.b.x - e.a.x) as f64
            }
        };
        self.0.iter().filter(right).count() % 2 == 1
    }

    fn off_edge(&self, at: Pt) -> f64 {
        let off = self.0.iter().map(|e| e.distance_to(at));
        off.fold(f64::INFINITY, f64::min)
    }

    /// Places along the edges, and the middle
    fn places(&self) -> Vec<Pt> {
        let corners = self.0.iter().flat_map(|e| [e.a, e.b]);
        let middle = Rect::around(corners).map(Rect::center);
        let along = self.0.iter().flat_map(|e| places(&[e.a, e.b], STEP_NM));
        along.chain(middle).collect()
    }

    /// Whether the two share more than an edge
    fn overlaps(&self, other: &Region) -> bool {
        let deep = |of: &Region, p: &Pt| of.holds(*p) && of.off_edge(*p) > TOUCH_NM;
        self.places()
            .iter()
            .any(|p| deep(other, p) && !self.is_past(*p))
            || other
                .places()
                .iter()
                .any(|p| deep(self, p) && !other.is_past(*p))
    }

    /// Whether a place taken from this region is outside it: the middle of an L
    fn is_past(&self, at: Pt) -> bool {
        !self.holds(at) && self.off_edge(at) > EDGE_NM
    }
}

/// An area that parts have to be in or out of
struct Area {
    /// The sides it is for
    sides: Vec<Side>,
    region: Region,
}

/// The sides whose copper a zone or rule area lists; both for one on inner or other layers only
fn sides_of(zone: &Zone) -> Vec<Side> {
    let listed: Vec<Side> = Side::BOTH
        .into_iter()
        .filter(|s| zone.on(LayerRole::on(LayerKind::Copper, *s)))
        .collect();
    if listed.is_empty() {
        Side::BOTH.to_vec()
    } else {
        listed
    }
}

/// A rectangle written by two corners in mm, `10,10 to 90,60`
fn rectangle(text: &str) -> Option<Rect> {
    let corner = |text: &str| {
        let (x, y) = text.split_once(',')?;
        Some(Pt::new(Nm::parse(x.trim())?, Nm::parse(y.trim())?))
    };
    let (from, to) = text.split_once(" to ")?;
    Some(Rect::of(corner(from)?, corner(to)?))
}

/// The areas a name of the setting stands for: a rectangle on both sides, or each zone of that name
fn areas(layout: &Layout, name: &str) -> Vec<Area> {
    if let Some(r) = rectangle(name) {
        let corners = vec![
            r.min,
            Pt::new(r.max.x, r.min.y),
            r.max,
            Pt::new(r.min.x, r.max.y),
        ];
        let region = Region::of_corners(corners);
        return region
            .map(|region| Area {
                sides: Side::BOTH.to_vec(),
                region,
            })
            .into_iter()
            .collect();
    }
    layout
        .all_zones()
        .filter(|z| z.name.as_deref() == Some(name))
        .filter_map(|z| {
            Some(Area {
                sides: sides_of(z),
                region: Region::of_corners(z.outline.clone())?,
            })
        })
        .collect()
}

/// One entry of a setting: which parts, and the name of the area
#[derive(Debug, PartialEq)]
struct Wish<'t> {
    parts: Vec<&'t str>,
    area: &'t str,
}

/// The entries of a setting; an entry that does not read comes as its text
fn wishes(text: &str) -> Vec<Result<Wish<'_>, &str>> {
    text.split([';', '\n'])
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(|entry| {
            let (parts, area) = entry.split_once(" in ").ok_or(entry)?;
            let parts: Vec<&str> = parts
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect();
            let area = area.trim();
            if parts.is_empty() || area.is_empty() {
                return Err(entry);
            }
            Ok(Wish { parts, area })
        })
        .collect()
}

/// Whether a designator is the pattern, or begins with it where it ends in `*`
fn fits(designator: &str, pattern: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(start) => designator.starts_with(start),
        None => designator == pattern,
    }
}

/// A part on the board that an area can be for
struct Placed<'l> {
    part: PartId,
    name: &'l str,
    footprint: &'l Footprint,
    is_test_point: bool,
    /// Where the file states no shapes of the part: its body by the part data or the package name
    known: Option<Body>,
}

/// The parts of the schematic that stand on the board: the fitted ones, and the test points, which are often pads only
fn placed<'l>(cx: &Ctx<'l>, layout: &'l Layout) -> Vec<Placed<'l>> {
    let b = cx.board();
    let shapes = [BoardData::Pads, BoardData::Courtyard];
    let has_shapes = shapes.iter().any(|d| layout.states.has(*d));
    let mut out: Vec<Placed> = layout
        .footprints
        .iter()
        .filter_map(|footprint| {
            let part = footprint.part.filter(|p| b.is_component(*p))?;
            let class = cx.classes().get(part);
            let is_test_point = class == PartClass::TestPoint;
            let stands = (cx.fitted(part) || is_test_point)
                && !class.is_mechanical()
                && class != PartClass::NetTie;
            stands.then_some(Placed {
                part,
                name: &b.part(part).designator,
                footprint,
                is_test_point,
                known: if has_shapes {
                    None
                } else {
                    body(cx, layout, part, footprint)
                },
            })
        })
        .collect();
    out.sort_by(|x, y| natural_cmp(x.name, y.name));
    out
}

impl Placed<'_> {
    /// What the part covers on a side: its courtyard there, and on its own side its pads
    fn body(&self, layout: &Layout, side: Side) -> Vec<Region> {
        let drawn = self
            .footprint
            .graphics
            .iter()
            .filter(|s| s.layer.is(LayerKind::Courtyard, side))
            .map(|s| polyline(&s.geom));
        let mut out: Vec<Region> = Region::new(drawn).into_iter().collect();
        if side == self.footprint.side {
            let pads = self.footprint.pads.iter().map(|id| layout.pad(*id));
            out.extend(
                pads.filter(|p| p.on_side(LayerKind::Copper, side))
                    .flat_map(pad_outlines)
                    .filter_map(Region::of_corners),
            );
        }
        out
    }

    /// Whether the part covers a piece of the area; where the file states no shapes (a placement file), whether its
    /// anchor lies in it, or the circle that its body fills whatever its rotation reaches into it
    fn overlaps(&self, layout: &Layout, area: &Area) -> bool {
        let shapes = [BoardData::Pads, BoardData::Courtyard];
        if !shapes.iter().any(|d| layout.states.has(*d)) {
            let at = self.footprint.at;
            let off = area.region.off_edge(at);
            let reaches = self
                .known
                .as_ref()
                .is_some_and(|b| off < b.inner() - TOUCH_NM);
            return area.sides.contains(&self.footprint.side)
                && (reaches || (area.region.holds(at) && off > EDGE_NM));
        }
        area.sides
            .iter()
            .flat_map(|side| self.body(layout, *side))
            .any(|body| body.overlaps(&area.region))
    }

    /// Whether the part is on a side: a test point where it can be touched, any other part where its body is
    fn is_on(&self, layout: &Layout, side: Side) -> bool {
        if self.is_test_point && layout.states.has(BoardData::Pads) {
            let mut pads = self.footprint.pads.iter().map(|id| layout.pad(*id));
            return pads.any(|p| p.on_side(LayerKind::Copper, side));
        }
        self.footprint.side == side
    }

    /// Whether the centres of all its pads lie in one of the areas; a footprint without pads goes by its anchor
    fn is_in(&self, layout: &Layout, areas: &[Area]) -> bool {
        let mut centres: Vec<Pt> = self
            .footprint
            .pads
            .iter()
            .map(|id| layout.pad(*id).at)
            .collect();
        if centres.is_empty() {
            centres.push(self.footprint.at);
        }
        let within = |a: &Area, at: Pt| a.region.holds(at) || a.region.off_edge(at) <= EDGE_NM;
        let on: Vec<&Area> = areas
            .iter()
            .filter(|a| a.sides.iter().any(|s| self.is_on(layout, *s)))
            .collect();
        centres.iter().all(|at| on.iter().any(|a| within(a, *at)))
    }
}

/// The finding on the parts that are wrong about one area
struct Fault<'a, 'l> {
    parts: Vec<&'a Placed<'l>>,
    /// Between the parts and the place of each
    what: String,
    /// The area as the finding's key and inputs name it
    area: String,
    fact: (String, Provenance),
    fix: String,
}

fn finding(cx: &Ctx, layout: &Layout, fault: Fault) -> Finding {
    let names: Vec<&str> = fault.parts.iter().map(|p| p.name).collect();
    let start = cx
        .finding(&META)
        .parts(fault.parts.iter().map(|p| p.part))
        .key(&fault.area)
        .message(format!("{} {}", first_of(&names, NAMES_MAX), fault.what))
        .fact("area", &fault.fact.0, fault.fact.1);
    fault
        .parts
        .iter()
        .take(NAMES_MAX)
        .fold(start, |f, p| {
            let at = p.footprint.at;
            let place = format!(
                "{}, {}",
                cx.units().xy(at.x, at.y),
                side_name(p.footprint.side)
            );
            let f = f.fact(format!("{} position", p.name), place, file_source(layout));
            match &p.known {
                Some(b) => f.fact(format!("{} body", p.name), &b.size, b.size.source.clone()),
                None => f,
            }
        })
        .input("area", &fault.area)
        .fix(fault.fix)
        .build()
}

fn board_file(layout: &Layout) -> Provenance {
    Provenance::Board {
        file: layout.file.clone(),
    }
}

/// The parts in the rule areas of the board that allow no footprints, one finding for each name of an area. The area
/// that a footprint brings is not for that footprint.
fn in_rule_areas(cx: &Ctx, layout: &Layout, parts: &[Placed]) -> Vec<Finding> {
    let forbids = |z: &Zone| {
        z.keepout
            .iter()
            .any(|(what, rule)| what == "footprints" && rule == "not_allowed")
    };
    let mut found: BTreeMap<String, Vec<&Placed>> = BTreeMap::new();
    for zone in layout.all_zones().filter(|z| forbids(z)) {
        // On no outer layer it forbids nothing that stands on the board
        let sides: Vec<Side> = Side::BOTH
            .into_iter()
            .filter(|s| zone.on(LayerRole::on(LayerKind::Copper, *s)))
            .collect();
        let Some(region) = Region::of_corners(zone.outline.clone()) else {
            continue;
        };
        let area = Area { sides, region };
        let name = zone.name.as_deref().filter(|n| !n.is_empty());
        for p in parts {
            let own = p.footprint.zones.iter().any(|z| std::ptr::eq(z, zone));
            if own || !p.overlaps(layout, &area) {
                continue;
            }
            let named = found
                .entry(name.unwrap_or_default().to_owned())
                .or_default();
            if !named.iter().any(|q| q.part == p.part) {
                named.push(p);
            }
        }
    }
    found
        .into_iter()
        .map(|(name, mut parts)| {
            parts.sort_by(|x, y| natural_cmp(x.name, y.name));
            let area = if name.is_empty() {
                "a rule area without a name".to_owned()
            } else {
                format!("the rule area {name}")
            };
            let fault = Fault {
                what: format!("in {area}, which allows no footprints"),
                fact: (format!("{area}, footprints not allowed"), board_file(layout)),
                fix: "move the parts out of the area, or correct the area where it is drawn too large"
                    .to_owned(),
                area: name,
                parts,
            };
            finding(cx, layout, fault)
        })
        .collect()
}

/// The parts that one of the two settings places wrong, one finding for each entry
fn against_setting(cx: &Ctx, layout: &Layout, parts: &[Placed], setting: &str) -> Vec<Finding> {
    let key = format!("{}.{setting}", META.id);
    let text = cx.config().text(&key).unwrap_or_default();
    let mut out = Vec::new();
    for wish in wishes(text) {
        let Wish {
            parts: patterns,
            area,
        } = match wish {
            Ok(wish) => wish,
            Err(entry) => {
                cx.note(format!(
                    "{key}: `{entry}` is not `PARTS in AREA`, so it is left out"
                ));
                continue;
            }
        };
        let areas = areas(layout, area);
        if areas.is_empty() {
            cx.note(format!(
                "{key}: the board has no zone or rule area {area}, and it is no rectangle like `10,10 to 90,60`"
            ));
            continue;
        }
        for pattern in &patterns {
            if !parts.iter().any(|p| fits(p.name, pattern)) {
                cx.note(format!("{key}: no part {pattern} stands on the board"));
            }
        }
        let wrong: Vec<&Placed> = parts
            .iter()
            .filter(|p| patterns.iter().any(|pattern| fits(p.name, pattern)))
            .filter(|p| match setting {
                INSIDE => !p.is_in(layout, &areas),
                _ => areas.iter().any(|a| p.overlaps(layout, a)),
            })
            .collect();
        if wrong.is_empty() {
            continue;
        }
        let (what, fix) = match setting {
            INSIDE => ("outside", "move the parts into it"),
            _ => ("in", "move the parts out of it"),
        };
        let must = match setting {
            INSIDE => "where the project file wants them",
            _ => "which the project file keeps free of them",
        };
        let fault = Fault {
            parts: wrong,
            what: format!("{what} the area {area}, {must}"),
            area: format!("{setting} {area}"),
            fact: (
                format!("{} {setting} {area}", patterns.join(", ")),
                cx.config().source(&key),
            ),
            fix: format!("{fix}, or correct `{key}`"),
        };
        out.push(finding(cx, layout, fault));
    }
    out
}

impl Check for Lay2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Parts in a rule area that allows no footprints, and parts and test points on the wrong side of the areas that
    /// the project file gives them; one finding for each area
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let parts = placed(cx, layout);
        let mut out = in_rule_areas(cx, layout, &parts);
        for setting in [INSIDE, OUTSIDE] {
            out.extend(against_setting(cx, layout, &parts, setting));
        }
        out
    }
}

inventory::submit!(Registered(&Lay2));

#[cfg(test)]
mod tests {
    use super::{Lay2, Region, Wish, fits, rectangle, wishes};
    use crate::testing::{fingerprints, report_with, with_project};
    use erc_model::pt_mm;

    const SCHEMATIC: &str = "lay-2_areas";

    // R1: in the rule area Rib. TP6: over the rule area Clamp of the other side (right). TP5: beside the rule area
    // Label, its pad on the edge (right). TP9, TP10: outside the probe field; TP7: over it on the other side. TP10:
    // in a rectangle that is to stay free.
    #[test]
    fn parts_in_the_wrong_place() {
        assert_eq!(
            fingerprints(&Lay2, SCHEMATIC),
            [
                "LAY-2:part R1",
                "LAY-2:part TP10",
                "LAY-2:part TP10|part TP7|part TP9",
            ]
        );
    }

    #[test]
    fn a_setting_that_leads_nowhere_is_said() {
        let mut opts = with_project(SCHEMATIC);
        opts.config
            .set_text("LAY-2.inside", "TP1 in Nowhere; X9 in Probe field; TP2")
            .unwrap();
        let report = report_with(&Lay2, SCHEMATIC, &opts);
        for part in ["zone or rule area Nowhere", "no part X9", "`TP2` is not"] {
            let said = report.notes.iter().any(|n| n.message.contains(part));
            assert!(said, "{part}");
        }
    }

    #[test]
    fn regions_that_share_more_than_an_edge() {
        let square = |x: f64, y: f64, side: f64| {
            let corners = [(x, y), (x + side, y), (x + side, y + side), (x, y + side)];
            Region::of_corners(corners.map(|(x, y)| pt_mm(x, y)).to_vec()).unwrap()
        };
        let area = square(0.0, 0.0, 10.0);
        for (x, y, side, meets) in [
            (10.0, 0.0, 2.0, false),
            (-2.0, 3.0, 2.0, false),
            (9.96, 0.0, 2.0, false),
            (9.0, 9.0, 2.0, true),
            (4.0, 4.0, 1.0, true),
            (0.0, 0.0, 10.0, true),
            (-5.0, -5.0, 20.0, true),
            (20.0, 0.0, 2.0, false),
        ] {
            let other = square(x, y, side);
            assert_eq!(area.overlaps(&other), meets, "{x}, {y}, {side}");
            assert_eq!(other.overlaps(&area), meets, "{x}, {y}, {side}");
        }
    }

    #[test]
    fn entries_of_a_setting() {
        assert_eq!(
            wishes("TP*, J1 in Probe field; R1; \n U1 in 10,10 to 90,60;"),
            [
                Ok(Wish {
                    parts: vec!["TP*", "J1"],
                    area: "Probe field"
                }),
                Err("R1"),
                Ok(Wish {
                    parts: vec!["U1"],
                    area: "10,10 to 90,60"
                }),
            ]
        );
        let r = rectangle("90,60 to 10.5, -10").unwrap();
        assert_eq!((r.min, r.max), (pt_mm(10.5, -10.0), pt_mm(90.0, 60.0)));
        assert_eq!(rectangle("Probe to 10,10"), None);
        assert!(fits("TP10", "TP*") && fits("R1", "R1") && !fits("R10", "R1"));
    }
}
