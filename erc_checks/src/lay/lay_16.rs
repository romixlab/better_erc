//! `LAY-16` Trace width below the current it carries

use super::NM_PER_MM;
use super::lay_16_flow::{Network, carry};
use crate::finding::FindingBuilder;
use crate::losses::{Stated, about, assumed, net_current, series_current};
use crate::meta::*;
use crate::text::{and_list, designators, first_of};
use crate::{Ctx, Finding};
use erc_analysis::board::graph::{BoardCopper, NetCopper, Node, Run};
use erc_analysis::board::neck::Neck;
use erc_analysis::feed::{MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::layout::{BoardData, Layer, LayerRole, Layout, Track, Via};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;
use std::f64::consts::PI;

pub struct Lay16;

static META: CheckMeta = CheckMeta {
    id: "LAY-16",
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
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "rise",
            default: 20.0,
            unit: "°C",
            doc: "how much warmer than the board a track may get",
            choices: &[],
        },
        Param {
            name: "copper",
            default: 35.0,
            unit: "µm",
            doc: "the thickness of the copper on layers whose thickness the board file does not state",
            choices: &[],
        },
        Param {
            name: "neck",
            default: 2.0,
            unit: "mm",
            doc: "a narrow stretch shorter than this is not judged: the wider copper at its ends cools it",
            choices: &[],
        },
        Param {
            name: "plating",
            default: 20.0,
            unit: "µm",
            doc: "the thickness of the copper in the hole of a via",
            choices: &[],
        },
    ],
};

/// The curve of the IPC-2221 charts, I = k · ΔT^0.44 · A^0.725, with I in A, ΔT in °C and A in square mils
const OUTER_K: f64 = 0.048;
const INNER_K: f64 = 0.024;
const RISE_EXPONENT: f64 = 0.44;
const AREA_EXPONENT: f64 = 0.725;
const NM_PER_MIL: f64 = 25_400.0;
const NM_PER_UM: f64 = 1_000.0;

/// How many tracks and loads a message names before it counts the rest
const NAMED_MAX: usize = 3;

/// What a track may carry
struct Limits<'c, 'l> {
    copper: &'c BoardCopper<'l>,
    /// °C
    rise: f64,
    /// Of layers that state none, nm
    thickness: f64,
    /// Of the copper in a via, nm
    plating: f64,
}

impl Limits<'_, '_> {
    fn factor(&self, layer: LayerRole) -> f64 {
        let k = if layer.side().is_some() {
            OUTER_K
        } else {
            INNER_K
        };
        k * self.rise.powf(RISE_EXPONENT)
    }

    /// The current of copper this wide on a layer, A
    fn of_width(&self, layer: LayerRole, width: f64) -> f64 {
        let area = width * self.thickness(layer) / (NM_PER_MIL * NM_PER_MIL);
        self.factor(layer) * area.powf(AREA_EXPONENT)
    }

    /// The current that the barrel of a via carries from one layer to another, A: its ring of copper as a conductor
    /// inside the board. One filled through may be full of copper, and one without a drill is not stated: no limit.
    fn barrel(&self, via: &Via) -> f64 {
        if via.drill <= 0 || via.cover.filled == Some(true) {
            return f64::INFINITY;
        }
        let ring = PI * self.plating * (via.drill as f64 + self.plating);
        let area = ring / (NM_PER_MIL * NM_PER_MIL);
        INNER_K * self.rise.powf(RISE_EXPONENT) * area.powf(AREA_EXPONENT)
    }

    /// The thickness of a layer's copper, nm
    fn thickness(&self, layer: LayerRole) -> f64 {
        let stated = self.copper.thickness(layer);
        stated.map_or(self.thickness, |nm| nm as f64)
    }

    /// The current at which a track is `rise` warmer than the board, A
    fn amperes(&self, track: &Track) -> f64 {
        self.of_width(track.layer.role, track.width as f64)
    }

    /// The width that carries a current on a layer, nm
    fn width(&self, layer: LayerRole, amperes: f64) -> f64 {
        let area = (amperes / self.factor(layer)).powf(1.0 / AREA_EXPONENT);
        area * NM_PER_MIL * NM_PER_MIL / self.thickness(layer)
    }
}

/// The part that brings a net its current. `None` when there are several or none can be told.
fn supply(cx: &Ctx, net: NetId) -> Option<PartId> {
    let only = |parts: BTreeSet<PartId>| match parts.len() {
        1 => parts.first().copied(),
        _ => None,
    };
    let mut makers = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| c.output == Some(net));
    if let Some(maker) = makers.next() {
        if makers.next().is_some() {
            return None;
        }
        let Some(node) = maker.switch_node else {
            return Some(maker.part);
        };
        let coils = cx.conduction().edges_at(net).filter(|e| e.far(net) == node);
        return only(coils.map(|e| e.part).collect());
    }
    let fed: BTreeSet<PartId> = cx
        .feeds()
        .links_at(net)
        .map(|l| l.part)
        .filter(|p| series_current(cx, *p).is_some_and(|s| s.to == net))
        .collect();
    if !fed.is_empty() {
        return only(fed);
    }
    // What makes a supply on the board feeds the connectors beside it
    let sources = cx.feeds().sources_on(net);
    let on_board: BTreeSet<PartId> = sources
        .iter()
        .filter(|s| s.kind != SourceKind::Connector)
        .map(|s| s.part)
        .collect();
    if !on_board.is_empty() {
        return only(on_board);
    }
    only(sources.iter().map(|s| s.part).collect())
}

/// Whether a pin surely takes next to none of a supply's current: a capacitor, a clamp, a divider, a signal of an IC
fn takes_none(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if class.is_ic() || class.is_transistor() {
        return cx.pins().what(pin).is_some_and(|what| {
            !matches!(
                what,
                PinUse::Supply
                    | PinUse::Ground
                    | PinUse::PowerOutput
                    | PinUse::SwitchNode
                    | PinUse::Drain
                    | PinUse::Source
                    | PinUse::Collector
                    | PinUse::Emitter
                    | PinUse::Channel
            )
        });
    }
    match class {
        PartClass::Capacitor { .. } | PartClass::TestPoint | PartClass::Crystal => true,
        PartClass::Resistor => {
            let ohms = cx.values().get(part).value;
            ohms.is_some_and(|ohms| ohms > MAX_FEED_OHMS)
        }
        PartClass::Diode { kind } => matches!(
            kind,
            Some(DiodeKind::Zener | DiodeKind::Tvs { .. } | DiodeKind::Led)
        ),
        _ => false,
    }
}

/// The two sides of a net whose current is stated
struct Sides {
    from: PartId,
    sources: BTreeSet<usize>,
    /// The pins that may take the current, with the nodes of their pads
    loads: Vec<(PinId, Vec<usize>)>,
}

/// `None` where the supply is not clear, or part of the net is not routed yet
fn sides(cx: &Ctx, net: NetId, copper: &NetCopper) -> Option<Sides> {
    let b = cx.board();
    let from = supply(cx, net)?;
    let mut sources = Vec::new();
    let mut loads = Vec::new();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        if !cx.fitted(part) || takes_none(cx, pin) {
            continue;
        }
        let nodes = copper.of_pin(cx.board(), pin);
        if nodes.is_empty() {
            return None;
        }
        if part == from {
            sources.extend(nodes);
        } else {
            loads.push((pin, nodes));
        }
    }
    let reached = copper.reached(&sources);
    let routed = loads
        .iter()
        .all(|(_, nodes)| nodes.iter().any(|n| reached.contains(n)));
    (!sources.is_empty() && !loads.is_empty() && routed).then(|| Sides {
        from,
        sources: sources.into_iter().collect(),
        loads,
    })
}

fn judge(cx: &Ctx, layout: &Layout, limits: &Limits, net: NetId) -> Option<Finding> {
    let stated = net_current(cx, net)?;
    if cx.power().is_ground(net) {
        return None;
    }
    let of_net = limits.copper.net(net)?;
    let sides = sides(cx, net, of_net)?;
    let sinks: BTreeSet<usize> = sides.loads.iter().flat_map(|(_, n)| n).copied().collect();
    let network = Network {
        board: limits.copper,
        copper: of_net,
        from: &sides.sources,
        to: &sinks,
        needed: stated.amperes,
        neck: cx.param(&META, "neck") * NM_PER_MM,
    };
    let barrel = |via: &Via| limits.barrel(via);
    let Some(cut) = carry(&network, &|run: &Run| limits.amperes(run.track), &barrel) else {
        return narrow_pour(cx, layout, limits, &network, net, &stated, &sides);
    };
    let mut narrow: Vec<usize> = cut.links;
    narrow.sort_by_key(|i| of_net.links[*i].run.map_or(0, |r| r.track.width));
    let behind = sides
        .loads
        .iter()
        .filter(|(_, nodes)| !nodes.iter().any(|n| cut.near.contains(n)))
        .map(|(pin, _)| cx.board().pin(*pin).part);
    let behind: BTreeSet<PartId> = behind.collect();
    Some(finding(
        cx,
        layout,
        limits,
        &Narrow {
            net,
            stated,
            from: sides.from,
            behind,
            carries: cut.amperes,
            copper: of_net,
            links: narrow,
            vias: cut.vias,
        },
    ))
}

/// The worst narrow place in a pour that the whole current passes
fn narrow_pour<'l>(
    cx: &Ctx,
    layout: &Layout,
    limits: &Limits<'_, 'l>,
    network: &Network<'_, 'l>,
    net: NetId,
    stated: &Stated,
    sides: &Sides,
) -> Option<Finding> {
    let (board, copper) = (limits.copper, network.copper);
    let mut worst: Option<(f64, Neck)> = None;
    for (node, what) in copper.nodes.iter().enumerate() {
        let Node::Pour(pour) = *what else {
            continue;
        };
        if !board.pours[pour].filled {
            continue;
        }
        let Some(through) = board.through_pour(copper, node, network.from, network.to) else {
            continue;
        };
        let needed = limits.width(board.pours[pour].layer.role, network.needed);
        let Some(neck) = board.neck(copper, node, &through, needed, network.neck) else {
            continue;
        };
        let ways = neck.ways.iter();
        let carries: f64 = ways.map(|(w, _)| limits.of_width(neck.layer, *w)).sum();
        if carries < network.needed && worst.as_ref().is_none_or(|(least, _)| carries < *least) {
            worst = Some((carries, neck));
        }
    }
    let (carries, neck) = worst?;
    let (b, u) = (cx.board(), cx.units());
    let layer = layout.copper().into_iter().find(|l| l.role == neck.layer)?;
    let len = |nm: f64| u.len((nm / 1e5).round() as i64 * 100_000);
    let places = neck.ways.iter().map(|(width, at)| {
        let place = u.xy(at.x, at.y);
        format!("about {} at {place}", len(*width))
    });
    let places = first_of(&places.collect::<Vec<_>>(), NAMED_MAX);
    let behind: BTreeSet<PartId> = sides.loads.iter().map(|(p, _)| b.pin(*p).part).collect();
    let loads: Vec<String> = behind.iter().map(|p| designators(cx, [*p])).collect();
    let (name, from) = (&b.net(net).name, &b.part(sides.from).designator);
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    let f = cx
        .finding(&META)
        .net(net)
        .related_parts([sides.from])
        .related_parts(behind.iter().copied())
        .message(format!(
            "{name} carries up to {}, but between {from} and {} its pour on {layer} narrows to {places}, which carries only {} when {} °C warmer than the board",
            format_si(stated.amperes, Unit::Ampere),
            first_of(&loads, NAMED_MAX),
            about(carries, Unit::Ampere),
            limits.rise,
        ))
        .fact("pour width", places, source);
    let f = limits
        .state(cx, f, Some(&layer), false)
        .input("carries", format!("{carries:.1}"));
    let needed = limits.width(neck.layer, network.needed);
    Some(
        stated
            .state(cx, f)
            .fix(format!(
                "make the pour {} wide there, or add copper on another layer with vias on both sides of the place",
                len(needed)
            ))
            .build(),
    )
}

/// The tracks that are together too narrow for the current of a net
struct Narrow<'c, 'l> {
    net: NetId,
    stated: Stated,
    from: PartId,
    behind: BTreeSet<PartId>,
    /// What they carry, A
    carries: f64,
    copper: &'c NetCopper<'l>,
    links: Vec<usize>,
    /// By index in the layout
    vias: BTreeSet<usize>,
}

fn finding(cx: &Ctx, layout: &Layout, limits: &Limits, narrow: &Narrow) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let len = |nm: f64| u.len((nm / 1e4).round() as i64 * 10_000);
    let runs: Vec<(&Track, String)> = narrow
        .links
        .iter()
        .filter_map(|i| {
            let link = &narrow.copper.links[*i];
            let track = link.run?.track;
            let at = link.middle();
            let text = format!(
                "{} wide on {} at {}",
                u.len(track.width),
                track.layer,
                u.xy(at.x, at.y)
            );
            Some((track, text))
        })
        .collect();
    let tracks: Vec<&str> = runs.iter().map(|(_, text)| text.as_str()).collect();
    let vias: Vec<&Via> = narrow.vias.iter().map(|i| &layout.vias[*i]).collect();
    let holes: Vec<String> = vias
        .iter()
        .map(|v| format!("{} at {}", u.len(v.drill), u.xy(v.at.x, v.at.y)))
        .collect();
    let mut what = Vec::new();
    match tracks.len() {
        0 => {}
        1 => what.push(format!("a track {}", tracks[0])),
        _ => what.push(format!("tracks {}", first_of(&tracks, NAMED_MAX))),
    }
    match holes.len() {
        0 => {}
        1 => what.push(format!("a via with a hole of {}", holes[0])),
        n => what.push(format!(
            "{n} vias with holes of {}",
            first_of(&holes, NAMED_MAX)
        )),
    }
    let carry = if runs.len() + vias.len() == 1 {
        "carries"
    } else {
        "together carry"
    };
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    let name = &b.net(narrow.net).name;
    let loads: Vec<String> = narrow
        .behind
        .iter()
        .map(|p| designators(cx, [*p]))
        .collect();
    let mut f = cx
        .finding(&META)
        .net(narrow.net)
        .related_parts([narrow.from])
        .related_parts(narrow.behind.iter().copied())
        .message(format!(
            "{name} carries up to {}, but between {} and {} it runs through {}, which {carry} only {} when {} °C warmer than the board",
            format_si(narrow.stated.amperes, Unit::Ampere),
            b.part(narrow.from).designator,
            first_of(&loads, NAMED_MAX),
            and_list(&what),
            about(narrow.carries, Unit::Ampere),
            limits.rise,
        ));
    let mut fixes = Vec::new();
    let layer = runs.first().map(|(t, _)| t.layer.clone());
    if let Some(layer) = &layer {
        let needed = limits.width(layer.role, narrow.stated.amperes);
        f = f.fact("track widths", first_of(&tracks, NAMED_MAX), source.clone());
        fixes.push(format!(
            "a pour, or a track {} wide on {layer}, along the whole way",
            len(needed)
        ));
    }
    if let Some(via) = vias.iter().min_by_key(|v| v.drill) {
        let count = (narrow.stated.amperes / limits.barrel(via)).ceil();
        f = f.fact("via holes", first_of(&holes, NAMED_MAX), source);
        fixes.push(format!(
            "{count} vias with a hole of {} side by side where the current changes layers",
            u.len(via.drill)
        ));
    }
    let f = limits
        .state(cx, f, layer.as_ref(), !vias.is_empty())
        .input("carries", format!("{:.2}", narrow.carries));
    narrow.stated.state(cx, f).fix(fixes.join("; ")).build()
}

impl Limits<'_, '_> {
    /// Adds what the currents were worked out from: for copper on a layer, and for vias
    fn state<'f, 'a>(
        &self,
        cx: &Ctx,
        mut f: FindingBuilder<'f, 'a>,
        layer: Option<&Layer>,
        vias: bool,
    ) -> FindingBuilder<'f, 'a> {
        let um = |nm: f64| format!("{} µm", nm / NM_PER_UM);
        if let Some(layer) = layer {
            let thickness = if self.copper.thickness(layer.role).is_some() {
                Provenance::Board {
                    file: self.copper.layout().file.clone(),
                }
            } else {
                assumed(cx, &META, "copper")
            };
            let name = format!("{layer} copper thickness");
            f = f.fact(name, um(self.thickness(layer.role)), thickness);
        }
        if vias {
            let source = assumed(cx, &META, "plating");
            f = f.fact("copper in the holes", um(self.plating), source);
        }
        f.fact(
            "temperature rise",
            format!("{} °C", self.rise),
            cx.param_source(&META, "rise"),
        )
        .fact(
            "current of the copper",
            "I = k · ΔT^0.44 · A^0.725",
            Provenance::Derived {
                rule: "the formula of the IPC-2221 charts".to_owned(),
            },
        )
    }
}

impl Check for Lay16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets with a stated current of their own and one supply on them: the most that the copper between the pads
    /// of the supply and those of all loads together can carry. A via limits what changes layers in it. A zone fill
    /// limits what has no other way than through it. Pads limit nothing, nor does a narrow stretch shorter than
    /// `neck`. A net with a load that no copper reaches yet is not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let (Some(layout), Some(copper)) = (cx.board().layout.as_ref(), cx.copper()) else {
            return Vec::new();
        };
        // Notes the zones whose fill is missing or stale
        cx.pours();
        let limits = Limits {
            copper,
            rise: cx.param(&META, "rise"),
            thickness: cx.param(&META, "copper") * NM_PER_UM,
            plating: cx.param(&META, "plating") * NM_PER_UM,
        };
        if limits.rise <= 0.0 || limits.thickness <= 0.0 || limits.plating <= 0.0 {
            return Vec::new();
        }
        (0..cx.board().nets.len())
            .map(NetId::from_index)
            .filter_map(|net| judge(cx, layout, &limits, net))
            .collect()
    }
}

inventory::submit!(Registered(&Lay16));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_project};

    const SCHEMATIC: &str = "lay-16_narrow_supply_tracks";

    // Nets of 2 A from a connector to an IC. /+5V_A over 0.25 mm all the way, /+5V_F over two tracks of 0.15 mm side by
    // side. Right: /+5V_B over 1.5 mm with a thin branch to a capacitor, /+5V_C over a pour, /+5V_D with a neck of 1 mm at the
    // pad, /+5V_E not routed, /+5V_G over 0.25 mm with no current stated
    #[test]
    fn tracks_too_narrow_for_their_current() {
        let found = fingerprints_with(&super::Lay16, SCHEMATIC, &with_project(SCHEMATIC));
        assert_eq!(
            found,
            ["LAY-16:net /+5V_A", "LAY-16:net /+5V_F"],
            "{found:?}"
        );
    }

    #[test]
    fn a_long_neck_counts() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set("LAY-16.neck", 0.5).unwrap();
        let found = fingerprints_with(&super::Lay16, SCHEMATIC, &opts);
        assert_eq!(
            found,
            [
                "LAY-16:net /+5V_A",
                "LAY-16:net /+5V_D",
                "LAY-16:net /+5V_F"
            ],
            "{found:?}"
        );
    }

    // Nets of 3 A. /+5V_A changes layers through one via of 0.3 mm, /+5V_C passes a waist of 0.5 mm by 8 mm in its pour.
    // Right: /+5V_B with four vias, /+5V_D with a waist 1 mm long, and /+5V_F with a via to a capacitor only. Not
    // judged: /+5V_E, whose pour on the other side shares the current.
    #[test]
    fn vias_and_pours_too_narrow() {
        const SHEET: &str = "lay-16_vias_and_pours";
        let found = fingerprints_with(&super::Lay16, SHEET, &with_project(SHEET));
        assert_eq!(found, ["LAY-16:net /+5V_A", "LAY-16:net /+5V_C"]);
        let mut opts = with_project(SHEET);
        opts.config.set("LAY-16.plating", 80.0).unwrap();
        let found = fingerprints_with(&super::Lay16, SHEET, &opts);
        assert_eq!(found, ["LAY-16:net /+5V_C"], "thicker copper in the via");
    }
}
