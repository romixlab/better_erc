//! `LAY-33` Exposed pad without enough thermal vias

use crate::losses::{LinearHeat, about, assumed, linear_heat};
use crate::meta::*;
use crate::package_pins::{PackagePins, Wanted, exposed_pads};
use crate::{Ctx, Finding};
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::copper::{Area, Copper, bbox, is_teardrop, nearest, pad_copper};
use erc_analysis::board::graph::{BoardCopper, NetCopper, Node};
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::layout::{BoardData, LayerKind, LayerRole, Layout, Pad, PadId, Pt};
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

pub struct Lay33;

static META: CheckMeta = CheckMeta {
    id: "LAY-33",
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
        Need::Board(BoardData::Copper),
        Need::Board(BoardData::Fills),
        Need::Board(BoardData::Drills),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "rise",
            default: 40.0,
            unit: "°C",
            doc: "how much warmer than its surroundings an exposed pad may be by estimate",
            choices: &[],
        },
        Param {
            name: "vias",
            default: 5.0,
            unit: "",
            doc: "how many thermal vias are enough where the heat of the part is not known",
            choices: &[],
        },
        Param {
            name: "near",
            default: 2.0,
            unit: "mm",
            doc: "how far outside the pad a via may be and still count, where copper joins the two",
            choices: &[],
        },
        Param {
            name: "far",
            default: 100.0,
            unit: "mm²",
            doc: "how much copper the vias have to meet on other layers, where the heat of the part is not known",
            choices: &[],
        },
        Param {
            name: "plating",
            default: 17.5,
            unit: "µm",
            doc: "the thickness of the copper in the holes",
            choices: &[],
        },
    ],
};

/// The figures of TI's application note AN-2020 (SNVA419C), table 1: 1 W through a cube of 1 cm gives 0.25 °C in
/// copper and 435 °C in FR-4, and 1 cm² of a board's surface gives 1 mW/°C to still air
const COPPER_C_CM_PER_W: f64 = 0.25;
const FR4_C_CM_PER_W: f64 = 435.0;
const AIR_W_PER_CM2_C: f64 = 0.001;

/// The distance between thermal vias in an array (AN-2020 section 3.2, SLUA271C section 3.4.1)
const ARRAY_PITCH_NM: f64 = NM_PER_MM;

/// What a via of the array needs of the pad's side besides the pitch: its own hole
const ARRAY_HOLE_NM: f64 = 0.3 * NM_PER_MM;

const NM_PER_CM: f64 = 1e7;
const UM_PER_CM: f64 = 1e4;
const MM2_PER_CM2: f64 = 100.0;

/// The thermal resistance of the copper in a hole, °C/W; all lengths in cm. The wall is as thick as the hole at most.
fn hole_resistance(length: f64, drill: f64, plating: f64) -> f64 {
    let radius = drill / 2.0;
    let open = (radius - plating).max(0.0);
    COPPER_C_CM_PER_W * length / (PI * (radius * radius - open * open))
}

/// How many places across a pour are looked at, each way, to see where a plane lies under it
const GRID: i64 = 40;

/// How well a piece of copper of `area` cm² is cooled where no via helps, W/°C: the heat leaves both faces of the board
/// over it to still air, and where planes lie under or over `.0` cm² of it, `.1` cm away, it also crosses the
/// dielectric, spreading by its thickness on all sides. All of the copper counts as equally warm, so that this is the
/// most it can be.
fn bare_conductance(area: f64, planes: &[(f64, f64)]) -> f64 {
    let crossed = planes.iter().filter(|(_, height)| *height > 0.0);
    let crossed = crossed.map(|(covered, height)| {
        let around = 4.0 * covered.sqrt() * height + PI * height * height;
        (covered + around) / (FR4_C_CM_PER_W * height)
    });
    2.0 * AIR_W_PER_CM2_C * area + crossed.sum::<f64>()
}

/// How many vias of an array fit in a pad of this size
fn places(size: Pt) -> usize {
    let along = |side: i64| {
        let room = (side as f64 - ARRAY_HOLE_NM).max(0.0);
        (room / ARRAY_PITCH_NM).floor() as usize + 1
    };
    along(size.x) * along(size.y)
}

/// A pour or a pad on one layer, near the exposed pad or at the far end of its vias
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Far {
    Pour(usize),
    /// A pad without a hole, on the layer
    Pad(PadId, LayerRole),
}

/// A plated hole joined to an exposed pad
struct Hole {
    /// nm
    drill: i64,
    /// The copper of its net that it meets on other layers
    meets: BTreeSet<Far>,
    /// To the nearest layer with copper that it reaches, nm; `None` where the stackup does not state it
    depth: Option<f64>,
}

/// The exposed pads of one part and the copper that cools them
struct Cooling {
    pads: Vec<PadId>,
    nets: BTreeSet<NetId>,
    /// The holes that lead the heat to another layer
    holes: Vec<Hole>,
    /// How many others there are
    idle: usize,
    /// The copper that those holes meet, mm²
    far: f64,
    /// °C/W; `None` where the stackup does not state what it rests on
    resistance: Option<f64>,
    /// How many vias of an array fit in the pads
    room: usize,
}

/// The numbers of a part's exposed pads on the footprint `name`: by the part data, by the function of a pin, or by
/// the footprint's name
fn exposed_numbers(cx: &Ctx, part: PartId, name: &str) -> BTreeSet<String> {
    let b = cx.board();
    let number = |p: &erc_model::PinId| b.pin(*p).number.clone();
    let described = exposed_pads(cx, part);
    if !described.is_empty() {
        return described
            .iter()
            .filter(|pad| !matches!(pad.wanted, Wanted::Open))
            .flat_map(|pad| pad.pins.iter().map(number))
            .collect();
    }
    let used: BTreeSet<String> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::ExposedPad)
        .map(|p| number(&p))
        .collect();
    if !used.is_empty() {
        return used;
    }
    PackagePins::of_footprint(name)
        .map(|p| {
            (p.leads + 1..=p.leads + p.pads)
                .map(|n| n.to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// The exposed pads of a part: the solder pads on its own side that carry their number, or that the board marks as a
/// heat sink
pub(super) fn exposed_pads_of(cx: &Ctx, layout: &Layout, part: PartId) -> Vec<PadId> {
    let mut out = Vec::new();
    for f in layout.footprints.iter().filter(|f| f.part == Some(part)) {
        let numbers = exposed_numbers(cx, part, &f.lib_id);
        let own = f.pads.iter().copied().filter(|id| {
            let pad = layout.pad(*id);
            pad.kind == "smd"
                && pad.on_side(LayerKind::Copper, f.side)
                && (numbers.contains(&pad.number)
                    || pad.property.as_deref() == Some("pad_prop_heatsink"))
        });
        out.extend(own);
    }
    out
}

/// The nodes that copper on the layer of a pad joins to it with no more than one thing between them: a pour, a piece
/// of a track, another pad
fn beside(
    board: &BoardCopper,
    net: &NetCopper,
    own: LayerRole,
    start: &[usize],
) -> BTreeSet<usize> {
    let links = net.by_node();
    let passes = |node: usize| match net.nodes[node] {
        Node::Pour(i) => board.pours[i].layer.role == own,
        Node::Pad(id) => board.layout().pad(id).on(own),
        Node::Spot => true,
        Node::Via(_) | Node::End => false,
    };
    let far = |node: usize| -> Vec<usize> {
        let at = links[node].iter().map(|i| &net.links[*i]);
        at.filter(|l| l.run.is_none_or(|r| r.track.layer.role == own))
            .map(|l| l.far(node))
            .collect()
    };
    let first: BTreeSet<usize> = start.iter().flat_map(|n| far(*n)).collect();
    let second = first.iter().filter(|n| passes(**n)).flat_map(|n| far(*n));
    second.chain(first.iter().copied()).collect()
}

/// From one copper layer to another, nm. Without a stackup the thickness of the board stands for it where the two are
/// its only layers.
fn height(board: &BoardCopper, a: LayerRole, b: LayerRole) -> Option<f64> {
    board.height(a, b).or_else(|| {
        let whole = board.layout().thickness.filter(|t| *t > 0)?;
        (board.layers.len() == 2).then_some(whole as f64)
    })
}

/// Two conductances one behind the other
fn in_series(a: f64, b: f64) -> f64 {
    if a + b > 0.0 { a * b / (a + b) } else { 0.0 }
}

/// The smallest of some heights, `None` when one is not known
fn lowest(heights: &[Option<f64>]) -> Option<f64> {
    let known: Option<Vec<f64>> = heights.iter().copied().collect();
    known?.into_iter().reduce(f64::min)
}

/// The plated hole at a node of the net; `None` for a node without one
fn hole_at(
    board: &BoardCopper,
    net: &NetCopper,
    own: LayerRole,
    node: usize,
    links: &[Vec<usize>],
) -> Option<Hole> {
    let layout = board.layout();
    let drill = match net.nodes[node] {
        Node::Via(i) => layout.vias[i].drill,
        Node::Pad(id) => {
            let pad = layout.pad(id);
            let drill = pad.drill.filter(|_| pad.is_copper())?;
            drill.x.min(drill.y)
        }
        _ => return None,
    };
    let mut meets: BTreeSet<Far> = BTreeSet::new();
    for link in &links[node] {
        match net.nodes[net.links[*link].far(node)] {
            Node::Pour(i) if !is_teardrop(board.pours[i].zone) => {
                meets.insert(Far::Pour(i));
            }
            Node::Pad(id) if layout.pad(id).drill.is_none() => {
                let pad: &Pad = layout.pad(id);
                let on = board.layers.iter().filter(|l| pad.on(l.role));
                meets.extend(on.map(|l| Far::Pad(id, l.role)));
            }
            _ => {}
        }
    }
    meets.retain(|far| far.layer(board) != own);
    let layers: BTreeSet<LayerRole> = meets.iter().map(|far| far.layer(board)).collect();
    let depths: Vec<Option<f64>> = layers.iter().map(|l| height(board, own, *l)).collect();
    Some(Hole {
        drill,
        depth: lowest(&depths),
        meets,
    })
}

impl Far {
    fn layer(self, board: &BoardCopper) -> LayerRole {
        match self {
            Far::Pour(i) => board.pours[i].layer.role,
            Far::Pad(_, layer) => layer,
        }
    }

    /// mm²
    fn area(self, board: &BoardCopper) -> f64 {
        match self {
            Far::Pour(i) => board.pours[i].area.covers_mm2(),
            Far::Pad(id, _) => {
                let size = size_of(board.layout().pad(id));
                size.x as f64 * size.y as f64 / NM_PER_MM.powi(2)
            }
        }
    }

    /// How well it is cooled where no via helps. Copper in `warm` is joined to it and about as warm, so that heat that
    /// crosses to it has not left yet. `None` where the stackup does not state how far away a plane under or over it is.
    fn cooled(self, board: &BoardCopper, warm: &BTreeSet<Far>) -> Option<Cooled> {
        let layer = self.layer(board);
        let places: Vec<Pt> = match self {
            Far::Pad(id, _) => vec![board.layout().pad(id).at],
            Far::Pour(i) => grid(&board.pours[i].area),
        };
        let area = self.area(board) / MM2_PER_CM2;
        let each = area / places.len().max(1) as f64;
        // By layer, and whether the plane there is warm: how much of the copper it covers, and how far away it is
        let mut planes: BTreeMap<(bool, LayerRole), (f64, f64)> = BTreeMap::new();
        for at in places {
            let mut closest: Option<(f64, LayerRole, usize)> = None;
            for other in board.layers.iter().filter(|l| l.role != layer) {
                let Some(pour) = board.pour_at(other.role, at) else {
                    continue;
                };
                let away = height(board, layer, other.role)? / NM_PER_CM;
                if closest.is_none_or(|(least, ..)| away < least) {
                    closest = Some((away, other.role, pour));
                }
            }
            if let Some((away, role, pour)) = closest {
                let key = (warm.contains(&Far::Pour(pour)), role);
                planes.entry(key).or_insert((0.0, away)).0 += each;
            }
        }
        let side = |is_warm: bool| -> Vec<(f64, f64)> {
            let on = planes.iter().filter(|((w, _), _)| *w == is_warm);
            on.map(|(_, plane)| *plane).collect()
        };
        Some(Cooled {
            away: bare_conductance(area, &side(false)),
            to_warm: bare_conductance(0.0, &side(true)),
        })
    }
}

/// How well a piece of copper is cooled, W/°C
struct Cooled {
    /// To the air and to planes that are not joined to it
    away: f64,
    /// Across the dielectric to copper that the vias join to it
    to_warm: f64,
}

/// Places spread evenly over an area
fn grid(area: &Area) -> Vec<Pt> {
    let bbox = area.bbox();
    let along = |from: i64, length: i64, i: i64| from + length * (2 * i + 1) / (2 * GRID);
    (0..GRID)
        .flat_map(|x| (0..GRID).map(move |y| (x, y)))
        .map(|(x, y)| {
            Pt::new(
                along(bbox.min.x, bbox.width(), x),
                along(bbox.min.y, bbox.height(), y),
            )
        })
        .filter(|at| area.holds(*at))
        .collect()
}

/// The sides of a pad, whichever way it is turned; of a custom shape those of the box around it
fn size_of(pad: &Pad) -> Pt {
    let around = bbox(&pad_copper(pad)).filter(|_| pad.shape == "custom");
    around.map_or(pad.size, |b| Pt::new(b.width(), b.height()))
}

/// How well exposed pads are cooled, W/°C: by the copper `near` them on their own layer, and side by side with it
/// through the holes and then out of the copper `far` that these meet. `None` where the stackup does not state it.
fn conductance(
    board: &BoardCopper,
    holes: &[Hole],
    near: &BTreeSet<Far>,
    far: &BTreeSet<Far>,
    plating: f64,
) -> Option<f64> {
    let warm: BTreeSet<Far> = near.union(far).copied().collect();
    let (mut away, mut through, mut beyond) = (0.0, 0.0, 0.0);
    for copper in near {
        let cooled = copper.cooled(board, &warm)?;
        away += cooled.away;
        through += cooled.to_warm;
    }
    for hole in holes {
        let drill = hole.drill.max(1) as f64 / NM_PER_CM;
        through += 1.0 / hole_resistance(hole.depth?.max(1.0) / NM_PER_CM, drill, plating);
    }
    for copper in far {
        beyond += copper.cooled(board, &warm)?.away;
    }
    Some(away + in_series(through, beyond))
}

/// The copper that cools the exposed pads of a part. `None` for a pad without a net, and where the zones of its net
/// are not filled, which a note says.
fn cooling(cx: &Ctx, board: &BoardCopper, part: PartId, pads: Vec<PadId>) -> Option<Cooling> {
    let layout = board.layout();
    let near = cx.param(&META, "near") * NM_PER_MM;
    let plating = cx.param(&META, "plating").max(1.0) / UM_PER_CM;
    let nets: BTreeSet<NetId> = pads
        .iter()
        .map(|id| layout.pad(*id).net)
        .collect::<Option<_>>()?;
    let mut out = Cooling {
        pads,
        nets,
        holes: Vec::new(),
        idle: 0,
        far: 0.0,
        resistance: None,
        room: 0,
    };
    let mut near_copper: BTreeSet<Far> = BTreeSet::new();
    for id in &out.nets {
        let net = board.net(*id)?;
        if !net.filled {
            cx.note(format!(
                "LAY-33 leaves out {}: the zones of {} are not filled as the board is now",
                cx.board().part(part).designator,
                cx.board().net(*id).name
            ));
            return None;
        }
        let own: Vec<PadId> = out
            .pads
            .iter()
            .copied()
            .filter(|p| layout.pad(*p).net == Some(*id))
            .collect();
        let side = layout.footprint(layout.pad(*own.first()?).footprint).side;
        let layer = LayerRole::on(LayerKind::Copper, side);
        let start: Vec<usize> = own.iter().filter_map(|p| net.of_pad(*p)).collect();
        let copper: Vec<Copper> = own
            .iter()
            .flat_map(|p| pad_copper(layout.pad(*p)))
            .collect();
        let links = net.by_node();
        for node in beside(board, net, layer, &start) {
            let away = nearest(&[Copper::point(net.at[node])], &copper)?.gap;
            if away > near {
                continue;
            }
            match hole_at(board, net, layer, node, &links) {
                Some(hole) if !hole.meets.is_empty() => out.holes.push(hole),
                Some(_) => out.idle += 1,
                None => {}
            }
        }
        // The pads, and the pours they lie in on their own layer
        let poured: BTreeSet<usize> = start
            .iter()
            .flat_map(|n| &links[*n])
            .flat_map(|i| net.links[*i].ends)
            .filter_map(|n| match net.nodes[n] {
                Node::Pour(i) if board.pours[i].layer.role == layer => Some(i),
                _ => None,
            })
            .collect();
        for pad in &own {
            out.room += places(size_of(layout.pad(*pad)));
        }
        near_copper.extend(own.iter().map(|id| Far::Pad(*id, layer)));
        near_copper.extend(poured.into_iter().map(Far::Pour));
    }
    let met = out.holes.iter().flat_map(|h| h.meets.iter().copied());
    let far: BTreeSet<Far> = met.collect();
    out.far = far.iter().map(|f| f.area(board)).sum();
    out.resistance = conductance(board, &out.holes, &near_copper, &far, plating)
        .filter(|c| *c > 0.0)
        .map(|c| 1.0 / c);
    Some(out)
}

/// What is wrong with the cooling of a part
enum Fault<'h> {
    /// By estimate the pad gets warmer than it may: by how much, °C
    TooWarm(&'h LinearHeat, f64),
    /// Fewer vias than usual, and the heat or the stackup is not known
    Few(usize),
    /// As many as usual, but the copper that they meet is small
    Small,
}

impl Fault<'_> {
    fn of<'h>(cx: &Ctx, cooling: &Cooling, heat: Option<&'h LinearHeat>) -> Option<Fault<'h>> {
        if let Some((heat, resistance)) = heat.zip(cooling.resistance) {
            let rise = heat.watts * resistance;
            return (rise > cx.param(&META, "rise")).then_some(Fault::TooWarm(heat, rise));
        }
        let usual = (cx.param(&META, "vias").max(0.0) as usize).min(cooling.room);
        if cooling.holes.len() < usual {
            return Some(Fault::Few(usual));
        }
        let small = !cooling.holes.is_empty() && cooling.far < cx.param(&META, "far");
        small.then_some(Fault::Small)
    }
}

/// How many vias the pad has, as a sentence goes on after the pad
fn count(cooling: &Cooling) -> String {
    match (cooling.holes.len(), cooling.idle) {
        (0, 0) => "has no thermal via".to_owned(),
        (0, 1) => "has one via, which meets no copper on another layer".to_owned(),
        (0, idle) => format!("has {idle} vias, which meet no copper on another layer"),
        (1, _) => "has one thermal via".to_owned(),
        (holes, _) => format!("has {holes} thermal vias"),
    }
}

fn finding(cx: &Ctx, layout: &Layout, part: PartId, cooling: &Cooling, fault: &Fault) -> Finding {
    let b = cx.board();
    let who = &b.part(part).designator;
    let numbers: BTreeSet<&str> = cooling
        .pads
        .iter()
        .map(|p| layout.pad(*p).number.as_str())
        .collect();
    let numbers: Vec<&str> = numbers.into_iter().collect();
    let has = format!(
        "the exposed pad {} of {who} {}",
        numbers.join(" and "),
        count(cooling)
    );
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_nets(cooling.nets.iter().copied())
        .fact("thermal vias", cooling.holes.len(), source)
        .input("thermal vias", cooling.holes.len());
    match fault {
        Fault::TooWarm(heat, rise) => {
            let limit = cx.param(&META, "rise");
            f = f
                .message(format!(
                    "{has}: at the {} the part turns {} into heat, and the pad gets about {rise:.0} °C warmer than its surroundings",
                    heat.load.describe(cx),
                    about(heat.watts, Unit::Watt),
                ))
                .fact(
                    "rise",
                    format!("at most {limit} °C"),
                    cx.param_source(&META, "rise"),
                )
                .fact(
                    "copper in the holes",
                    format!("{} µm", cx.param(&META, "plating")),
                    assumed(cx, &META, "plating"),
                )
                .input("heat", format!("{:.2e}", heat.watts));
            for (net, volts, source) in &heat.volts {
                f = f.fact(
                    format!("{} voltage", b.net(*net).name),
                    format_si(*volts, Unit::Volt),
                    source.clone(),
                );
            }
            f = heat.load.state(cx, f);
            // Too few is a matter of what the vias and planes carry in the end; none at all is not
            if !cooling.holes.is_empty() {
                f = f.candidate();
            }
        }
        Fault::Few(usual) => {
            f = f
                .message(format!(
                    "{has}, where {usual} fit; how much heat the part gives off is not stated"
                ))
                .fact("usual", usual, cx.param_source(&META, "vias"))
                .candidate();
        }
        Fault::Small => {
            f = f
                .message(format!(
                    "{has}, but the copper that they meet on other layers covers {:.0} mm² only; how much heat the part \
                     gives off is not stated",
                    cooling.far
                ))
                .fact(
                    "far",
                    format!("at least {} mm²", cx.param(&META, "far")),
                    cx.param_source(&META, "far"),
                )
                .candidate();
        }
    }
    f.fix(
        "an array of 0.3 mm vias at a pitch of 1 to 1.2 mm in the pad, joined without thermal relief to planes on the \
         other layers",
    )
    .build()
}

impl Check for Lay33 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The exposed pads of each fitted part, with the plated holes in them and close by that lead to copper on another
    /// layer. Where the part is a linear regulator with a stated current, its heat and the resistance of the holes, of
    /// the dielectric and of the surface give how much warmer than its surroundings the pad gets: above `rise` it is a
    /// finding without a via and a candidate with some. Where the heat is not known, fewer vias than usual are a
    /// candidate.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let layout = board.layout();
        let mut out = Vec::new();
        for part in cx.components().filter(|p| cx.fitted(*p)) {
            let pads = exposed_pads_of(cx, layout, part);
            if pads.is_empty() {
                continue;
            }
            let Some(cooling) = cooling(cx, board, part, pads) else {
                continue;
            };
            let heat = linear_heat(cx, part);
            if let Some(fault) = Fault::of(cx, &cooling, heat.as_ref()) {
                out.push(finding(cx, layout, part, &cooling, &fault));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay33));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{design, fingerprints_with, report_with, with_project};
    use crate::{Report, run_with};
    use erc_model::layout::ZoneFill;
    use erc_model::pt_mm;

    #[test]
    fn resistances_of_an_2020() {
        // Table 1: a 12 mil via through 65 mil with half an ounce of copper has 261 °C/W
        let via = hole_resistance(0.165, 0.03048, 0.00175);
        assert!((via - 261.0).abs() < 3.0, "{via}");
        // A hole plated shut conducts over all of it
        let shut = hole_resistance(0.1, 0.01, 0.01);
        assert!((shut - 0.25 * 0.1 / (PI * 0.005 * 0.005)).abs() < 1e-6);
        // 1 cm² gives off 1 mW/°C on each face
        assert!((bare_conductance(1.0, &[]) - 0.002).abs() < 1e-12);
        // A pad of 1.68 mm over a plane at 0.2 mm
        let pad = 1.0 / bare_conductance(0.0282, &[(0.0282, 0.02)]);
        assert!((195.0..205.0).contains(&pad), "{pad}");
        // A plane under a small part of a large pour takes no more than that part gives
        let most = bare_conductance(30.0, &[(1.0, 0.02)]);
        assert!((0.17..0.20).contains(&most), "{most}");
        assert!((in_series(0.1, 0.1) - 0.05).abs() < 1e-12);
        assert_eq!(in_series(0.0, 0.0), 0.0);
    }

    /// The test board, changed by `change`
    fn changed(change: impl Fn(&mut Layout)) -> Report {
        let sheet = "lay-33_exposed_pads";
        let mut design = design(sheet);
        change(design.boards[0].layout.as_mut().unwrap());
        run_with(&[&Lay33], &design, &with_project(sheet)).unwrap()
    }

    // The ground planes cut down to 3 by 3 mm around one part: the vias of U2 and U5 lead to next to nothing.
    #[test]
    fn vias_into_small_copper() {
        for (part, x) in [("U2", 119.0), ("U5", 146.0)] {
            let report = changed(|layout| {
                for zone in &mut layout.zones {
                    let corners = [(-1.5, -1.5), (1.5, -1.5), (1.5, 1.5), (-1.5, 1.5)]
                        .map(|(dx, dy)| pt_mm(x + dx, 112.0 + dy));
                    zone.outline = corners.to_vec();
                    let layers: Vec<_> = zone.fills.iter().map(|f| f.layer.clone()).collect();
                    zone.fills = layers
                        .into_iter()
                        .filter_map(|layer| ZoneFill::new(layer, &corners))
                        .collect();
                }
            });
            let listed = format!("LAY-33:part {part}");
            let names = report.candidates.iter().map(|f| f.fingerprint_names());
            assert!(names.into_iter().any(|n| n == listed), "{part}");
        }
    }

    // U5 has room for an array of 4 in its pad of 1.7 mm, and the box around the pad turned by 45° would hold 9
    #[test]
    fn a_turned_pad_has_the_same_room() {
        let layout = design("lay-33_exposed_pads")
            .boards
            .remove(0)
            .layout
            .unwrap();
        let pad = layout
            .pads
            .iter()
            .find(|p| p.number == "9" && p.kind == "smd");
        let mut pad = pad.unwrap().clone();
        assert_eq!(places(size_of(&pad)), 4);
        pad.rotation = 45.0;
        assert_eq!(places(size_of(&pad)), 4);
    }

    #[test]
    fn room_for_an_array() {
        assert_eq!(places(pt_mm(1.68, 1.68)), 4);
        assert_eq!(places(pt_mm(0.8, 0.8)), 1);
        assert_eq!(places(pt_mm(3.4, 5.0)), 20);
    }

    // No via: U1, a regulator with 0.85 W of heat, and U4, a driver whose heat is not known. U3 has one via for 2 W.
    // Right: five vias under U2, five plated holes of the footprint under U5, and U6, which turns 85 mW into heat.
    #[test]
    fn exposed_pads_without_vias() {
        let sheet = "lay-33_exposed_pads";
        let opts = with_project(sheet);
        let found = fingerprints_with(&Lay33, sheet, &opts);
        assert_eq!(
            found,
            ["LAY-33:part U1", "LAY-33:part U3", "LAY-33:part U4"]
        );
        let report = report_with(&Lay33, sheet, &opts);
        let ruled: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(ruled, ["LAY-33:part U1"]);
    }
}
