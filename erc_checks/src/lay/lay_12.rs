//! `LAY-12` Big through-hole pad in a plane without thermal relief

use super::NM_PER_MM;
use crate::finding::FindingBuilder;
use crate::losses::{Stated, about, assumed, net_current, output_current, rail_of, series_current};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::board::copper::{Area, Pour, is_teardrop};
use erc_analysis::board::graph::{BoardCopper, Node};
use erc_analysis::board::relief::{Lines, Tie, carries};
use erc_analysis::board::{TEARDROP, holds};
use erc_analysis::feed::SourceKind;
use erc_analysis::power_tree::ConverterKind;
use erc_model::layout::{BoardData, Footprint, Layer, LayerRole, Layout, Pad, PadId, Zone};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay12;

static META: CheckMeta = CheckMeta {
    id: "LAY-12",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Fills),
        Need::Board(BoardData::Drills),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "drill",
            default: 0.8,
            unit: "mm",
            doc: "hole width from which a through-hole pad counts as big; below it are thin leads, shell tabs and \
                  thermal vias",
            choices: &[],
        },
        Param {
            name: "plane",
            default: 200.0,
            unit: "mm²",
            doc: "area of one piece of a zone's copper from which it counts as a plane that draws the heat away",
            choices: &[],
        },
        Param {
            name: "webs",
            default: 4.0,
            unit: "mm",
            doc: "the most width that the spokes of one hole may have on all layers together, in copper of 35 µm; \
                  half of it in copper of 70 µm",
            choices: &[],
        },
        Param {
            name: "copper",
            default: 35.0,
            unit: "µm",
            doc: "the thickness of the copper where the board's stackup does not state it",
            choices: &[],
        },
        Param {
            name: "rise",
            default: 20.0,
            unit: "°C",
            doc: "how much the spokes of a pin may warm up by the charts of IPC-2221 at its current",
            choices: &[],
        },
    ],
};

const NM_PER_UM: f64 = 1_000.0;

/// KiCad's zone connection setting for a solid one, on a pad or a footprint
const SOLID: i32 = 2;

/// The zone that fills around the pad on a layer: the one of the highest priority over the pad's centre. `None`
/// where a rule area keeps copper out. Teardrops lie over the zone they belong to and do not count.
fn zone_at<'l>(layout: &'l Layout, pad: &Pad, layer: LayerRole) -> Option<&'l Zone> {
    let over: Vec<&Zone> = layout
        .zones
        .iter()
        .filter(|z| {
            z.on(layer)
                && !z.name.as_deref().is_some_and(|n| n.starts_with(TEARDROP))
                && holds(&z.outline, pad.at)
        })
        .collect();
    let no_copper = |z: &&Zone| {
        z.keepout
            .iter()
            .any(|(what, rule)| what == "copperpour" && rule == "not_allowed")
    };
    if over.iter().any(no_copper) {
        return None;
    }
    over.into_iter()
        .filter(|z| z.keepout.is_empty())
        .max_by_key(|z| (z.priority, z.net_name == pad.net_name))
}

/// The zones of the pad's net whose copper on a layer lies around the pad's centre and is at least `plane` mm²: by the
/// fill, or by the outline of a zone without a current one
fn planes_at<'p, 'l>(
    layout: &'p Layout,
    pours: &'p [Pour<'l>],
    pad: &'p Pad,
    layer: LayerRole,
    plane: f64,
) -> impl Iterator<Item = &'l Zone> {
    pours
        .iter()
        .filter(move |p| {
            p.layer.role == layer
                && !is_teardrop(p.zone)
                && p.zone.net_name == pad.net_name
                && p.area.holds(pad.at)
                && p.area.covers_mm2() >= plane
                && (p.filled
                    || zone_at(layout, pad, layer).is_some_and(|z| std::ptr::eq(z, p.zone)))
        })
        .map(|p| p.zone)
}

/// Whether the pad joins the zone without spokes: the pad's own setting, else its footprint's, else the zone's. A
/// file that has only the finished copper keeps none of the three, and the fills themselves say it.
fn solid(layout: &Layout, f: &Footprint, pad: &Pad, zone: &Zone, layer: LayerRole) -> bool {
    if !layout.states.has(BoardData::Zones) {
        return Lines::around(pad).is_some_and(|lines| {
            zone.fills
                .iter()
                .filter(|fill| fill.layer.role == layer)
                .filter_map(|fill| Area::new(fill.corners().collect()))
                .filter_map(|area| lines.tie(&area))
                .any(|tie| tie.is_solid())
        });
    }
    match pad.zone_connect.or(f.settings.zone_connect) {
        Some(setting) => setting == SOLID,
        None => zone.connect_pads == "solid",
    }
}

/// Where the solid connection is set
fn set_by(layout: &Layout, f: &Footprint, pad: &Pad) -> &'static str {
    if !layout.states.has(BoardData::Zones) {
        "the copper as it is drawn"
    } else if pad.zone_connect.is_some() {
        "the pad"
    } else if f.settings.zone_connect.is_some() {
        "the footprint"
    } else {
        "the zone"
    }
}

/// A plated hole for a lead of at least `drill` mm that is soldered: no press-fit pin, no castellated edge
fn takes_lead(pad: &Pad, drill: f64) -> bool {
    pad.kind == "thru_hole"
        && pad
            .drill
            .is_some_and(|d| d.x.min(d.y) as f64 >= drill * NM_PER_MM)
        && !matches!(
            pad.property.as_deref(),
            Some("pad_prop_pressfit" | "pad_prop_castellated")
        )
}

/// The solid pads of one part on one net
#[derive(Default)]
struct Solid {
    numbers: BTreeSet<String>,
    layers: BTreeSet<String>,
    set_by: BTreeSet<&'static str>,
}

/// The pads of `f` that join planes solidly, by net
fn solid_pads(
    layout: &Layout,
    pours: &[Pour],
    f: &Footprint,
    copper: &[Layer],
    drill: f64,
    plane: f64,
) -> BTreeMap<String, Solid> {
    let mut out: BTreeMap<String, Solid> = BTreeMap::new();
    for pad in f.pads.iter().map(|id| layout.pad(*id)) {
        let Some(net) = pad.net_name.as_ref().filter(|_| takes_lead(pad, drill)) else {
            continue;
        };
        for layer in copper.iter().filter(|l| pad.on(l.role)) {
            let joined = planes_at(layout, pours, pad, layer.role, plane)
                .any(|z| solid(layout, f, pad, z, layer.role));
            if joined {
                let s = out.entry(net.clone()).or_default();
                s.numbers.insert(pad.number.clone());
                s.layers.insert(layer.name.to_string());
                s.set_by.insert(set_by(layout, f, pad));
            }
        }
    }
    out
}

/// `pad 2`, `pads 2 and 4`
fn named(numbers: &[&str]) -> String {
    let named: Vec<&str> = numbers.iter().copied().filter(|n| !n.is_empty()).collect();
    match named.as_slice() {
        [] => "an unnumbered pad".to_owned(),
        [one] => format!("pad {one}"),
        many => format!("pads {}", and_list(many)),
    }
}

fn finding(cx: &Ctx, layout: &Layout, part: PartId, nets: &BTreeMap<String, Solid>) -> Finding {
    let b = cx.board();
    let mut said = Vec::new();
    let mut set_by = BTreeSet::new();
    let mut pins: Vec<PinId> = Vec::new();
    for (net, s) in nets {
        let mut numbers: Vec<&str> = s.numbers.iter().map(String::as_str).collect();
        numbers.sort_by(|a, b| natural_cmp(a, b));
        let pads = named(&numbers);
        let layers = match s.layers.len() {
            1 => "1 layer".to_owned(),
            n => format!("{n} layers"),
        };
        said.push(format!("{pads} into {net} on {layers}"));
        pins.extend(numbers.iter().flat_map(|n| b.pins_by_number(part, n)));
        set_by.extend(s.set_by.iter().copied());
    }
    let set_by: Vec<&str> = set_by.into_iter().collect();
    cx.finding(&META)
        .part(part)
        .related_pins(pins)
        .related_nets(nets.keys().filter_map(|n| b.net_by_name(n)))
        .message(format!(
            "{} joins planes without thermal relief: {}",
            b.part(part).designator,
            said.join("; ")
        ))
        .fact(
            "solid connection",
            format!("set by {}", and_list(&set_by)),
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact(
            "plane",
            format!("from {} mm²", cx.param(&META, "plane")),
            cx.param_source(&META, "plane"),
        )
        .fix(
            "thermal relief on through-hole pads: the zone's pad connection `Reliefs for PTH`, or the \
             pad's own setting; keep a solid joint only where the current needs it",
        )
        .build()
}

/// The copper of a board with the limits of its spokes
struct Spokes<'c, 'l> {
    board: &'c BoardCopper<'l>,
    /// The thickness of copper that the stackup does not state, nm
    thickness: f64,
    /// The area from which a piece of copper is a plane, mm²
    plane: f64,
    /// °C
    rise: f64,
}

/// A fill that joins a pad
struct Joined {
    layer: LayerRole,
    tie: Tie,
    /// The piece is large enough to draw the heat away
    is_plane: bool,
    /// By the settings; where the file does not state them, as the fill lies around the pad
    is_solid: bool,
}

/// The spokes of one hole on all layers
struct Web {
    pad: PadId,
    /// The width of all of them, nm, as copper of 35 µm
    width: f64,
    layers: usize,
}

/// What the spokes and tracks at the pads of a part carry
struct Carried {
    amperes: f64,
    spokes: usize,
    /// The narrowest spoke, nm
    narrowest: f64,
    pads: usize,
}

/// The copper thickness that the limit for the spokes is given for (IPC-2222: 4.0 mm for 1 oz), nm
const WEB_COPPER_NM: f64 = 35_000.0;

/// How far past the limit the spokes must be, as they are measured to about 20 µm each
const WEB_TOLERANCE: f64 = 1.05;

impl Spokes<'_, '_> {
    fn thickness(&self, layer: LayerRole) -> f64 {
        let stated = self.board.thickness(layer);
        stated.map_or(self.thickness, |nm| nm as f64)
    }

    /// The fills that join a pad on each layer. `None` where the shape of the pad is not known.
    fn joined(&self, f: &Footprint, pad: &Pad) -> Option<Vec<Joined>> {
        let layout = self.board.layout();
        let by_settings = layout.states.has(BoardData::Zones);
        let lines = Lines::around(pad)?;
        let pours = self.board.pours.iter().filter(|p| {
            p.filled
                && !is_teardrop(p.zone)
                && p.zone.net_name == pad.net_name
                && pad.on(p.layer.role)
        });
        let ties = pours.filter_map(|p| {
            let tie = lines.tie(&p.area)?;
            // Wide spokes that cover most of the edge are still spokes, and the worst of them
            let is_solid = if by_settings {
                solid(layout, f, pad, p.zone, p.layer.role)
            } else {
                tie.is_solid()
            };
            Some(Joined {
                layer: p.layer.role,
                tie,
                is_solid,
                is_plane: p.area.covers_mm2() >= self.plane,
            })
        });
        Some(ties.collect())
    }

    /// The spokes of a hole into planes. `None` for one that a plane joins solidly, and without a plane.
    fn web(&self, f: &Footprint, id: PadId) -> Option<Web> {
        let mut joined = self.joined(f, self.board.layout().pad(id))?;
        joined.retain(|j| j.is_plane);
        if joined.is_empty() || joined.iter().any(|j| j.is_solid) {
            return None;
        }
        let section = joined.iter().map(|j| j.tie.width * self.thickness(j.layer));
        let layers: BTreeSet<LayerRole> = joined.iter().map(|j| j.layer).collect();
        Some(Web {
            pad: id,
            width: section.sum::<f64>() / WEB_COPPER_NM,
            layers: layers.len(),
        })
    }

    /// What the copper at some pads of one net carries together. `None` when any of it is no spoke and no track, as
    /// at a pad that is joined solidly, and when it is not known.
    fn carried(&self, f: &Footprint, net: NetId, pads: &[PadId]) -> Option<Carried> {
        let copper = self.board.net(net).filter(|n| n.filled)?;
        let links = copper.by_node();
        let mut out = Carried {
            amperes: 0.0,
            spokes: 0,
            narrowest: f64::INFINITY,
            pads: pads.len(),
        };
        for id in pads {
            let node = copper.of_pad(*id)?;
            for link in &links[node] {
                let link = &copper.links[*link];
                let far = copper.nodes[link.far(node)];
                if let Some(run) = link.run {
                    let layer = run.track.layer.role;
                    let section = run.track.width as f64 * self.thickness(layer);
                    out.amperes += carries(section, layer, self.rise);
                } else if !matches!(far, Node::Pour(_)) {
                    return None;
                }
            }
            for j in self.joined(f, self.board.layout().pad(*id))? {
                if j.is_solid || j.tie.is_solid() {
                    return None;
                }
                let one = j.tie.width / j.tie.spokes as f64;
                let section = one * self.thickness(j.layer);
                out.amperes += carries(section, j.layer, self.rise) * j.tie.spokes as f64;
                out.spokes += j.tie.spokes;
                out.narrowest = out.narrowest.min(one);
            }
        }
        (out.spokes > 0).then_some(out)
    }
}

/// The current through the pins of a part on a net, where the project states enough to know it: the output of a
/// regulator and the input of a linear one, a part in series with a supply, and the connector that alone brings a
/// net its power
fn pin_current(cx: &Ctx, part: PartId, net: NetId) -> Option<Stated> {
    if cx.power().is_ground(net) {
        return None;
    }
    for c in cx.power_tree().of_part(part) {
        let linear_input = c.kind == ConverterKind::Linear && c.power_input == Some(net);
        if let Some(output) = c.output.filter(|o| *o == net || linear_input) {
            // The coil of a switching converter is between its pins and its output
            return output_current(cx, part, output).filter(|_| c.switch_node.is_none());
        }
    }
    if let Some(through) = series_current(cx, part) {
        return (through.from == net || through.to == net).then_some(through.stated);
    }
    let rail = rail_of(cx, net, None);
    let sources: Vec<_> = rail
        .iter()
        .flat_map(|n| cx.feeds().sources_on(*n))
        .collect();
    let alone = cx.classes().get(part).is_connector()
        && cx.feeds().sources_on(net).iter().any(|s| s.part == part)
        && sources
            .iter()
            .all(|s| s.part == part && s.kind == SourceKind::Connector)
        && rail.iter().all(|n| cx.power_tree().made_by(*n).is_none());
    alone.then(|| net_current(cx, net))?
}

/// The pads in natural order, each number once: `pad 2`, `pads 2 and 4`
fn pad_names(layout: &Layout, pads: impl Iterator<Item = PadId>) -> String {
    let mut numbers: Vec<&str> = pads.map(|id| layout.pad(id).number.as_str()).collect();
    numbers.sort_by(|a, b| natural_cmp(a, b));
    numbers.dedup();
    named(&numbers)
}

/// The thickness of the copper as a fact, where the stackup leaves it out
fn with_thickness<'c, 'a>(
    cx: &Ctx,
    spokes: &Spokes,
    f: FindingBuilder<'c, 'a>,
) -> FindingBuilder<'c, 'a> {
    let layers = &spokes.board.layers;
    if layers
        .iter()
        .all(|l| spokes.board.thickness(l.role).is_some())
    {
        return f;
    }
    f.fact(
        "copper",
        format!("{} µm", cx.param(&META, "copper")),
        assumed(cx, &META, "copper"),
    )
}

/// The finding on the holes of a part whose spokes are too wide on all layers together
fn heavy(cx: &Ctx, spokes: &Spokes, part: PartId, webs: &[Web]) -> Option<Finding> {
    let most = webs.iter().max_by(|a, b| a.width.total_cmp(&b.width))?;
    let b = cx.board();
    let layout = spokes.board.layout();
    let u = cx.units();
    let limit = cx.param(&META, "webs");
    let length = |nm: f64| u.len((nm / 1e5).round() as i64 * 100_000);
    let pads: Vec<&Pad> = webs.iter().map(|w| layout.pad(w.pad)).collect();
    let f = cx
        .finding(&META)
        .part(part)
        .key("webs")
        .related_pins(pads.iter().flat_map(|p| b.pins_by_number(part, &p.number)))
        .related_nets(pads.iter().filter_map(|p| p.net).collect::<BTreeSet<_>>())
        .message(format!(
            "{} has too little thermal relief in total at {}: the spokes of {} on {} layers are as wide as {} of \
             35 µm copper, more than {limit} mm, and draw the heat of the joint away",
            b.part(part).designator,
            pad_names(layout, webs.iter().map(|w| w.pad)),
            pad_names(layout, std::iter::once(most.pad)),
            most.layers,
            length(most.width),
        ))
        .fact(
            "spokes",
            length(most.width),
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact(
            "webs",
            format!("at most {limit} mm in copper of 35 µm"),
            cx.param_source(&META, "webs"),
        );
    let f = with_thickness(cx, spokes, f);
    Some(
        f.fix(
            "fewer or narrower spokes on the inner layers, or the pad left out of planes that it does not need; the \
             spokes that stay must carry the current of the pin",
        )
        .build(),
    )
}

/// The finding on the pins of a part whose spokes and tracks are rated for less than their current
fn thin(
    cx: &Ctx,
    spokes: &Spokes,
    part: PartId,
    (net, pads): (NetId, &[PadId]),
    carried: &Carried,
    load: &Stated,
) -> Finding {
    let b = cx.board();
    let layout = spokes.board.layout();
    let u = cx.units();
    let who = &b.part(part).designator;
    let count = match carried.spokes {
        1 => "one spoke".to_owned(),
        n => format!("{n} spokes"),
    };
    let rise = cx.param(&META, "rise");
    let numbers: BTreeSet<&str> = pads
        .iter()
        .map(|id| layout.pad(*id).number.as_str())
        .collect();
    let f = cx
        .finding(&META)
        .part(part)
        .key(format!("current {}", b.net(net).name))
        .related_pins(numbers.iter().flat_map(|n| b.pins_by_number(part, n)))
        .related_nets([net])
        .message(format!(
            "{who} joins {} at {} with {count}, the narrowest {} wide: by the charts of IPC-2221 all copper there \
             carries {} at a rise of {rise} °C, less than the {}",
            b.net(net).name,
            pad_names(layout, pads.iter().copied()),
            u.len((carried.narrowest / 1e4).round() as i64 * 10_000),
            about(carried.amperes, Unit::Ampere),
            load.describe(cx),
        ))
        .fact(
            "spokes",
            format!("{} at {} pads", carried.spokes, carried.pads),
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact("rise", format!("{rise} °C"), cx.param_source(&META, "rise"))
        .input("carries", format!("{:.2}", carried.amperes));
    let f = with_thickness(cx, spokes, f);
    load.state(cx, f)
        .fix("wider or more spokes, or a solid joint where the soldering allows for it")
        .candidate()
        .build()
}

/// What the spokes of a part's holes do wrong: too much copper in total for the heat, or too little for the current
fn spoke_findings(
    cx: &Ctx,
    spokes: &Spokes,
    part: PartId,
    f: &Footprint,
    drill: f64,
) -> Vec<Finding> {
    let layout = spokes.board.layout();
    let limit = cx.param(&META, "webs") * NM_PER_MM * WEB_TOLERANCE;
    let webs: Vec<Web> = f
        .pads
        .iter()
        .filter(|id| takes_lead(layout.pad(**id), drill))
        .filter_map(|id| spokes.web(f, *id))
        .filter(|w| w.layers > 1 && w.width > limit)
        .collect();
    let mut out: Vec<Finding> = heavy(cx, spokes, part, &webs).into_iter().collect();
    let mut by_net: BTreeMap<NetId, Vec<PadId>> = BTreeMap::new();
    for id in &f.pads {
        let pad = layout.pad(*id);
        if let Some(net) = pad.net.filter(|_| pad.is_copper()) {
            by_net.entry(net).or_default().push(*id);
        }
    }
    for (net, pads) in &by_net {
        // A surface-mount pad has its own ways of joining a pour
        if !pads.iter().all(|id| takes_lead(layout.pad(*id), 0.0)) {
            continue;
        }
        let Some(load) = pin_current(cx, part, *net) else {
            continue;
        };
        if let Some(carried) = spokes.carried(f, *net, pads)
            && carried.amperes < load.amperes
        {
            out.push(thin(cx, spokes, part, (*net, pads), &carried, &load));
        }
    }
    out
}

impl Check for Lay12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted part with a plated hole of at least `drill` on a net whose zone joins the pad solidly to at
    /// least `plane` of copper in one piece, by the setting of the pad, its footprint or the zone. Mounting
    /// holes and test points take no lead and are left out. Then the spokes, as the fills have them: those of one
    /// hole into planes on several layers that are wider together than `webs`, and, as candidates, those of a pin
    /// that are rated for less than the current the project states for it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let (drill, plane) = (cx.param(&META, "drill"), cx.param(&META, "plane"));
        let copper = layout.copper();
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let spokes = Spokes {
            board,
            thickness: cx.param(&META, "copper").max(1.0) * NM_PER_UM,
            plane,
            rise: cx.param(&META, "rise"),
        };
        layout
            .footprints
            .iter()
            .filter_map(|f| Some((f.part?, f)))
            .filter(|(p, _)| {
                let class = cx.classes().get(*p);
                b.is_component(*p)
                    && cx.fitted(*p)
                    && !class.is_mechanical()
                    && class != PartClass::TestPoint
            })
            .flat_map(|(part, f)| {
                let nets = solid_pads(layout, cx.pours(), f, &copper, drill, plane);
                let solid = (!nets.is_empty()).then(|| finding(cx, layout, part, &nets));
                solid
                    .into_iter()
                    .chain(spoke_findings(cx, &spokes, part, f, drill))
                    .collect::<Vec<Finding>>()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lay12));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, report_with, with_project};
    use erc_analysis::board::holds;
    use erc_model::pt_mm;

    // J1: pin 2 in the solid /GND plane. J3: pin 1 in the thermal /VMAIN plane, solid by the footprint. Right: J1
    // pin 1 (thermal by the zone); J2 (thermal by the pad); J4 (a small solid zone); J5 (a zone of another net on
    // top of the plane); C1 (thin leads); H1 (a mounting hole).
    #[test]
    fn solid_pads_in_planes() {
        let found = crate::testing::fingerprints(&super::Lay12, "lay-12_solid_pads");
        assert_eq!(found, ["LAY-12:part J1", "LAY-12:part J3"], "{found:?}");
    }

    // The outlines of the board above, filled: /GND in two pieces, J1 pin 2 in the large one and J5 pin 2 in one of
    // 9 mm² (right); the fill of /VMAIN keeps off J3 (right); that of /AUX lies over a pad of /OUT.
    #[test]
    fn filled_planes() {
        const SCHEMATIC: &str = "lay-12_filled_planes";
        let report = report_with(&super::Lay12, SCHEMATIC, &with_project(SCHEMATIC));
        let found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(found, ["LAY-12:part J1"], "{found:?}");
        let stale = |n: &str| n.starts_with("zones of /AUX have a fill older");
        assert!(
            report.notes.iter().any(|n| stale(&n.message)),
            "{:?}",
            report.notes
        );
    }

    // Five ground planes. J1: pin 2 has four spokes of 0.4 mm into each of them, 8 mm in total, and
    // pin 2 of J5 four of 1.1 mm, which cover more than half of the edge. J4: four spokes of
    // 0.25 mm carry less than the 8 A of /VMAIN, a candidate. Right: J2, whose ground pin joins two planes only, J3
    // with the same spokes as J4 for the 1 A of /VAUX, and the ground pins of J3 and J4, whose current is not stated.
    #[test]
    fn spokes_on_many_layers() {
        const SCHEMATIC: &str = "lay-12_spokes";
        let opts = with_project(SCHEMATIC);
        let found = fingerprints_with(&super::Lay12, SCHEMATIC, &opts);
        assert_eq!(
            found,
            ["LAY-12:part J1", "LAY-12:part J4", "LAY-12:part J5"],
            "{found:?}"
        );
        let report = report_with(&super::Lay12, SCHEMATIC, &opts);
        let listed: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(listed, ["LAY-12:part J4"]);
    }

    #[test]
    fn outlines() {
        let l = [
            pt_mm(0.0, 0.0),
            pt_mm(20.0, 0.0),
            pt_mm(20.0, 10.0),
            pt_mm(10.0, 10.0),
            pt_mm(10.0, 20.0),
            pt_mm(0.0, 20.0),
        ];
        assert!(holds(&l, pt_mm(5.0, 15.0)) && holds(&l, pt_mm(15.0, 5.0)));
        assert!(!holds(&l, pt_mm(15.0, 15.0)));
    }
}
