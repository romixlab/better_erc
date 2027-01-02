//! `LAY-32` Feedback track far from its pin or beside the switch node

use super::lay_31::{pads_of, placed};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::copper::{Copper, pad_outlines};
use erc_analysis::board::graph::{BoardCopper, Node};
use erc_analysis::board::near::Close;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::divider::Divider;
use erc_analysis::pins::PinUse;
use erc_model::layout::{BoardData, LayerRole, PadId, Pt};
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay32;

static META: CheckMeta = CheckMeta {
    id: "LAY-32",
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
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
        Need::Board(BoardData::Fills),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "distance",
            default: 10.0,
            unit: "mm",
            doc: "how far along the copper a part of the divider or of the compensation may be from its pin before it is listed",
            choices: &[],
        },
        Param {
            name: "gap",
            default: 1.0,
            unit: "mm",
            doc: "how near to copper of the switch node a track counts as beside it",
            choices: &[],
        },
        Param {
            name: "beside",
            default: 5.0,
            unit: "mm",
            doc: "how long a track may run beside the switch node before it is listed",
            choices: &[],
        },
        Param {
            name: "under",
            default: 1.0,
            unit: "mm",
            doc: "how long a track may run under the inductor or the diode",
            choices: &[],
        },
        Param {
            name: "tap",
            default: 5.0,
            unit: "mm",
            doc: "how far before the first output capacitor the output may be sensed",
            choices: &[],
        },
    ],
};

/// A resistor up to this carries the current it measures, and its nets are no sense tracks, ohms
const SHUNT_MAX: f64 = 1.0;

const UNDER_DOC: &str = "TI SNVA054C (AN-1229), section 8: a feedback trace must not pass under the inductor or the diode";
const TAP_DOC: &str =
    "ROHM 60AN066E Rev.004, section 7: sense the output at the output capacitor or behind it";

/// What a quiet track of a converter is for
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Feedback,
    Compensation,
    Sense,
}

impl Kind {
    const ALL: [(PinUse, Kind); 3] = [
        (PinUse::Feedback, Kind::Feedback),
        (PinUse::Compensation, Kind::Compensation),
        (PinUse::Sense, Kind::Sense),
    ];

    fn name(self) -> &'static str {
        match self {
            Kind::Feedback => "feedback",
            Kind::Compensation => "compensation",
            Kind::Sense => "sense",
        }
    }
}

/// A high-impedance net of a converter
struct Quiet {
    kind: Kind,
    net: NetId,
    /// The converter's pin on it; none for a divider's tap behind a series resistor
    pin: Option<PinId>,
}

/// A converter part: its switch nodes with the inductors and diodes at them, and its quiet nets
struct Stage {
    part: PartId,
    nodes: BTreeSet<NetId>,
    magnets: Vec<Edge>,
    quiet: Vec<Quiet>,
}

/// Whether a net is a small signal: no supply, no node of the power stage, and no current shunt on it
fn is_quiet(cx: &Ctx, net: NetId) -> bool {
    !cx.power().is_power_net(net)
        && !cx.power().switching_nodes.contains(&net)
        && cx.conduction().edges_at(net).all(|e| match e.element {
            Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => false,
            Element::Resistor(ohms) => ohms.is_some_and(|r| r > SHUNT_MAX),
            _ => true,
        })
}

/// The quiet nets of a converter's pins. Behind a series resistor at the feedback pin, the tap of the divider too.
fn quiet_nets(cx: &Ctx, part: PartId) -> Vec<Quiet> {
    let b = cx.board();
    let mut out: Vec<Quiet> = Vec::new();
    for pin in &b.part(part).pins {
        let (Some(net), Some(what)) = (b.pin(*pin).net, cx.pins().what(*pin)) else {
            continue;
        };
        let Some((_, kind)) = Kind::ALL.into_iter().find(|(of, _)| *of == what) else {
            continue;
        };
        if out.iter().any(|q| q.net == net) || !is_quiet(cx, net) {
            continue;
        }
        out.push(Quiet {
            kind,
            net,
            pin: Some(*pin),
        });
        let mut resistors = fitted_edges(cx, net, |e| matches!(e, Element::Resistor(_)));
        let (Some(series), None) = (resistors.next(), resistors.next()) else {
            continue;
        };
        let tap = series.far(net);
        if kind == Kind::Feedback && is_quiet(cx, tap) && out.iter().all(|q| q.net != tap) {
            out.push(Quiet {
                kind,
                net: tap,
                pin: None,
            });
        }
    }
    out
}

fn fitted_edges<'c>(
    cx: &'c Ctx,
    net: NetId,
    is: fn(Element) -> bool,
) -> impl Iterator<Item = &'c Edge> {
    cx.conduction()
        .edges_at(net)
        .filter(move |e| is(e.element) && cx.fitted(e.part))
}

fn stages(cx: &Ctx) -> Vec<Stage> {
    let mut nodes: BTreeMap<PartId, BTreeSet<NetId>> = BTreeMap::new();
    for c in &cx.power_tree().converters {
        if let Some(node) = c.switch_node.filter(|_| cx.fitted(c.part)) {
            nodes.entry(c.part).or_default().insert(node);
        }
    }
    let magnet = |e: Element| matches!(e, Element::Inductor | Element::Diode);
    let stage = |(part, nodes): (PartId, BTreeSet<NetId>)| {
        let at_nodes = nodes.iter().flat_map(|n| fitted_edges(cx, *n, magnet));
        let magnets: Vec<Edge> = at_nodes.filter(|e| e.part != part).copied().collect();
        Stage {
            part,
            quiet: quiet_nets(cx, part),
            magnets,
            nodes,
        }
    };
    nodes.into_iter().map(stage).collect()
}

/// The strip between the pads of a part with two ends: as wide as the narrower pad, from one pad to the other
fn between(copper: &BoardCopper, a: PadId, b: PadId) -> Option<Copper> {
    let layout = copper.layout();
    let (from, to) = (layout.pad(a).at, layout.pad(b).at);
    let (dx, dy) = ((to.x - from.x) as f64, (to.y - from.y) as f64);
    let length = dx.hypot(dy);
    if length <= 0.0 {
        return None;
    }
    let half = |id: PadId| {
        let pad = layout.pad(id);
        let off = |p: Pt| {
            let (x, y) = ((p.x - pad.at.x) as f64, (p.y - pad.at.y) as f64);
            (x * dy - y * dx).abs() / length
        };
        let corners = pad_outlines(pad).into_iter().flatten().map(off);
        corners.fold(0.0, f64::max)
    };
    Some(Copper {
        points: vec![from, to],
        radius: half(a).min(half(b)) as i64,
        closed: false,
    })
}

struct Judge<'c, 'a> {
    cx: &'c Ctx<'a>,
    copper: &'c BoardCopper<'a>,
}

impl Judge<'_, '_> {
    fn limit(&self, name: &str) -> f64 {
        self.cx.param(&META, name) * NM_PER_MM
    }

    fn len(&self, nm: f64) -> String {
        self.cx.units().len(nm.round() as i64)
    }

    fn board(&self) -> Provenance {
        Provenance::Board {
            file: self.copper.layout().file.clone(),
        }
    }

    fn layer(&self, role: LayerRole) -> String {
        let layers = self.copper.layout().copper();
        let found = layers.into_iter().find(|l| l.role == role);
        found.map_or_else(String::new, |l| l.to_string())
    }

    /// The parts of the divider or the compensation too far from the pin
    fn far(&self, stage: &Stage, q: &Quiet) -> Option<Finding> {
        let (cx, copper) = (self.cx, self.copper);
        let b = cx.board();
        let pin = q.pin.filter(|_| q.kind != Kind::Sense)?;
        let pads = pads_of(cx, copper.layout(), &[pin]);
        let parts: Vec<&Edge> = match q.kind {
            Kind::Compensation => fitted_edges(cx, q.net, |e| {
                matches!(e, Element::Resistor(_) | Element::Capacitor(_))
            })
            .collect(),
            _ => fitted_edges(cx, q.net, |e| matches!(e, Element::Resistor(_))).collect(),
        };
        let most = self.limit("distance");
        let mut far: Vec<(PartId, f64)> = Vec::new();
        for edge in parts {
            let ends = pads_of(cx, copper.layout(), &[edge.pin_at(q.net)]);
            let ways = pads
                .iter()
                .flat_map(|p| ends.iter().map(|e| copper.reach(*p, *e)));
            if let Some(way) = ways.min_by(f64::total_cmp).filter(|w| *w > most) {
                far.push((edge.part, way));
            }
        }
        far.sort_by(|a, c| c.1.total_cmp(&a.1));
        far.dedup_by_key(|(part, _)| *part);
        let (_, worst) = far.first()?;
        let names = designators(cx, far.iter().map(|(part, _)| *part));
        let verb = if far.len() > 1 { "are" } else { "is" };
        Some(
            cx.finding(&META)
                .part(stage.part)
                .net(q.net)
                .related_pins([pin])
                .related_parts(far.iter().map(|(part, _)| *part))
                .message(format!(
                    "{names} on the {} net {} {verb} up to {} along the copper from {}",
                    q.kind.name(),
                    b.net(q.net).name,
                    self.len(*worst),
                    b.pin_name(pin)
                ))
                .fact(
                    "distance",
                    format!("at most {}", self.len(most)),
                    cx.param_source(&META, "distance"),
                )
                .fact("way", format!("{} from pad to pad", self.len(*worst)), self.board())
                .fix("put these parts at the pin; the long track belongs on the side with the low impedance, such as the output")
                .candidate()
                .build(),
        )
    }

    /// A note for a zone that waits for its fill, and the findings of a check without one
    fn or_note(&self, q: &Quiet, found: Result<Vec<Close>, impl std::fmt::Display>) -> Vec<Close> {
        found.unwrap_or_else(|unfilled| {
            let name = &self.cx.board().net(q.net).name;
            self.cx
                .note(format!("LAY-32 leaves out the net {name}: {unfilled}"));
            Vec::new()
        })
    }

    /// The quiet track under an inductor or a diode of the power stage
    fn under(&self, stage: &Stage, q: &Quiet) -> Vec<Finding> {
        let (cx, layout) = (self.cx, self.copper.layout());
        let b = cx.board();
        let mut out = Vec::new();
        let mut seen: BTreeSet<PartId> = BTreeSet::new();
        for magnet in &stage.magnets {
            let ends = [magnet.pins.0, magnet.pins.1].map(|p| pads_of(cx, layout, &[p]));
            let (Some(a), Some(c)) = (ends[0].first(), ends[1].first()) else {
                continue;
            };
            let (Some(f), Some(cover)) =
                (placed(layout, magnet.part), between(self.copper, *a, *c))
            else {
                continue;
            };
            if !seen.insert(magnet.part) {
                continue;
            }
            let noisy: Vec<NetId> = stage.nodes.iter().copied().collect();
            let found = self.or_note(q, self.copper.under(q.net, &cover, f.side, &noisy));
            let length: f64 = found.iter().map(|c| c.length).sum();
            let Some(first) = found.first().filter(|_| length > self.limit("under")) else {
                continue;
            };
            let name = &b.part(magnet.part).designator;
            let layers: Vec<String> = found.iter().map(|c| self.layer(c.layer)).collect();
            out.push(
                cx.finding(&META)
                    .part(magnet.part)
                    .net(q.net)
                    .related_parts([stage.part])
                    .message(format!(
                        "the {} track {} of {} runs {} under {name} on {} at {}, with no plane between",
                        q.kind.name(),
                        b.net(q.net).name,
                        b.part(stage.part).designator,
                        self.len(length),
                        and_list(&layers),
                        cx.units().xy(first.at.x, first.at.y)
                    ))
                    .fact(
                        "feedback track",
                        "not under the inductor or the diode",
                        Provenance::Derived {
                            rule: UNDER_DOC.to_owned(),
                        },
                    )
                    .fact(
                        "under",
                        format!("at most {}", self.len(self.limit("under"))),
                        cx.param_source(&META, "under"),
                    )
                    .fact(format!("under {name}"), self.len(length), self.board())
                    .fix(format!("route the track around {name}, or on a layer behind a ground plane"))
                    .build(),
            );
        }
        out
    }

    /// The quiet track beside or over copper of a switch node
    fn beside(&self, stage: &Stage, q: &Quiet, node: NetId) -> Option<Finding> {
        let cx = self.cx;
        let b = cx.board();
        let within = self.limit("gap");
        let found = self.or_note(q, self.copper.close_to(q.net, node, within));
        // The same piece of track can be near the node on several layers
        let worst = found
            .iter()
            .max_by(|x, y| x.length.total_cmp(&y.length))
            .filter(|c| c.length > self.limit("beside"))?;
        let on = if worst.layer == worst.other {
            format!("on {}", self.layer(worst.layer))
        } else {
            format!(
                "on {} with the node on {} and no plane between",
                self.layer(worst.layer),
                self.layer(worst.other)
            )
        };
        let (track, noisy) = (&b.net(q.net).name, &b.net(node).name);
        Some(
            cx.finding(&META)
                .nets([q.net, node])
                .related_parts([stage.part])
                .message(format!(
                    "the {} track {track} of {} runs {} within {} of the switch node {noisy} {on}",
                    q.kind.name(),
                    b.part(stage.part).designator,
                    self.len(worst.length),
                    self.len(within)
                ))
                .fact(
                    "beside",
                    format!("at most {}", self.len(self.limit("beside"))),
                    cx.param_source(&META, "beside"),
                )
                .fact(
                    "closest",
                    format!(
                        "{} at {}",
                        self.len(worst.gap),
                        cx.units().xy(worst.at.x, worst.at.y)
                    ),
                    self.board(),
                )
                .fix("route the track away from the switch node, or on a layer behind a ground plane")
                .candidate()
                .build(),
        )
    }
}

/// Where a converter takes its output voltage from, and where it comes from
struct Sensed {
    part: PartId,
    output: NetId,
    /// What takes it: the top resistor of the divider, or the feedback pin itself
    by: PinId,
    /// The pins the output comes from: the inductor of a buck converter, the diode of a boost converter
    from: Vec<PinId>,
}

fn sensed(cx: &Ctx) -> Vec<Sensed> {
    let b = cx.board();
    let mut out = Vec::new();
    for c in cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| cx.fitted(c.part))
    {
        let (Some(node), Some(output), Some(pin)) = (c.switch_node, c.output, c.feedback) else {
            continue;
        };
        let magnet = |e: Element| matches!(e, Element::Inductor | Element::Diode);
        let from: Vec<PinId> = fitted_edges(cx, node, magnet)
            .filter(|e| e.part != c.part && e.far(node) == output)
            .map(|e| e.pin_at(output))
            .collect();
        let Some(net) = b.pin(pin).net else {
            continue;
        };
        let by = if net == output {
            Some(pin)
        } else {
            let divider = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), net);
            divider.filter(|d| d.top.end == output).and_then(|_| {
                let tops: Vec<PinId> = fitted_edges(cx, net, |e| matches!(e, Element::Resistor(_)))
                    .filter(|e| e.far(net) == output)
                    .map(|e| e.pin_at(output))
                    .collect();
                // Two resistors side by side: which one senses is not clear
                <[PinId; 1]>::try_from(tops).ok().map(|[top]| top)
            })
        };
        if let Some(by) = by.filter(|_| !from.is_empty()) {
            out.push(Sensed {
                part: c.part,
                output,
                by,
                from,
            });
        }
    }
    out
}

impl Judge<'_, '_> {
    /// How long the output goes on from where it is sensed to the nearest capacitor, nm, with that capacitor. `None`
    /// where the output is more than tracks: in a pour the current has no one way.
    fn before_capacitor(&self, s: &Sensed) -> Option<(PartId, f64)> {
        let (cx, copper) = (self.cx, self.copper);
        let layout = copper.layout();
        let net = copper.net(s.output)?;
        if !net.filled || net.nodes.iter().any(|n| matches!(n, Node::Pour(_))) {
            return None;
        }
        let [source] = pads_of(cx, layout, &s.from)[..] else {
            return None;
        };
        let [by] = pads_of(cx, layout, &[s.by])[..] else {
            return None;
        };
        let way = |a: PadId, c: PadId| Some(copper.path(s.output, a, c)?.length);
        let to_sense = way(source, by)?;
        let caps = fitted_edges(cx, s.output, |e| matches!(e, Element::Capacitor(_)))
            .filter(|e| cx.power().is_ground(e.far(s.output)));
        let mut nearest: Option<(PartId, f64)> = None;
        for cap in caps {
            for pad in pads_of(cx, layout, &[cap.pin_at(s.output)]) {
                // A capacitor that no track reaches leaves the picture open
                let (to_cap, across) = (way(source, pad)?, way(by, pad)?);
                // Three ways between three places meet at one point of the tracks: from there to the capacitor
                let after = ((to_cap + across - to_sense) / 2.0).max(0.0);
                if nearest.is_none_or(|(_, least)| after < least) {
                    nearest = Some((cap.part, after));
                }
            }
        }
        nearest
    }

    fn early(&self, s: &Sensed) -> Option<Finding> {
        let (cx, b) = (self.cx, self.cx.board());
        let most = self.limit("tap");
        let (cap, after) = self
            .before_capacitor(s)
            .filter(|(_, after)| *after > most)?;
        let (who, net, name) = (
            &b.part(s.part).designator,
            &b.net(s.output).name,
            &b.part(cap).designator,
        );
        Some(
            cx.finding(&META)
                .part(s.part)
                .net(s.output)
                .related_pins([s.by])
                .related_pins(s.from.iter().copied())
                .related_parts([cap])
                .message(format!(
                    "{who} senses {net} at {} before its output capacitor: the track to {} leaves {} before {name}, the nearest one",
                    and_list(&s.from.iter().map(|p| b.pin_name(*p)).collect::<Vec<_>>()),
                    b.pin_name(s.by),
                    self.len(after)
                ))
                .fact(
                    "sense point",
                    "at the output capacitor or behind it",
                    Provenance::Derived {
                        rule: TAP_DOC.to_owned(),
                    },
                )
                .fact(
                    "tap",
                    format!("at most {}", self.len(most)),
                    cx.param_source(&META, "tap"),
                )
                .fact(format!("sense point to {name}"), self.len(after), self.board())
                .fix(format!("take the track to {} from the pad of {name}", b.pin_name(s.by)))
                .build(),
        )
    }
}

impl Check for Lay32 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each converter with a switch node on the board: its feedback, compensation and sense nets, how far their
    /// parts are and what their tracks pass, and where the output is sensed
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(copper) = cx.copper() else {
            return Vec::new();
        };
        let judge = Judge { cx, copper };
        let mut out = Vec::new();
        for stage in stages(cx) {
            for q in &stage.quiet {
                out.extend(judge.far(&stage, q));
                out.extend(judge.under(&stage, q));
                let nodes = stage.nodes.iter();
                out.extend(nodes.filter_map(|n| judge.beside(&stage, q, *n)));
            }
        }
        out.extend(sensed(cx).iter().filter_map(|s| judge.early(s)));
        out
    }
}

inventory::submit!(Registered(&Lay32));

#[cfg(test)]
mod tests {
    use crate::testing::{report_with, with_project};

    const SCHEMATIC: &str = "lay-32_feedback_tracks";

    fn names(of: &[crate::Finding]) -> Vec<String> {
        let mut names: Vec<String> = of
            .iter()
            .map(|f| f.fingerprint_names().to_owned())
            .collect();
        names.sort();
        names
    }

    // U3's feedback track runs under L3, and U5 senses its output 13 mm before the capacitor. Listed: U2 and U3 with
    // the divider away from the pin, U4 with its feedback track beside the switch node, and U6 with its compensation
    // 24 mm away. Right: U1, and U7, whose feedback track passes under L7 on the bottom behind the ground plane.
    #[test]
    fn feedback_tracks() {
        let report = report_with(&super::Lay32, SCHEMATIC, &with_project(SCHEMATIC));
        let warned = ["LAY-32:net /+5V_5|part U5", "LAY-32:net /FB3|part L3"];
        assert_eq!(names(&report.findings), warned);
        let listed = [
            "LAY-32:net /COMP6|part U6",
            "LAY-32:net /FB2|part U2",
            "LAY-32:net /FB3|part U3",
            "LAY-32:net /FB4|net /SW4",
        ];
        assert_eq!(names(&report.candidates), listed);
    }

    #[test]
    fn quiet_with_other_limits() {
        let mut opts = with_project(SCHEMATIC);
        for (key, value) in [
            ("distance", 40.0),
            ("beside", 20.0),
            ("under", 10.0),
            ("tap", 20.0),
        ] {
            opts.config.set(&format!("LAY-32.{key}"), value).unwrap();
        }
        let report = report_with(&super::Lay32, SCHEMATIC, &opts);
        assert!(report.findings.is_empty(), "{:?}", names(&report.findings));
        assert!(report.candidates.is_empty());
    }
}
