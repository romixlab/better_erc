//! `LAY-14` Creepage or clearance too small across high voltage: the surface between the two sides of an isolation
//! barrier here, the inside of the board in [`inside`], and nets by the voltage between them in [`volts`]

mod inside;
mod volts;

use super::{NM_PER_MM, side_name};
use crate::gnd::isolation::{Isolation, is_circuit_ground};
use crate::meta::*;
use crate::text::{and_list, first_of};
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::board::copper::{Area, Copper, Near, bbox, measured_copper, nearest};
use erc_analysis::board::surface::{End, Round, Surface};
use erc_analysis::conduction::Element;
use erc_model::layout::{
    BoardData, Depth, FootprintId, LayerKind, LayerRole, Layout, PadId, Pt, Side,
};
use erc_model::{NetId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay14;

static META: CheckMeta = CheckMeta {
    id: "LAY-14",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
        Need::Board(BoardData::Fills),
        Need::Board(BoardData::Outline),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: DISTANCE,
            default: 8.0,
            unit: "mm",
            doc: "the distance the standard of the application asks for along the surface between the two sides of an \
                  isolation barrier, for its voltage, insulation, pollution degree and material group; the surface is \
                  judged only when it is set",
            choices: &[],
        },
        Param {
            name: SLOT,
            default: 1.0,
            unit: "mm",
            doc: "the width from which a slot makes the way along the surface longer, by the pollution degree: 0.25 at \
                  1, 1 at 2, 1.5 at 3; at most a third of a `distance` below 3",
            choices: &[],
        },
        Param {
            name: INSIDE,
            default: 0.4,
            unit: "mm",
            doc: "the distance between the two sides of an isolation barrier inside the board, on one inner layer and \
                  from layer to layer; candidates with the default, errors when it is set",
            choices: &[],
        },
        Param {
            name: FROM_VOLTS,
            default: 30.0,
            unit: "V",
            doc: "two nets are held to the distances of IPC-2221 when more than this lies between them",
            choices: &[],
        },
        Param {
            name: FACTOR,
            default: 1.0,
            unit: "",
            doc: "the distances of IPC-2221 are multiplied by this",
            choices: &[],
        },
        Param {
            name: COATING,
            default: 0.0,
            unit: "",
            doc: "whether the assembled board gets a conformal coating, which allows shorter distances between pads",
            choices: &["none", "conformal"],
        },
    ],
};

const DISTANCE: &str = "distance";
const SLOT: &str = "slot";
const INSIDE: &str = "inner_distance";
const FROM_VOLTS: &str = "from_volts";
const FACTOR: &str = "factor";
const COATING: &str = "coating";

/// The project-file key of the distance along the surface
const DISTANCE_KEY: &str = "LAY-14.distance";

/// A way round a cutout is measured along short straight pieces: this share shorter than the distance counts as equal
const ROUND_SHARE: f64 = 0.01;

/// A slot counts from a third of the required distance where that is less than this, mm (IEC 62368-1, Table O.1)
const THIRD_BELOW_MM: f64 = 3.0;

/// How many pairs of nets a note lists
const PAIRS_MAX: usize = 6;

/// The rounding of two rotated positions, nm
const ROUNDING_NM: f64 = 1_000.0;

/// What a piece of copper is, for the message
#[derive(Clone, Copy)]
enum Body {
    Track,
    Via,
    Pad(PadId),
    /// The fill of a zone
    Fill,
    /// The outline of a zone without a fill, or with one older than the copper around it
    Outline,
}

/// The shape of an item
enum Extent<'c> {
    Pieces(Vec<Copper>),
    Area(&'c Area),
}

impl Extent<'_> {
    fn bbox(&self) -> Option<Rect> {
        match self {
            Extent::Pieces(copper) => bbox(copper),
            Extent::Area(area) => Some(area.bbox()),
        }
    }

    /// Where two items come closest, when that may be within `within` nm; of two areas, among the places that are
    /// `clear`
    fn nearest(&self, other: &Extent, within: f64, clear: &dyn Fn(&Near) -> bool) -> Option<Near> {
        match (self, other) {
            (Extent::Pieces(a), Extent::Pieces(b)) => nearest(a, b),
            (Extent::Area(a), Extent::Area(b)) => a.nearest_area(b, within, clear),
            (Extent::Pieces(a), Extent::Area(b)) => b.nearest_of(a, within),
            (Extent::Area(a), Extent::Pieces(b)) => a.nearest_of(b, within),
        }
    }

    /// How far a place is from the item, when that is within `within` nm, and the point of the item that is nearest
    fn reach(&self, place: Pt, within: f64) -> Option<(f64, Pt)> {
        let place = Copper::point(place);
        match self {
            Extent::Pieces(copper) => nearest(copper, &[place]).map(|n| (n.gap, n.from)),
            Extent::Area(area) => area.nearest(&place, within).map(|n| (n.gap, n.to)),
        }
    }
}

/// A piece of copper on one layer
struct Item<'c> {
    net: NetId,
    /// Its side of a barrier
    domain: NetId,
    body: Body,
    extent: Extent<'c>,
    bbox: Rect,
}

/// The two domains of a barrier, the lower first
type Barrier = (NetId, NetId);

/// Two items on opposite sides of a barrier, where they come closest
struct Place {
    side: Side,
    near: Near,
    /// The way goes round a cutout
    round: bool,
    items: [(NetId, Body); 2],
}

/// What stands too close on a board
#[derive(Default)]
struct Found {
    /// By barrier and footprint: the pads of one part on both sides
    parts: BTreeMap<(Barrier, FootprintId), Place>,
    /// The rest of the copper, two pieces at a time
    copper: Vec<(Barrier, Place)>,
    /// By barrier: the nets of zones that count by their outline, where that comes too close
    zones: BTreeMap<Barrier, BTreeSet<NetId>>,
    /// The nets between which too many holes and cutouts lie to find the way round them
    unknown: BTreeSet<[NetId; 2]>,
}

fn put<K: Ord>(into: &mut BTreeMap<K, Place>, key: K, place: Place) {
    let closer = into
        .get(&key)
        .is_none_or(|known| place.near.gap < known.near.gap);
    if closer {
        into.insert(key, place);
    }
}

/// The domains that a barrier keeps apart from another one
fn split(isolation: &Isolation, domains: &BTreeMap<NetId, NetId>) -> BTreeSet<NetId> {
    let all: BTreeSet<NetId> = domains.values().copied().collect();
    all.iter()
        .copied()
        .filter(|a| all.iter().any(|b| isolation.apart(*a, *b)))
        .collect()
}

/// The domain of each net that is on one side of a barrier: what the isolation analysis says, then the nets behind
/// parts that conduct, as long as all of them lead to one domain
fn domains(cx: &Ctx, isolation: &Isolation) -> BTreeMap<NetId, NetId> {
    let board = cx.board();
    let chassis = |net: NetId| cx.power().is_ground(net) && !is_circuit_ground(cx, net);
    let mut known: BTreeMap<NetId, NetId> = (0..board.nets.len())
        .map(NetId::from_index)
        .filter(|net| !chassis(*net))
        .filter_map(|net| Some((net, isolation.domain(net)?)))
        .collect();
    let mut torn: BTreeSet<NetId> = isolation.crossing().map(|(net, _)| net).collect();
    loop {
        let mut reached: BTreeMap<NetId, BTreeSet<NetId>> = BTreeMap::new();
        for edge in &cx.conduction().edges {
            let apart = matches!(
                edge.element,
                Element::Capacitor(_) | Element::Isolated | Element::Coupled
            );
            if apart || isolation.is_barrier(edge.part) {
                continue;
            }
            for (from, to) in [(edge.a, edge.b), (edge.b, edge.a)] {
                if let Some(domain) = known.get(&from)
                    && !known.contains_key(&to)
                    && !torn.contains(&to)
                    && !chassis(to)
                {
                    reached.entry(to).or_default().insert(*domain);
                }
            }
        }
        if reached.is_empty() {
            return known;
        }
        for (net, domains) in reached {
            match domains.first() {
                Some(domain) if domains.len() == 1 => {
                    known.insert(net, *domain);
                }
                _ => {
                    torn.insert(net);
                }
            }
        }
    }
}

/// The copper on one layer of the nets in `domains`
fn items<'c>(
    cx: &'c Ctx,
    layout: &'c Layout,
    domains: &BTreeMap<NetId, NetId>,
    layer: LayerRole,
) -> Vec<Item<'c>> {
    let board = cx.board();
    let by_name: BTreeMap<&str, NetId> = domains
        .keys()
        .map(|n| (board.net(*n).name.as_str(), *n))
        .collect();
    let tracks = layout
        .tracks
        .iter()
        .filter(|t| t.layer.role == layer)
        .map(|t| (&t.net_name, Body::Track, vec![Copper::track(t)]));
    let vias = layout
        .vias
        .iter()
        .filter(|v| v.on(layer))
        .map(|v| (&v.net_name, Body::Via, vec![Copper::via(v)]));
    let pads = layout
        .pads
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind != "np_thru_hole" && p.on(layer))
        .filter_map(|(i, p)| {
            let body = Body::Pad(PadId::from_index(i));
            Some((&p.net_name, body, measured_copper(p)?))
        });
    let pieces = tracks
        .chain(vias)
        .chain(pads)
        .map(|(net, body, copper)| (net, body, Extent::Pieces(copper)));
    let zones = cx
        .pours()
        .iter()
        .filter(|p| p.layer.role == layer)
        .map(|p| {
            let body = if p.filled { Body::Fill } else { Body::Outline };
            (&p.zone.net_name, body, Extent::Area(&p.area))
        });
    let mut out: Vec<Item> = pieces
        .chain(zones)
        .filter_map(|(name, body, extent)| {
            let net = *by_name.get(name.as_deref()?)?;
            Some(Item {
                net,
                domain: *domains.get(&net)?,
                body,
                bbox: extent.bbox()?,
                extent,
            })
        })
        .collect();
    out.sort_by_key(|i| i.bbox.min.x);
    out
}

/// How a message names a copper layer
fn layer_word(layer: LayerRole) -> String {
    match layer.depth() {
        Some(Depth::TOP) => "the top".to_owned(),
        Some(Depth::BOTTOM) => "the bottom".to_owned(),
        Some(inner) => match inner.inner_number() {
            Some(number) => format!("inner layer {number}"),
            None => "an inner layer".to_owned(),
        },
        None => "the board".to_owned(),
    }
}

/// How the surface is measured, nm
struct Limits {
    required: f64,
    /// The width from which a slot counts
    slot: f64,
}

/// The width from which a slot counts, mm: as set, and no more than a third of a short distance
fn slot_from(slot: f64, distance: f64) -> f64 {
    if distance < THIRD_BELOW_MM {
        slot.min(distance / 3.0)
    } else {
        slot
    }
}

/// How close two items come over the surface
enum Gap {
    /// As far as required, or farther
    Far,
    /// Closer than required, and whether the way goes round a cutout
    Close(Near, bool),
    Unknown,
}

/// Where two items come closest over the surface
fn apart(surface: &Surface, limits: &Limits, a: &Item, b: &Item) -> Gap {
    let Limits { required, slot } = *limits;
    let clear = |near: &Near| surface.open(near.from, near.to, slot);
    let straight = a.extent.nearest(&b.extent, required, &clear);
    match (straight, &a.extent, &b.extent) {
        // No way is shorter than the straight line
        (Some(near), ..) if near.gap >= required - ROUNDING_NM => return Gap::Far,
        (Some(near), ..) if clear(&near) => return Gap::Close(near, false),
        // Of two areas only the clear places were looked at
        (Some(_), ..) | (None, Extent::Area(_), Extent::Area(_)) => {}
        (None, ..) => return Gap::Far,
    }
    let [from_a, from_b] = [a, b].map(|i| move |p: Pt| i.extent.reach(p, required));
    let ends = [
        End {
            bbox: a.bbox,
            nearest: &from_a,
        },
        End {
            bbox: b.bbox,
            nearest: &from_b,
        },
    ];
    let within = required * (1.0 - ROUND_SHARE);
    let way = match surface.way([&ends[0], &ends[1]], slot, within) {
        Round::Way(way) => way,
        Round::Far => return Gap::Far,
        Round::Unknown => return Gap::Unknown,
    };
    let [Some(from), Some(to)] =
        [way.corners.first(), way.corners.last()].map(Option::<&Pt>::copied)
    else {
        return Gap::Far;
    };
    let near = Near {
        gap: way.length,
        from,
        to,
    };
    Gap::Close(near, true)
}

/// The items on opposite sides of a barrier that come closer than required on one side of the board, round the
/// cutouts between them
fn search(
    layout: &Layout,
    isolation: &Isolation,
    surface: &Surface,
    limits: &Limits,
    (side, items): (Side, &[Item]),
    found: &mut Found,
) {
    let required = limits.required;
    for (i, a) in items.iter().enumerate() {
        for b in &items[i + 1..] {
            if (b.bbox.min.x - a.bbox.max.x) as f64 >= required {
                break;
            }
            if a.bbox.separation(b.bbox) as f64 >= required || !isolation.apart(a.domain, b.domain)
            {
                continue;
            }
            let (near, round) = match apart(surface, limits, a, b) {
                Gap::Close(near, round) => (near, round),
                Gap::Far => continue,
                Gap::Unknown => {
                    found.unknown.insert([a.net.min(b.net), a.net.max(b.net)]);
                    continue;
                }
            };
            let barrier = (a.domain.min(b.domain), a.domain.max(b.domain));
            let place = Place {
                side,
                near,
                round,
                items: [(a.net, a.body), (b.net, b.body)],
            };
            match (a.body, b.body) {
                (Body::Outline, _) | (_, Body::Outline) => {
                    let nets = [a, b]
                        .into_iter()
                        .filter(|i| matches!(i.body, Body::Outline));
                    let zones = found.zones.entry(barrier).or_default();
                    zones.extend(nets.map(|i| i.net));
                }
                (Body::Pad(p), Body::Pad(q))
                    if layout.pad(p).footprint == layout.pad(q).footprint =>
                {
                    let footprint = layout.pad(p).footprint;
                    put(&mut found.parts, (barrier, footprint), place);
                }
                _ => found.copper.push((barrier, place)),
            }
        }
    }
}

/// How a message names a piece of copper: `pad U1.3 of GND`, `a track of /CAN_H`
fn named(cx: &Ctx, layout: &Layout, (net, body): (NetId, Body)) -> String {
    let net = &cx.board().net(net).name;
    match body {
        Body::Track => format!("a track of {net}"),
        Body::Via => format!("a via of {net}"),
        Body::Fill | Body::Outline => format!("the zone of {net}"),
        Body::Pad(p) => {
            let pad = layout.pad(p);
            let reference = &layout.footprint(pad.footprint).reference;
            if pad.number.is_empty() {
                format!("a pad of {reference} on {net}")
            } else {
                format!("pad {reference}.{} on {net}", pad.number)
            }
        }
    }
}

/// The pins of the pads among two pieces of copper
fn pins(cx: &Ctx, layout: &Layout, bodies: [Body; 2]) -> Vec<PinId> {
    let pads = bodies.into_iter().filter_map(|body| match body {
        Body::Pad(p) => Some(layout.pad(p)),
        _ => None,
    });
    pads.filter_map(|p| Some((layout.footprint(p.footprint).part?, p)))
        .flat_map(|(part, p)| cx.board().pins_by_number(part, &p.number))
        .collect()
}

fn finding(
    cx: &Ctx,
    layout: &Layout,
    grounds: [NetId; 2],
    place: &Place,
    own: Option<FootprintId>,
) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let [one, two] = grounds.map(|g| &b.net(g).name);
    let measured = u.len(place.near.gap.max(0.0).round() as i64);
    let required = u.len((cx.param(&META, DISTANCE) * NM_PER_MM).round() as i64);
    let side = side_name(place.side);
    let round = if place.round { " round the cutout" } else { "" };
    let pins = pins(cx, layout, place.items.map(|(_, body)| body));
    let between = format!(
        "{} and {}",
        named(cx, layout, place.items[0]),
        named(cx, layout, place.items[1])
    );
    let part = own.and_then(|f| layout.footprint(f).part);
    let out = match (own, part) {
        (Some(f), Some(part)) => cx
            .finding(&META)
            .part(part)
            .related_nets(grounds)
            .message(format!(
                "the pads of {} between {one} and {two} are {measured} apart{round} on the {side}, and \
                 {required} is required: {between}",
                layout.footprint(f).reference
            ))
            .fix("a package with a wider body, or a slot in the board between its two rows of pads"),
        _ => {
            let middle = place.near.middle();
            cx.finding(&META)
                .nets(grounds)
                .message(format!(
                    "copper on the {one} side and on the {two} side of the barrier is {measured} apart{round} on the \
                     {side}, and {required} is required: {between}, at {}",
                    u.xy(middle.x, middle.y)
                ))
                .fix("keep a strip of the required width free of copper on all layers along the whole barrier")
        }
    };
    out.related_nets(place.items.map(|(net, _)| net))
        .related_parts(pins.iter().map(|p| b.pin(*p).part).collect::<BTreeSet<_>>())
        .related_pins(pins)
        .fact(
            "measured",
            measured,
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact("required", required, cx.param_source(&META, DISTANCE))
        .build()
}

/// The box around the pads of a footprint
fn pads_box(layout: &Layout, footprint: FootprintId) -> Option<Rect> {
    let pads = layout.footprint(footprint).pads.iter();
    pads.map(|id| layout.pad(*id))
        .map(|p| Rect::of(p.at, p.at).grown(p.size.x.max(p.size.y) / 2))
        .reduce(|a, b| a.union(b))
}

/// The closest place of each barrier, leaving out the way into a part that is itself too narrow: what lies between
/// the part's pads and is no closer than they are
fn closest(layout: &Layout, found: &mut Found) -> BTreeMap<Barrier, Place> {
    let narrow: Vec<(Barrier, f64, Rect)> = found
        .parts
        .iter()
        .filter_map(|((barrier, f), own)| Some((*barrier, own.near.gap, pads_box(layout, *f)?)))
        .collect();
    let mut out = BTreeMap::new();
    for (barrier, place) in std::mem::take(&mut found.copper) {
        let middle = place.near.middle();
        let explained = narrow.iter().any(|(of, gap, pads)| {
            *of == barrier && place.near.gap >= gap - ROUNDING_NM && pads.contains(middle)
        });
        if !explained {
            put(&mut out, barrier, place);
        }
    }
    out
}

/// Across each isolation barrier, the closest pads, tracks, vias and zone fills of its two sides on the top and the
/// bottom, where they are closer than `distance`: a finding for each part whose own pads are, and one for the rest of
/// the copper. A zone whose fill is missing or stale is measured by its outline, which says how close its fill may
/// come: a note names it.
fn over_the_surface(
    cx: &Ctx,
    layout: &Layout,
    isolation: &Isolation,
    surface: &Surface,
    domains: &BTreeMap<NetId, NetId>,
) -> Vec<Finding> {
    let required = cx.param(&META, DISTANCE) * NM_PER_MM;
    let limits = Limits {
        required,
        slot: slot_from(cx.param(&META, SLOT), cx.param(&META, DISTANCE)) * NM_PER_MM,
    };
    let mut found = Found::default();
    for side in Side::BOTH {
        let items = items(cx, layout, domains, LayerRole::on(LayerKind::Copper, side));
        search(
            layout,
            isolation,
            surface,
            &limits,
            (side, &items),
            &mut found,
        );
    }
    let grounds = |barrier: Barrier| [barrier.0, barrier.1].map(|d| isolation.ground(cx, d));
    for (barrier, nets) in &found.zones {
        let names: Vec<&str> = nets
            .iter()
            .map(|n| cx.board().net(*n).name.as_str())
            .collect();
        let [one, two] = grounds(*barrier).map(|g| &cx.board().net(g).name);
        cx.note(format!(
            "LAY-14: zones on {} without a current fill have outlines closer than {} to copper across the barrier \
             between {one} and {two}; fill the zones and save the board to have them measured",
            and_list(&names),
            cx.units().len(required.round() as i64)
        ));
    }
    if !found.unknown.is_empty() {
        let name = |net: NetId| cx.board().net(net).name.as_str();
        let pairs: Vec<String> = found
            .unknown
            .iter()
            .map(|[a, b]| format!("{} to {}", name(*a), name(*b)))
            .collect();
        cx.note(format!(
            "LAY-14: the way along the surface is not judged everywhere for {}: too many holes and cutouts lie \
             between their copper",
            first_of(&pairs, PAIRS_MAX)
        ));
    }
    let copper = closest(layout, &mut found);
    let parts = found
        .parts
        .iter()
        .map(|((barrier, f), place)| finding(cx, layout, grounds(*barrier), place, Some(*f)));
    let copper = copper
        .iter()
        .map(|(barrier, place)| finding(cx, layout, grounds(*barrier), place, None));
    parts.chain(copper).collect()
}

impl Check for Lay14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The copper on the two sides of each isolation barrier, over the surface when the project sets `distance` and
    /// inside the board; then the nets with a known voltage between them, and the nets of parts rated for a high one,
    /// against the distances of IPC-2221.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let surface = Surface::of(layout);
        let isolation = Isolation::of(cx);
        let all = domains(cx, &isolation);
        let split = split(&isolation, &all);
        let mut out = Vec::new();
        if !split.is_empty() {
            let mut sides = all.clone();
            sides.retain(|_, domain| split.contains(domain));
            if cx.config().sets(DISTANCE_KEY) {
                out.extend(over_the_surface(cx, layout, &isolation, &surface, &sides));
            } else {
                cx.note(
                    "LAY-14: the surface between the two sides of an isolation barrier is not judged: set `distance` \
                     under `[checks.\"LAY-14\"]` in the project file to what the standard of the application asks for"
                        .to_owned(),
                );
            }
            out.extend(inside::findings(cx, layout, &isolation, &surface, &sides));
        }
        let sides = volts::Sides {
            isolation: &isolation,
            domains: &all,
            split: !split.is_empty(),
        };
        out.extend(volts::findings(cx, layout, &surface, &sides));
        out
    }
}

inventory::submit!(Registered(&Lay14));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    // 6 mm are required. The fill of a zone of /GND comes to 1.4 mm from the track of /LINK, a via of /GND_ISO stands
    // 2 mm from a track of /GND, and C1 across the barrier has its pads 3.4 mm apart. Right: the isolator U1, 7 mm
    // between its rows; C2, 3.4 mm with a slot between its pads; the track of /LINK, 0.5 mm from /GND_ISO and on the
    // same side.
    const SCHEMATIC: &str = "lay-14_barrier_distance";

    #[test]
    fn copper_across_the_barrier() {
        let found = fingerprints(&super::Lay14, SCHEMATIC);
        assert_eq!(
            found,
            ["LAY-14:net /GND|net /GND_ISO", "LAY-14:part C1"],
            "{found:?}"
        );
    }

    #[test]
    fn a_shorter_distance() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-14.distance", "3").unwrap();
        let found = fingerprints_with(&super::Lay14, SCHEMATIC, &opts);
        assert_eq!(found, ["LAY-14:net /GND|net /GND_ISO"], "{found:?}");
        // Closer than the via: only the fill
        opts.config.set_text("LAY-14.distance", "1.5").unwrap();
        let found = fingerprints_with(&super::Lay14, SCHEMATIC, &opts);
        assert_eq!(found, ["LAY-14:net /GND|net /GND_ISO"], "{found:?}");
        opts.config.set_text("LAY-14.distance", "1.3").unwrap();
        let found = fingerprints_with(&super::Lay14, SCHEMATIC, &opts);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn unfilled_zones_are_noted() {
        let report = report_with(&super::Lay14, SCHEMATIC, &with_project(SCHEMATIC));
        let noted = |n: &str| n.starts_with("LAY-14: zones on /GND without a current fill");
        assert!(
            report.notes.iter().any(|n| noted(&n.message)),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_wide_slot_counts_and_a_narrow_one_does_not() {
        // The way round the slot of C2 is 6.5 mm long
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-14.distance", "7.2").unwrap();
        let found = fingerprints_with(&super::Lay14, SCHEMATIC, &opts);
        assert!(found.contains(&"LAY-14:part C2".to_owned()), "{found:?}");
        // With a slot that is too narrow to count the pads are 3.4 mm apart
        opts.config.set_text("LAY-14.distance", "6").unwrap();
        opts.config.set_text("LAY-14.slot", "1.5").unwrap();
        let found = fingerprints_with(&super::Lay14, SCHEMATIC, &opts);
        assert!(found.contains(&"LAY-14:part C2".to_owned()), "{found:?}");
    }

    #[test]
    fn a_third_of_the_distance_counts_below_3_mm_alone() {
        assert_eq!(super::slot_from(1.5, 4.0), 1.5);
        assert_eq!(super::slot_from(1.5, 3.0), 1.5);
        assert_eq!(super::slot_from(1.0, 2.4), 2.4 / 3.0);
        assert_eq!(super::slot_from(0.25, 2.4), 0.25);
    }

    #[test]
    fn the_surface_needs_a_distance() {
        let report = report_with(&super::Lay14, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty(), "{:?}", report.findings);
        let noted = |n: &str| n.starts_with("LAY-14: the surface between the two sides");
        assert!(
            report.notes.iter().any(|n| noted(&n.message)),
            "{:?}",
            report.notes
        );
    }
}
