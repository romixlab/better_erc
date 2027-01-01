//! `LAY-17` Decoupling capacitor far from its pin

use super::NM_PER_MM;
use super::lay_31::judged_pins;
use super::lay_43::shown;
use crate::dec::dec_7::{Decoupled, decoupled};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::board::copper::pads_gap;
use erc_analysis::board::graph::{BoardCopper, Node};
use erc_model::layout::{BoardData, Footprint, Layout, PadId};
use erc_model::{NetId, PartId, PinId, Provenance, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay17;

static META: CheckMeta = CheckMeta {
    id: "LAY-17",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Values,
        Need::Layout,
        Need::Board(BoardData::Pads),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "distance",
            default: 6.0,
            unit: "mm",
            doc: "the farthest the nearest capacitor may be from a supply pin, from pad edge to pad edge, and the \
                  longest track between them",
            choices: &[],
        },
        Param {
            name: "ground_via",
            default: 2.0,
            unit: "mm",
            doc: "the longest track between the ground pad of a capacitor and the ground pour or the via to it",
            choices: &[],
        },
    ],
};

/// A supply pin and the capacitor nearest to it
#[derive(Clone, Copy)]
struct Far {
    pin: PinId,
    cap: PartId,
    /// nm
    gap: f64,
    /// The gap is the track between them, not the straight line
    by_track: bool,
}

/// Where the parts are on the board, so that the many capacitors of a rail are not looked up in all footprints for each
/// pin
struct Places<'l> {
    layout: &'l Layout,
    by_part: BTreeMap<PartId, &'l Footprint>,
}

impl<'l> Places<'l> {
    fn of(layout: &'l Layout) -> Places<'l> {
        let mut by_part = BTreeMap::new();
        for f in &layout.footprints {
            if let Some(part) = f.part {
                by_part.entry(part).or_insert(f);
            }
        }
        Places { layout, by_part }
    }

    /// The pads of a pin of a part
    fn pads(&self, cx: &Ctx, part: PartId, pin: PinId) -> Vec<PadId> {
        let number = &cx.board().pin(pin).number;
        let pads = self.by_part.get(&part).map_or(&[][..], |f| &f.pads[..]);
        let is_own = |id: &PadId| self.layout.pad(*id).number == *number;
        pads.iter().copied().filter(is_own).collect()
    }

    /// The pads of the capacitors on a net, each with its capacitor
    fn of_caps(&self, cx: &Ctx, net: NetId, caps: &[PartId]) -> Vec<(PartId, PadId)> {
        let b = cx.board();
        let mut out = Vec::new();
        for cap in caps {
            let pins = b.part(*cap).pins.iter();
            for pin in pins.filter(|p| b.pin(**p).net == Some(net)) {
                out.extend(self.pads(cx, *cap, *pin).into_iter().map(|pad| (*cap, pad)));
            }
        }
        out
    }

    /// From the edge of one pad to the edge of another, nm
    fn gap(&self, a: PadId, b: PadId) -> f64 {
        pads_gap(self.layout.pad(a), self.layout.pad(b))
    }
}

/// A part, the net of its supply pins and the pads of the capacitors that can serve them
struct Served<'c> {
    net: NetId,
    load: &'c Decoupled,
    caps: Vec<(PartId, PadId)>,
}

/// The tracks of the board, where its file states them and the nets of its pads
fn copper<'c, 'a>(cx: &'c Ctx<'a>, layout: &Layout) -> Option<&'c BoardCopper<'a>> {
    let stated = [BoardData::Copper, BoardData::Nets];
    stated
        .iter()
        .all(|data| layout.states.has(*data))
        .then(|| cx.copper())
        .flatten()
}

/// The capacitor with the least track to a pin, pours and vias as no track. `None` where no copper joins them.
fn by_track(
    board: &BoardCopper,
    layout: &Layout,
    pin: PinId,
    own: &[PadId],
    caps: &[(PartId, PadId)],
) -> Option<Far> {
    own.iter()
        .filter_map(|from| {
            let net = board.net(layout.pad(*from).net?)?;
            let of = |node: Node| match node {
                Node::Pad(pad) => caps.iter().find(|(_, c)| *c == pad),
                _ => None,
            };
            let reach = board.track_to(*from, |node| of(node).is_some())?;
            let (cap, _) = *of(net.nodes[reach.node])?;
            Some(Far {
                pin,
                cap,
                gap: reach.track,
                by_track: true,
            })
        })
        .min_by(|a, b| a.gap.total_cmp(&b.gap))
}

/// Whether copper leads to a supply: a pour, or a pad of a part that is neither a capacitor nor `load`
fn is_fed(
    cx: &Ctx,
    board: &BoardCopper,
    net: NetId,
    nodes: &BTreeSet<usize>,
    load: PartId,
) -> bool {
    let layout = board.layout();
    board.net(net).is_some_and(|copper| {
        nodes.iter().any(|node| match copper.nodes[*node] {
            Node::Pour(_) => true,
            Node::Pad(pad) => {
                let part = layout.footprint(layout.pad(pad).footprint).part;
                part.is_none_or(|p| p != load && !cx.classes().get(p).is_capacitor())
            }
            _ => false,
        })
    })
}

/// The supply pins of a part whose near capacitors all hang behind them, each with the nearest of these: without the
/// pad of the pin no supply reaches the capacitor. A pin with one capacitor before it is right.
fn behind_pins(
    cx: &Ctx,
    board: &BoardCopper,
    places: &Places,
    served: &Served,
    max: f64,
) -> Vec<(PinId, PartId)> {
    let (net, load) = (served.net, served.load);
    let mut out = Vec::new();
    for pin in &load.pins {
        let own = places.pads(cx, load.part, *pin);
        // Several pads of one pin have several ways in
        let [pad] = own[..] else {
            continue;
        };
        let caps = served.caps.iter();
        let near: Vec<(PartId, PadId, f64)> = caps
            .map(|(cap, c)| (*cap, *c, places.gap(pad, *c)))
            .filter(|(_, _, gap)| *gap <= max)
            .collect();
        let nearest = near.iter().min_by(|a, b| a.2.total_cmp(&b.2));
        let Some((cap, cap_pad, _)) = nearest else {
            continue;
        };
        let hangs = |cap_pad: PadId| {
            let nodes = board.reached_without(cap_pad, pad);
            nodes.is_some_and(|nodes| !is_fed(cx, board, net, &nodes, load.part))
        };
        // The supply does come in at the pin, and the capacitor is joined to it by this copper
        let copper = board.net(net);
        let whole = copper.and_then(|c| Some(c.reached(&[c.of_pad(pad)?])));
        let is_joined = copper.zip(whole).is_some_and(|(copper, whole)| {
            copper
                .of_pad(*cap_pad)
                .is_some_and(|node| whole.contains(&node))
                && is_fed(cx, board, net, &whole, load.part)
        });
        if is_joined && near.iter().all(|(_, c, _)| hangs(*c)) {
            out.push((*pin, *cap));
        }
    }
    out
}

fn behind_finding(
    cx: &Ctx,
    layout: &Layout,
    net: NetId,
    part: PartId,
    behind: &[(PinId, PartId)],
) -> Finding {
    let b = cx.board();
    let said: Vec<String> = behind
        .iter()
        .map(|(pin, cap)| format!("{} behind {}", b.part(*cap).designator, b.pin_name(*pin)))
        .collect();
    cx.finding(&META)
        .severity(Severity::Suggestion)
        .pins(behind.iter().map(|(pin, _)| *pin))
        .net(net)
        .related_parts(behind.iter().map(|(_, cap)| *cap).chain([part]))
        .message(format!(
            "the track of {} reaches {} before {} decoupling capacitor: {}",
            b.net(net).name,
            b.part(part).designator,
            if behind.len() == 1 { "its" } else { "each" },
            and_list(&said),
        ))
        .fact(
            "order",
            "along the tracks",
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fix("run the supply to the pad of the capacitor first and from there to the pin")
        .build()
}

/// The track between the ground pads of a capacitor and the nearest ground pour, nm; `None` where no copper leads
/// to one
fn ground_track(cx: &Ctx, board: &BoardCopper, places: &Places, cap: PartId) -> Option<f64> {
    let b = cx.board();
    b.part(cap)
        .pins
        .iter()
        .filter(|pin| b.pin(**pin).net.is_some_and(|n| cx.power().is_ground(n)))
        .flat_map(|pin| places.pads(cx, cap, *pin))
        .filter_map(|pad| board.track_to(pad, |node| matches!(node, Node::Pour(_))))
        .map(|reach| reach.track)
        .min_by(f64::total_cmp)
}

/// The capacitors with a long track to the ground pour, as one candidate for the board
fn ground_finding(
    cx: &Ctx,
    board: &BoardCopper,
    places: &Places,
    caps: &BTreeSet<PartId>,
) -> Option<Finding> {
    let b = cx.board();
    let max = cx.param(&META, "ground_via") * NM_PER_MM;
    let mut long: Vec<(PartId, f64)> = caps
        .iter()
        .filter_map(|cap| Some((*cap, ground_track(cx, board, places, *cap)?)))
        .filter(|(_, track)| *track > max)
        .collect();
    if long.is_empty() {
        return None;
    }
    long.sort_by(|a, c| natural_cmp(&b.part(a.0).designator, &b.part(c.0).designator));
    let said: Vec<String> = long
        .iter()
        .map(|(cap, track)| format!("{} {}", b.part(*cap).designator, shown(cx, *track)))
        .collect();
    Some(
        cx.finding(&META)
            .candidate()
            .parts(long.iter().map(|(cap, _)| *cap))
            .message(format!(
                "decoupling capacitors with a long track from the ground pad to the ground pour or the via to it: {}",
                and_list(&said)
            ))
            .fact(
                "ground_via",
                format!("at most {}", shown(cx, max)),
                cx.param_source(&META, "ground_via"),
            )
            .fact(
                "track",
                "from the edge of the pad",
                Provenance::Board {
                    file: board.layout().file.clone(),
                },
            )
            .fix("put a via to ground beside the ground pad of each of them")
            .build(),
    )
}

/// The supply pins of a part farther than `max` nm from every capacitor that can serve them, the farthest first
/// By the straight line first, then by the track, where the board file has the tracks.
fn far_pins(
    cx: &Ctx,
    board: Option<&BoardCopper>,
    places: &Places,
    served: &Served,
    max: f64,
) -> Vec<Far> {
    let (load, caps) = (served.load, &served.caps);
    let mut out: Vec<Far> = load
        .pins
        .iter()
        .filter_map(|pin| {
            places
                .pads(cx, load.part, *pin)
                .into_iter()
                .flat_map(|pad| caps.iter().map(move |(cap, c)| (*cap, places.gap(pad, *c))))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(cap, gap)| Far {
                    pin: *pin,
                    cap,
                    gap,
                    by_track: false,
                })
        })
        .filter_map(|near| {
            if near.gap > max {
                return Some(near);
            }
            let own = places.pads(cx, load.part, near.pin);
            by_track(board?, places.layout, near.pin, &own, caps).filter(|far| far.gap > max)
        })
        .collect();
    let b = cx.board();
    out.sort_by(|a, c| {
        c.gap
            .total_cmp(&a.gap)
            .then_with(|| natural_cmp(&b.pin(a.pin).number, &b.pin(c.pin).number))
    });
    out
}

fn finding(cx: &Ctx, layout: &Layout, net: NetId, part: PartId, far: &[Far], max: f64) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let said: Vec<String> = far
        .iter()
        .map(|f| {
            if f.by_track {
                format!(
                    "{} is {} of track from {}",
                    b.pin_name(f.pin),
                    shown(cx, f.gap),
                    b.part(f.cap).designator
                )
            } else {
                format!(
                    "{} is {} from {}",
                    b.pin_name(f.pin),
                    u.len(f.gap.round() as i64),
                    b.part(f.cap).designator
                )
            }
        })
        .collect();
    let nearest = if far.len() == 1 {
        "the nearest capacitor"
    } else {
        "the nearest capacitor of each"
    };
    cx.finding(&META)
        .part(part)
        .net(net)
        .related_pins(far.iter().map(|f| f.pin))
        .related_parts(far.iter().map(|f| f.cap))
        .message(format!(
            "no decoupling capacitor on {} close to {}: {}, {nearest}",
            b.net(net).name,
            b.part(part).designator,
            and_list(&said),
        ))
        .fact(
            "distance",
            format!("at most {}", u.len(max.round() as i64)),
            cx.param_source(&META, "distance"),
        )
        .fact(
            "positions",
            if far.iter().any(|f| f.by_track) {
                "pad edge to pad edge, along the track where it says so"
            } else {
                "pad edge to pad edge"
            },
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fix(
            "move a small capacitor of the rail next to the pin, on the same side of the board, with a short via to \
             ground",
        )
        .build()
}

impl Check for Lay17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On the rails with enough capacitors for every part ([`decoupled`]; the others are DEC-7's), each supply pin
    /// whose nearest capacitor is farther than `distance`, in a straight line or along the track. Connectors are left
    /// out: the load is on the other board. So are the pins of a converter that LAY-31 judges ([`judged_pins`]). Where
    /// the file has the tracks, also the pins that the supply reaches before their capacitor, and as one candidate the
    /// near capacitors with a long track to ground.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let max = cx.param(&META, "distance") * NM_PER_MM;
        let board = copper(cx, layout);
        let places = Places::of(layout);
        let mut caps: BTreeSet<PartId> = BTreeSet::new();
        let mut out = Vec::new();
        for net in cx.power().rails.keys() {
            for load in decoupled(cx, *net) {
                if cx.classes().get(load.part).is_connector() {
                    continue;
                }
                let served = Served {
                    net: *net,
                    load: &load,
                    caps: places.of_caps(cx, *net, &load.caps),
                };
                let far = far_pins(cx, board, &places, &served, max);
                if !far.is_empty() {
                    let others = judged_pins(cx, load.part);
                    let own = far.iter().filter(|f| !others.contains(&f.pin));
                    let own: Vec<Far> = own.copied().collect();
                    if !own.is_empty() {
                        out.push(finding(cx, layout, *net, load.part, &own, max));
                    }
                }
                let Some(board) = board else {
                    continue;
                };
                let mut behind = behind_pins(cx, board, &places, &served, max);
                // A capacitor with a long way to the pin is said already
                behind.retain(|(pin, _)| !far.iter().any(|f| f.pin == *pin));
                if !behind.is_empty() {
                    out.push(behind_finding(cx, layout, *net, load.part, &behind));
                }
                caps.extend(load.caps.iter().copied());
            }
        }
        out.extend(board.and_then(|board| ground_finding(cx, board, &places, &caps)));
        out
    }
}

inventory::submit!(Registered(&Lay17));

#[cfg(test)]
mod tests {
    use crate::testing::{design, fingerprints, fingerprints_with};
    use crate::{Check, Finding, RunOptions, run_with};

    const SCHEMATIC: &str = "lay-17_far_capacitor";

    // U1: C1 at pin 1, C2 20 mm away from pin 5. U2: C3 at its pin (right). U3: C4 at its pin on the bottom side
    // (right). U4 and U5 on /+5V with one capacitor for both, far away: DEC-7's.
    #[test]
    fn capacitor_away_from_its_pin() {
        let found = fingerprints(&super::Lay17, SCHEMATIC);
        assert_eq!(found, ["LAY-17:net /+3V3|part U1"], "{found:?}");
    }

    // U1: C1 is 3 mm away and more than 30 mm along the track. U3: the supply comes to its pin first and C3 hangs
    // behind it. C4: 6 mm of track to the via to ground. Right: U2 with C2 between the via and the pin, and U5 with C5
    // under it on the bottom.
    #[test]
    fn the_way_of_the_tracks() {
        let found = fingerprints(&super::Lay17, "lay-17_tracks");
        assert_eq!(
            found,
            [
                "LAY-17:net /+3V3|part U1",
                "LAY-17:net /+3V3|pin U3.1",
                "LAY-17:part C4"
            ],
            "{found:?}"
        );
    }

    // Without LAY-31: U2, U4 and U8 have their input capacitor 10 mm away or more, and U9 has none near PVIN. Right: U3
    // with it on the bottom, 5.7 mm of track from the pin: the thickness of the board is no track.
    #[test]
    fn a_capacitor_on_the_other_side() {
        let found = fingerprints(&super::Lay17, "lay-31_hot_loops");
        assert_eq!(
            found,
            [
                "LAY-17:net /+12V_2|part U2",
                "LAY-17:net /+12V_4|part U4",
                "LAY-17:net /+12V_8|part U8",
                "LAY-17:net /+12V_9|part U9"
            ],
            "{found:?}"
        );
    }

    /// What LAY-17 finds on the converters in a run with LAY-31
    fn beside_lay_31(opts: &RunOptions) -> Vec<Finding> {
        let checks: [&'static dyn Check; 2] = [&super::Lay17, &crate::lay::lay_31::Lay31];
        let report = run_with(&checks, &design("lay-31_hot_loops"), opts).unwrap();
        let mut found = report.findings;
        found.retain(|f| f.check == "LAY-17");
        found
    }

    #[test]
    fn leaves_the_hot_loop_to_lay_31() {
        let found = beside_lay_31(&RunOptions::default());
        assert!(found.is_empty(), "{found:?}");
        // Turned off or not selected, LAY-31 says nothing of them
        let mut off = RunOptions::default();
        off.config.disabled.insert("LAY-31".to_owned());
        assert_eq!(beside_lay_31(&off).len(), 4);
        let only = RunOptions {
            only: vec!["LAY-17".to_owned()],
            ..RunOptions::default()
        };
        assert_eq!(beside_lay_31(&only).len(), 4);
    }

    // C91 is 1 mm from AVIN of U9, which is no pin of the loop; PVIN is
    #[test]
    fn keeps_the_other_pins_of_a_converter() {
        let mut opts = RunOptions::default();
        opts.config.set("LAY-17.distance", 0.5).unwrap();
        let found = beside_lay_31(&opts);
        let of_u9 = found
            .iter()
            .find(|f| f.fingerprint_names().ends_with("part U9"))
            .map_or("", |f| f.message.as_str());
        assert!(of_u9.contains("U9.1") && !of_u9.contains("U9.5"), "{of_u9}");
    }

    #[test]
    fn quiet_with_a_longer_distance() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("LAY-17.distance", 30.0).unwrap();
        let found = fingerprints_with(&super::Lay17, SCHEMATIC, &opts);
        assert!(found.is_empty(), "{found:?}");
    }
}
