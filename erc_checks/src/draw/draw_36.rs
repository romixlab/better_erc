//! `DRAW-36` Near-miss alignment: label anchors, power symbols, tie verticals or part edges on one side of a part
//! or within a window, off a shared column or row by more than zero and less than the snap distance

use super::section::{Line, Section, line_up, sections};
use super::{ALIGN_SNAP, ALIGN_WINDOW, HEADING_SIZE, SECTION_REACH, location, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power::{NameRole, read_name};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::geometry::{Dir, Rect};
use erc_model::{LabelKind, Pt};
use std::collections::BTreeMap;

pub struct Draw36;

static META: CheckMeta = CheckMeta {
    id: "DRAW-36",
    category: "DRAW",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &["DRAW-10"],
    params: &[ALIGN_WINDOW, ALIGN_SNAP, HEADING_SIZE, SECTION_REACH],
};

/// An item by name and UUID: two labels of one name are two items
type ItemKey<'s> = (&'s str, &'s str);

fn item_key(item: &Item) -> ItemKey<'_> {
    (&item.name, &item.uuid)
}

/// An axis things line up on
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Axis {
    /// A column: x is compared
    X,
    /// A row: y is compared
    Y,
}

impl Axis {
    fn of(self, p: Pt) -> i64 {
        match self {
            Axis::X => p.x,
            Axis::Y => p.y,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
        }
    }

    /// How far apart the boxes are across the axis: negative when they run alongside each other
    fn apart(self, a: Rect, b: Rect) -> i64 {
        match self {
            Axis::X => (a.min.y - b.max.y).max(b.min.y - a.max.y),
            Axis::Y => (a.min.x - b.max.x).max(b.min.x - a.max.x),
        }
    }
}

/// What may line up with what: labels with labels, power symbols with power symbols, tie wires with tie wires,
/// parts with parts
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    /// Labels line up with labels of their own kind: local labels sit on stubs, ports in port columns
    Label(LabelKind),
    Power,
    Wire,
    Part,
}

/// A thing that can line up, with the lines it offers on an axis
struct Liner<'s> {
    item: &'s Item,
    class: Class,
    /// Where the lines come from: an anchor has one, a body its two edges, its centre and its pins, compared like
    /// with like
    lines: Vec<(u8, Pt)>,
}

/// The kind of line a pin of a part gives. Parts of different sizes with pins on one line are lined up, so a shared
/// pin line clears the pair; pins off each other say nothing, a pin pitch is no near miss.
const PIN_LINE: u8 = 3;

/// The kind of line a body's centre gives. Bodies of different sizes cannot have both edges on one line, so an edge
/// agreeing clears the pair but only their centres can miss.
const CENTRE_LINE: u8 = 1;

fn liners<'s>(scene: &'s Scene, axis: Axis) -> Vec<Liner<'s>> {
    let g = scene.geometry;
    let mut out = Vec::new();
    let mut labels = g.labels.iter();
    for item in &scene.items {
        let lines = match item.kind {
            K::Label => {
                let l = labels.next().expect("one item per label");
                (Class::Label(l.kind), vec![(0, l.at)])
            }
            K::Power => {
                let s = item.owner.map(|o| &g.symbols[o]);
                let at = s.and_then(|s| s.pins.first()).map(|p| p.at);
                (Class::Power, vec![(0, at.unwrap_or(item.rect.center()))])
            }
            K::Wire => {
                let across = match axis {
                    Axis::X => item.rect.width(),
                    Axis::Y => item.rect.height(),
                };
                if across != 0 {
                    continue;
                }
                (Class::Wire, vec![(0, item.rect.min)])
            }
            K::Body => {
                let r = item.rect;
                let mut lines = vec![(0, r.min), (CENTRE_LINE, r.center()), (2, r.max)];
                let pins = item.owner.iter().flat_map(|o| &g.symbols[*o].pins);
                lines.extend(pins.map(|p| (PIN_LINE, p.at)));
                (Class::Part, lines)
            }
            _ => continue,
        };
        out.push(Liner {
            item,
            class: lines.0,
            lines: lines.1,
        });
    }
    out
}

/// The smallest non-zero offset between two liners' lines, when no pair of their lines agrees exactly
fn miss(axis: Axis, a: &Liner, b: &Liner, snap: i64) -> Option<(i64, i64, i64)> {
    let span = |l: &Liner| match axis {
        Axis::X => l.item.rect.width(),
        Axis::Y => l.item.rect.height(),
    };
    let like = a.class != Class::Part || span(a) == span(b);
    let mut best = None;
    for (ka, pa) in &a.lines {
        for (_, pb) in b.lines.iter().filter(|(kb, _)| kb == ka) {
            let (va, vb) = (axis.of(*pa), axis.of(*pb));
            let off = (va - vb).abs();
            if off == 0 {
                return None;
            }
            let counts = *ka == CENTRE_LINE || (*ka != PIN_LINE && like);
            if counts && off < snap && best.is_none_or(|(o, _, _)| off < o) {
                best = Some((off, va, vb));
            }
        }
    }
    best
}

/// Two liners that miss each other: the offset and the two values on the axis
type Missed<'l, 's> = (&'l Liner<'s>, &'l Liner<'s>, i64, i64, i64);

/// The parts each label, power symbol or wire is tied to, by symbol and the side its pin leaves the body
fn sides(scene: &Scene, item: &Item) -> Vec<(usize, Dir)> {
    let Some(tie) = item.tie else {
        return Vec::new();
    };
    let g = scene.geometry;
    let parts = scene.ties[tie].pins.iter();
    parts
        .filter(|p| !g.symbols[p.symbol].power)
        .map(|p| (p.symbol, g.symbols[p.symbol].pins[p.pin].outward))
        .collect()
}

/// Where a liner's tie runs along the axis's line through `at`: the span its wires on that line cover across it,
/// with `at` itself
fn run_along(scene: &Scene, item: &Item, axis: Axis, at: Pt) -> (i64, i64) {
    let g = scene.geometry;
    let on_line = axis.of(at);
    let along = |p: Pt| match axis {
        Axis::X => p.y,
        Axis::Y => p.x,
    };
    let mut span = (along(at), along(at));
    let wires = item.tie.into_iter().flat_map(|t| &scene.ties[t].wires);
    for w in wires.map(|w| &g.wires[*w]) {
        if axis.of(w.a) == on_line && axis.of(w.b) == on_line {
            span.0 = span.0.min(along(w.a)).min(along(w.b));
            span.1 = span.1.max(along(w.a)).max(along(w.b));
        }
    }
    span
}

/// Whether lining up two liners would run one's wire into the other's: two ties side by side on neighbouring
/// lines that overlap are spacing, and one moved onto the other's line would join or cross them
fn would_join(scene: &Scene, axis: Axis, a: &Liner, b: &Liner) -> bool {
    if a.item.tie.is_none() || a.item.tie == b.item.tie {
        return false;
    }
    let (sa, sb) = (
        run_along(scene, a.item, axis, a.lines[0].1),
        run_along(scene, b.item, axis, b.lines[0].1),
    );
    sa.0 <= sb.1 && sb.0 <= sa.1
}

/// Whether two wires both end on pins of one symbol: they sit at its pin pitch, nothing to line up
fn one_symbol(scene: &Scene, a: &Item, b: &Item) -> bool {
    let symbols = |i: &Item| {
        let g = scene.geometry;
        let tie = i.tie.map(|t| &scene.ties[t]);
        let pins = tie.into_iter().flat_map(|t| &t.pins);
        pins.filter(|p| !g.symbols[p.symbol].power)
            .map(|p| p.symbol)
            .collect::<Vec<_>>()
    };
    let (sa, sb) = (symbols(a), symbols(b));
    sa.iter().any(|s| sb.contains(s))
}

/// What lines up inside a section, with the side a ladder is pulled to: rows of ground and of supply symbols with
/// rail labels, columns of input and of output ports
struct Ladder<'s> {
    what: &'static str,
    axis: Axis,
    /// The line is the one furthest this way when no line has more members
    low_wins: bool,
    members: Vec<(i64, &'s Item)>,
}

/// The ports and symbols of a section by what they are
fn ladders<'s>(scene: &'s Scene, section: &Section<'s>) -> [Ladder<'s>; 4] {
    let g = scene.geometry;
    let ladder = |what, axis, low_wins| Ladder {
        what,
        axis,
        low_wins,
        members: Vec::new(),
    };
    let mut out = [
        ladder("ground symbols", Axis::Y, false),
        ladder("supplies", Axis::Y, true),
        ladder("input ports", Axis::X, true),
        ladder("output ports", Axis::X, false),
    ];
    let labels: Vec<&Item> = scene.items.iter().filter(|i| i.kind == K::Label).collect();
    for item in &section.items {
        match item.kind {
            K::Power => {
                let Some(s) = item.owner.map(|o| &g.symbols[o]) else {
                    continue;
                };
                let at = s.pins.first().map_or(s.at, |p| p.at);
                let ground = matches!(read_name(&s.value, false).role, NameRole::Ground(_));
                out[usize::from(!ground)].members.push((at.y, *item));
            }
            K::Label => {
                let i = labels.iter().position(|l| std::ptr::eq(*l, *item));
                let Some(l) = i.map(|i| &g.labels[i]) else {
                    continue;
                };
                if matches!(read_name(&l.text.text, false).role, NameRole::Rail(_)) {
                    out[1].members.push((l.at.y, *item));
                } else if l.runs.is_horizontal() {
                    // A local label's text runs along its stub to the block, a flag away from it
                    let inward = l.kind == LabelKind::Local;
                    let left = (l.runs == Dir::Right) == inward;
                    out[if left { 2 } else { 3 }].members.push((l.at.x, *item));
                }
            }
            _ => {}
        }
    }
    out
}

/// A finding on the members of a section that form a ladder off their row or column
fn ladder_finding(
    cx: &Ctx,
    scene: &Scene,
    section: &Section,
    ladder: &Ladder,
    line: &Line,
) -> Finding {
    let sheet = sheet_subject(cx, scene);
    let n = ladder.axis.name();
    let what = ladder.what;
    let off: Vec<String> = line
        .off
        .iter()
        .map(|(v, i)| format!("{} at {n} {}", i.name, cx.units().coord(*v)))
        .collect();
    let at = |i: &Item| i.rect.center();
    let mut f = cx
        .finding(&META)
        .subject(sheet)
        .item(sheet, format!("section {} {what}", section.title))
        .key(n);
    for (_, i) in &line.off {
        f = f.location(location(scene, i, at(i))).key(i.uuid.clone());
    }
    f.message(format!(
        "section {}: {what} line up at {n} {}, off it: {}",
        section.title,
        cx.units().coord(line.at),
        off.join(", ")
    ))
    .fix("put them on one line, or clearly apart")
    .build()
}

impl Check for Draw36 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two liners of one class in line with each other, not alongside: neighbours by the window or by being on
    /// the same side of one part, compared along that side. Two ties whose wires would join or cross on one line
    /// are neighbouring rows, not a miss. Parallel wires and parts side by side are spacing, not a missed column. Of the
    /// wires of one tie, the pair with the smallest offset speaks for the rest. Then each section's ladders: its
    /// ground symbols, its supplies, its input and its output ports off their row or column.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let window = nm(cx, &META, &ALIGN_WINDOW);
        let snap = nm(cx, &META, &ALIGN_SNAP);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            for axis in [Axis::X, Axis::Y] {
                let liners = liners(scene, axis);
                let mut found: BTreeMap<(ItemKey, ItemKey), Missed> = BTreeMap::new();
                for (i, a) in liners.iter().enumerate() {
                    for b in &liners[i + 1..] {
                        if a.class != b.class || a.item.name == b.item.name {
                            continue;
                        }
                        let apart = axis.apart(a.item.rect, b.item.rect);
                        if apart < 0 {
                            continue;
                        }
                        if a.class == Class::Wire && one_symbol(scene, a.item, b.item) {
                            continue;
                        }
                        // A side of a part is a column (left, right) or a row (top, bottom): along it its labels
                        // line up, across it they sit on the part's pin rows
                        let same_side = {
                            let sb = sides(scene, b.item);
                            let along =
                                |s: &&(usize, Dir)| s.1.is_horizontal() == (axis == Axis::X);
                            sides(scene, a.item)
                                .iter()
                                .filter(along)
                                .any(|s| sb.contains(s))
                        };
                        if apart > window && !same_side {
                            continue;
                        }
                        let Some((off, va, vb)) = miss(axis, a, b, snap) else {
                            continue;
                        };
                        if a.class != Class::Part && would_join(scene, axis, a, b) {
                            continue;
                        }
                        // Two items of one name (two labels `SDA`) are two pairs
                        let key = (item_key(a.item), item_key(b.item));
                        let key = (key.0.min(key.1), key.0.max(key.1));
                        let e = found.entry(key).or_insert((a, b, off, va, vb));
                        if off < e.2 {
                            *e = (a, b, off, va, vb);
                        }
                    }
                }
                let sheet = sheet_subject(cx, scene);
                for (a, b, off, va, vb) in found.into_values() {
                    // A wire is pointed at its middle: its ends are corners other wires share
                    let at = |l: &Liner| match l.class {
                        Class::Wire => l.item.rect.center(),
                        _ => l.lines[0].1,
                    };
                    let (pa, pb) = (at(a), at(b));
                    let n = axis.name();
                    out.push(
                        cx.finding(&META)
                            .subject(sheet)
                            .scene_item(sheet, a.item)
                            .scene_item(sheet, b.item)
                            .key(n)
                            .location(location(scene, a.item, pa))
                            .location(location(scene, b.item, pb))
                            .message(format!(
                                "{} at {n} {}, {} at {n} {}: {}",
                                a.item.name,
                                cx.units().coord(va),
                                b.item.name,
                                cx.units().coord(vb),
                                cx.units().len(off)
                            ))
                            .fix("line them up, or move one clearly away")
                            .build(),
                    );
                }
            }
            for section in sections(cx, &META, scene) {
                for ladder in ladders(scene, &section) {
                    for line in line_up(&ladder.members, snap, ladder.low_wins) {
                        out.push(ladder_finding(cx, scene, &section, &ladder, &line));
                    }
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw36));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw36, "draw-36_near_miss"),
            ["DRAW-36:item label AAA|item label BBB|sheet /"]
        );
    }

    /// A wire's end is a corner other wires share: the finding points at its middle
    #[test]
    fn points_at_a_wire_s_middle() {
        let report = crate::testing::report_with(
            &super::Draw36,
            "draw-36_neighbour_rows",
            &Default::default(),
        );
        let locations = report.findings.iter().flat_map(|f| &f.locations);
        let wires = locations.filter(|l| l.what.starts_with("wire"));
        let at: Vec<_> = wires.map(|l| l.at).collect();
        assert_eq!(at, [Some((118.11, 50.8)), Some((140.97, 53.34))]);
    }

    #[test]
    fn ladder_in_a_section() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw36, "draw-36_section_ladder"),
            [
                "DRAW-36:item label IN0|item label IN1|sheet /",
                "DRAW-36:item label IN1|item label IN2|sheet /",
                "DRAW-36:item section Ladder ground symbols|sheet /",
                "DRAW-36:item section Ladder input ports|sheet /"
            ]
        );
    }
}
