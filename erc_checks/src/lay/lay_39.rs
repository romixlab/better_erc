//! `LAY-39` Connector faces into the board

use super::NM_PER_MM;
use super::lay_6_marks::{box_on, fab_box, polyline};
use crate::conn::conn_1::external;
use crate::conn::connectors;
use crate::meta::*;
use crate::project_file::stated_facts::Opening;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_analysis::board::rim::Rim;
use erc_model::class::ConnectorKind;
use erc_model::footprint::rotate;
use erc_model::geometry::Rect;
use erc_model::layout::{BoardData, Footprint, LayerKind, Layout, Pt, Side};
use erc_model::{PartClass, PartId, Provenance};

pub struct Lay39;

static META: CheckMeta = CheckMeta {
    id: "LAY-39",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Positions),
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Outline),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "slack",
            default: 1.0,
            unit: "mm",
            doc: "how far the board may go on in front of a connector before it is listed",
            choices: &[],
        },
        Param {
            name: "reach",
            default: 5.0,
            unit: "mm",
            doc: "how far the board goes on in front of a connector that is turned the wrong way, at least",
            choices: &[],
        },
    ],
};

/// The most connectors the note names
const NAMES_MAX: usize = 6;

/// How far the text that names the edge may be from the line it means, nm
const TEXT_TO_LINE_NM_MAX: f64 = 3_000_000.0;

/// The shortest line that draws the edge of the board, nm
const EDGE_LINE_NM_MIN: f64 = 1_000_000.0;

/// The least cosine between the ways out over two lines that mark the same edge
const SAME_WAY: f64 = 0.99;

/// The length of a direction while it is turned: places are whole nanometres
const UNIT_NM: i64 = 1_000_000;

/// How much farther along one axis than along the other the text has to be to tell the side by itself
const MAINLY: f64 = 2.0;

/// The way a connector opens, on the board
struct Facing {
    /// The middle of its pads
    from: Pt,
    /// A unit vector
    way: (f64, f64),
    /// From `from` to where the board should end: the edge that the footprint draws, or the front of the body, nm
    front: f64,
    /// `front` is a line or a body, not the place of a text near the edge or the courtyard around the body
    is_exact: bool,
    source: Provenance,
}

/// The box around the middles of the pads, on the board
fn pads_box(layout: &Layout, footprint: &Footprint) -> Option<Rect> {
    Rect::around(footprint.pads.iter().map(|id| layout.pad(*id).at))
}

fn middle(area: Rect) -> Pt {
    Pt::new(
        i64::midpoint(area.min.x, area.max.x),
        i64::midpoint(area.min.y, area.max.y),
    )
}

/// How far `p` is from `from` along a unit vector, nm
fn along(from: Pt, way: (f64, f64), p: Pt) -> f64 {
    (p.x - from.x) as f64 * way.0 + (p.y - from.y) as f64 * way.1
}

/// The facing that the project states, up to the front of the body that the fab layer draws, else of the courtyard
/// around it. `None` for a footprint without both: the pads do not say where the body ends.
fn stated(
    layout: &Layout,
    footprint: &Footprint,
    opening: Opening,
    source: Provenance,
) -> Option<Facing> {
    let drawn = match opening {
        Opening::Up => Pt::new(0, -1),
        Opening::Down => Pt::new(0, 1),
        Opening::Left => Pt::new(-1, 0),
        Opening::Right => Pt::new(1, 0),
    };
    // On the back the footprint is mirrored about its own x axis and then turned
    let own = match footprint.side {
        Side::Front => drawn,
        Side::Back => Pt::new(drawn.x, -drawn.y),
    };
    let turned = rotate(
        Pt::new(own.x * UNIT_NM, own.y * UNIT_NM),
        footprint.rotation,
    );
    let way = (
        turned.x as f64 / UNIT_NM as f64,
        turned.y as f64 / UNIT_NM as f64,
    );
    let from = middle(pads_box(layout, footprint)?);
    let fab = fab_box(footprint);
    let body = fab.or_else(|| box_on(footprint, LayerKind::Courtyard))?;
    let corners = [
        body.min,
        Pt::new(body.max.x, body.min.y),
        body.max,
        Pt::new(body.min.x, body.max.y),
    ]
    .map(|p| {
        let p = rotate(p, footprint.rotation);
        Pt::new(p.x + footprint.at.x, p.y + footprint.at.y)
    });
    let front = corners
        .into_iter()
        .map(|p| along(from, way, p))
        .max_by(f64::total_cmp)?;
    Some(Facing {
        from,
        way,
        front,
        is_exact: fab.is_some(),
        source,
    })
}

/// The facing that the footprint draws: the library marks the edge of the board with a text and often a line. The line
/// has all pads on one side, and the plug comes from the other.
fn drawn(layout: &Layout, footprint: &Footprint) -> Option<Facing> {
    let pads = pads_box(layout, footprint)?;
    let from = middle(pads);
    let text = footprint.texts.iter().find(|text| {
        let words = text.text.to_lowercase();
        words.contains("pcb edge") || words.contains("board edge")
    })?;
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    let lines = footprint
        .graphics
        .iter()
        .filter(|shape| shape.layer == text.layer)
        .filter_map(|shape| match polyline(&shape.geom)[..] {
            [a, b] => Some((a, b)),
            _ => None,
        });
    let near: Vec<(f64, (f64, f64), f64)> = lines
        .filter_map(|(a, b)| edge_line(layout, footprint, from, a, b))
        .map(|(way, front)| ((along(from, way, text.at) - front).abs(), way, front))
        .filter(|(off, ..)| *off <= TEXT_TO_LINE_NM_MAX)
        .collect();
    let edge = near.iter().min_by(|x, y| x.0.total_cmp(&y.0)).copied();
    if let Some((_, way, front)) = edge {
        // Lines at two sides, such as those of a dimension: which one the text means is not clear
        if near
            .iter()
            .any(|(_, other, _)| other.0 * way.0 + other.1 * way.1 < SAME_WAY)
        {
            return None;
        }
        return Some(Facing {
            from,
            way,
            front,
            is_exact: true,
            source,
        });
    }
    beside_pads(footprint, pads, from, text.at).map(|(way, front)| Facing {
        from,
        way,
        front,
        is_exact: false,
        source,
    })
}

/// The way out over a straight line that has all pads behind it, and its distance from the middle of the pads, nm
fn edge_line(
    layout: &Layout,
    footprint: &Footprint,
    from: Pt,
    a: Pt,
    b: Pt,
) -> Option<((f64, f64), f64)> {
    let (x, y) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    let length = x.hypot(y);
    if length < EDGE_LINE_NM_MIN {
        return None;
    }
    let normal = (y / length, -x / length);
    let front = along(from, normal, a);
    let (way, front) = if front < 0.0 {
        ((-normal.0, -normal.1), -front)
    } else {
        (normal, front)
    };
    let mut pads = footprint.pads.iter().map(|id| layout.pad(*id).at);
    pads.all(|at| along(from, way, at) < front)
        .then_some((way, front))
}

/// The side that a text without a line tells: it stands outside the pads, and mainly along one axis of the board
fn beside_pads(footprint: &Footprint, pads: Rect, from: Pt, text: Pt) -> Option<((f64, f64), f64)> {
    // The box of the pads is the one the text is beside only where the footprint is not turned in between
    if footprint.rotation.rem_euclid(90.0) != 0.0 {
        return None;
    }
    let (x, y) = ((text.x - from.x) as f64, (text.y - from.y) as f64);
    let is_outside =
        text.x < pads.min.x || text.x > pads.max.x || text.y < pads.min.y || text.y > pads.max.y;
    let way = if x.abs() > MAINLY * y.abs() {
        (x.signum(), 0.0)
    } else if y.abs() > MAINLY * x.abs() {
        (0.0, y.signum())
    } else {
        return None;
    };
    is_outside.then(|| (way, x.abs().max(y.abs())))
}

/// Whether the name of a footprint says that the plug goes in at a side
fn is_side_entry(footprint: &Footprint) -> bool {
    let name = footprint.lib_id.to_lowercase();
    [
        "horizontal",
        "rightangle",
        "right-angle",
        "right_angle",
        "angled",
    ]
    .iter()
    .any(|word| name.contains(word))
}

impl Check for Lay39 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each connector that a cable or a plug goes into and whose opening is known, how far the board goes on in
    /// front of it. More than `reach`, with less board behind it than in front, is an error: it is turned the wrong
    /// way. Anything else above `slack` is a candidate, and so is every card socket, as a card may go in over the
    /// board.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let Some(rim) = Rim::of(layout) else {
            return Vec::new();
        };
        let b = cx.board();
        let mut out = Vec::new();
        let mut unknown: Vec<&str> = Vec::new();
        let mut bodiless: Vec<&str> = Vec::new();
        for connector in connectors(cx) {
            if !external(cx, connector) {
                continue;
            }
            let name = b.part(connector).designator.as_str();
            let mut placed = layout
                .footprints
                .iter()
                .filter(|f| f.part == Some(connector));
            let Some(footprint) = placed.next() else {
                continue;
            };
            let opening = cx.config().connectors.get(name).and_then(|c| c.opening);
            let facing = match opening {
                Some(opening) => {
                    let source = cx.config().source(&format!("connectors.{name}.opening"));
                    stated(layout, footprint, opening, source)
                }
                None => drawn(layout, footprint),
            };
            match facing {
                Some(facing) => out.extend(judge(cx, connector, &rim, &facing)),
                None if opening.is_some() => bodiless.push(name),
                None if is_side_entry(footprint) => unknown.push(name),
                None => {}
            }
        }
        if !unknown.is_empty() {
            cx.note(format!(
                "LAY-39 does not know which way {} {}: state opening under [connectors.NAME] in the project file",
                first_of(&unknown, NAMES_MAX),
                if unknown.len() == 1 { "opens" } else { "open" },
            ));
        }
        if !bodiless.is_empty() {
            cx.note(format!(
                "LAY-39 does not know where the body of {} ends: the footprint draws no outline on the fab or the \
                 courtyard layer",
                first_of(&bodiless, NAMES_MAX),
            ));
        }
        out
    }
}

/// The finding for a connector with too much board in front of it. An opening narrower than `reach` is no edge for
/// certain: a plug does not fit in, but a milled gap may end the board. What rests on one is a candidate.
fn judge(cx: &Ctx, connector: PartId, rim: &Rim, facing: &Facing) -> Option<Finding> {
    let b = cx.board();
    let layout = b.layout.as_ref()?;
    let (slack, reach) = (
        cx.param(&META, "slack") * NM_PER_MM,
        cx.param(&META, "reach") * NM_PER_MM,
    );
    let back = (-facing.way.0, -facing.way.1);
    let (first, last) = (
        rim.ahead(facing.from, facing.way)?,
        rim.ahead_over(facing.from, facing.way, reach)?,
    );
    let behind = rim.ahead_over(facing.from, back, reach)?;
    let turned = |ahead: f64| ahead - facing.front > reach && ahead > behind;
    let is_sure = turned(first);
    let ahead = if is_sure { first } else { last };
    let excess = ahead - facing.front;
    if excess <= slack {
        return None;
    }
    let u = cx.units();
    let mm = |nm: f64| u.len((nm / NM_PER_MM * 10.0).round() as i64 * 100_000);
    let name = &b.part(connector).designator;
    let is_card = matches!(
        cx.classes().get(connector),
        PartClass::Connector {
            kind: Some(ConnectorKind::Card)
        }
    );
    let is_turned = turned(ahead);
    if !is_turned && !facing.is_exact {
        return None;
    }
    let over = if ahead > first {
        " past a narrow opening"
    } else {
        ""
    };
    let message = if is_turned {
        format!(
            "{name} opens into the board: {} of board in front of it{over}, and the edge behind it is nearer",
            mm(excess)
        )
    } else {
        format!(
            "{name} stands {} back from the edge of the board it opens to{over}: the plug may hit the board",
            mm(excess)
        )
    };
    let limit = if is_turned { "reach" } else { "slack" };
    let value = if is_turned { reach } else { slack };
    let from_board = Provenance::Board {
        file: layout.file.clone(),
    };
    let finding = cx
        .finding(&META)
        .part(connector)
        .message(message)
        .fact("board in front", mm(excess), from_board)
        .fact("opening", compass(facing.way), facing.source.clone())
        .fact(limit, mm(value), cx.param_source(&META, limit))
        .fix("turn the connector so that its opening is at the edge of the board, or move it to the edge");
    Some(if is_sure && !is_card {
        finding.build()
    } else {
        finding.candidate().build()
    })
}

/// The way on the board, as the editor shows it
fn compass(way: (f64, f64)) -> &'static str {
    if way.0.abs() >= way.1.abs() {
        if way.0 > 0.0 {
            "to the right of the board"
        } else {
            "to the left of the board"
        }
    } else if way.1 > 0.0 {
        "to the bottom of the board"
    } else {
        "to the top of the board"
    }
}

inventory::submit!(Registered(&Lay39));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, report_with, with_project};

    // J2 and J6 (on the back) are turned by 180°, and J5, on the back too, opens into the board by the project file. J3
    // stands 3 mm back from the edge, and J7 is a card socket that opens into the board: candidates. Right: J1 at the
    // left edge, J4 at the right edge by the project file, J8 on the back at the top edge.
    #[test]
    fn connectors_at_the_edge() {
        let found = fingerprints(&super::Lay39, "lay-39_connector_facing");
        let wanted = [
            "LAY-39:part J2",
            "LAY-39:part J3",
            "LAY-39:part J5",
            "LAY-39:part J6",
            "LAY-39:part J7",
        ];
        assert_eq!(found, wanted);
    }

    // J1 opens into the board with a slot of 1 mm in front of it. J2 stands 6 mm back from the edge with such a slot
    // behind it. Both are candidates, no errors. J3 is right: its footprint has no fab layer, and its courtyard ends at
    // the edge. J4 has neither, so nothing is said of it but a note.
    #[test]
    fn slots_and_bodies_that_are_not_drawn() {
        const SLOTS: &str = "lay-39_narrow_slots";
        let report = report_with(&super::Lay39, SLOTS, &with_project(SLOTS));
        assert!(report.findings.is_empty(), "{:?}", report.findings);
        let listed = report.candidates.iter().map(|f| f.fingerprint_names());
        let listed: Vec<&str> = listed.collect();
        assert_eq!(listed, ["LAY-39:part J1", "LAY-39:part J2"]);
        let notes: Vec<&str> = report.notes.iter().map(|n| n.message.as_str()).collect();
        let said = |part: &str| {
            notes
                .iter()
                .any(|n| n.contains(&format!("body of {part} ends")))
        };
        assert!(said("J4"), "{notes:?}");
        assert!(!said("J3"), "{notes:?}");
    }
}
