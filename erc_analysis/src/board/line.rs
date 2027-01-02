//! A signal from one part to another, through the parts in series with it: its nets, its length with the vias and the
//! lengths inside the packages, its delay by layer, and how much two of them differ (LAY-28, LAY-29)

use super::graph::{BoardCopper, Node};
use super::path::{Leg, PS_PER_NM, Path};
use super::{copper::is_teardrop, distance};
use crate::conduction::{Conduction, Element};
use erc_model::layout::{LayerRole, PadId, Pt};
use erc_model::{Board, NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// How far the delay worked out for a layer may be off, as a share of it
const DELAY_ERROR: f64 = 0.1;

/// A part in series with a line
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Joint {
    pub part: PartId,
    /// The nets it joins, and its pin on each
    pub nets: [NetId; 2],
    pub pins: [PinId; 2],
}

/// The nets that parts in series make one signal of
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub nets: Vec<NetId>,
    pub joints: Vec<Joint>,
}

/// A net of a line, with the pads that the signal may enter and leave it by
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hop {
    pub net: NetId,
    pub from: Vec<PadId>,
    pub to: Vec<PadId>,
    /// The part in series that it leaves the net by; `None` at the end
    pub joint: Option<PartId>,
}

/// The way of a signal from one part to another
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// Net by net, each from the part it comes from to the next
    pub paths: Vec<Path>,
    /// The parts in series, between the paths
    pub joints: Vec<PartId>,
    /// Along the layers and inside the packages at both ends, nm; the vias are not in it
    pub length: f64,
    /// Through the vias, nm; `None` where the stackup does not state it
    pub height: Option<f64>,
    /// The delay on each layer, and in the vias and packages under `None`, ps; `None` without the stackup
    pub delays: Option<BTreeMap<Option<LayerRole>, f64>>,
    /// It goes through a zone that counts by its outline, or across a pour: how long it is there is not known
    pub vague: bool,
}

/// A place on a track of a way, and how far the other way is from it there
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Apart {
    /// From the start of the way, nm
    pub along: f64,
    pub at: Pt,
    /// To the nearest track of the other way on the same layer, middle to middle, nm; infinite where it has none
    pub off: f64,
}

/// How much longer the first of two ways is than the second, negative where it is shorter
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    /// With the vias, nm; `None` where the two go through different layers and the stackup does not state how far
    pub length: Option<f64>,
    /// ps
    pub delay: Option<f64>,
    /// What is sure of the delay, without its sign: a model of two layers is off by more than one of a single layer
    sure: Option<f64>,
    /// The delay of a nm of the first way, ps
    per_nm: f64,
}

/// The joint between two nets: a part that lets a signal through. `None` where none is fitted between them.
pub fn joint(conduction: &Conduction, from: NetId, to: NetId) -> Option<Joint> {
    let passes = |element: Element| {
        matches!(
            element,
            Element::Resistor(_)
                | Element::Capacitor(_)
                | Element::Inductor
                | Element::Ferrite
                | Element::Short
                | Element::Fuse
        )
    };
    let edge = conduction
        .edges_at(from)
        .find(|e| passes(e.element) && e.far(from) == to)?;
    Some(Joint {
        part: edge.part,
        nets: [from, to],
        pins: [edge.pin_at(from), edge.pin_at(to)],
    })
}

/// The lines that parts in series make of these nets, each net in one of them
pub fn lines(conduction: &Conduction, nets: &[NetId]) -> Vec<Line> {
    let mut left: BTreeSet<NetId> = nets.iter().copied().collect();
    let mut out = Vec::new();
    while let Some(first) = left.pop_first() {
        let mut line = Line {
            nets: vec![first],
            joints: Vec::new(),
        };
        let mut next = 0;
        while let Some(from) = line.nets.get(next).copied() {
            let joined: Vec<Joint> = left
                .iter()
                .filter_map(|to| joint(conduction, from, *to))
                .collect();
            for joint in joined {
                left.remove(&joint.nets[1]);
                line.nets.push(joint.nets[1]);
                line.joints.push(joint);
            }
            next += 1;
        }
        out.push(line);
    }
    out
}

/// The two lines that parts in series make of each differential pair, of its nets on either side of them. A pair is
/// joined to another one only where each of its two nets is: a resistor between the two lines joins nothing.
pub fn pairs(conduction: &Conduction, nets: &[[NetId; 2]]) -> Vec<[Line; 2]> {
    let mut left: VecDeque<[NetId; 2]> = nets.iter().copied().collect();
    let mut out = Vec::new();
    while let Some(first) = left.pop_front() {
        let mut two = first.map(|net| Line {
            nets: vec![net],
            joints: Vec::new(),
        });
        let mut next = 0;
        while let (Some(a), Some(b)) = (two[0].nets.get(next), two[1].nets.get(next)) {
            let (a, b) = (*a, *b);
            left.retain(|[c, d]| {
                // The names may call the lines the other way round beyond the parts
                let ways = [[*c, *d], [*d, *c]];
                let found = ways.iter().find_map(|[c, d]| {
                    Some([joint(conduction, a, *c)?, joint(conduction, b, *d)?])
                });
                if let Some(joints) = found {
                    for (line, joint) in two.iter_mut().zip(joints) {
                        line.nets.push(joint.nets[1]);
                        line.joints.push(joint);
                    }
                }
                found.is_none()
            });
            next += 1;
        }
        out.push(two);
    }
    out
}

impl Line {
    /// The parts on its nets, those in series with it left out
    pub fn parts(&self, board: &Board) -> BTreeSet<PartId> {
        let pins = self.nets.iter().flat_map(|n| &board.net(*n).pins);
        let mut out: BTreeSet<PartId> = pins.map(|p| board.pin(*p).part).collect();
        for joint in &self.joints {
            out.remove(&joint.part);
        }
        out
    }

    /// The nets from one part to another, over as few parts in series as there are; `None` where no pads of theirs
    /// are joined by it
    pub fn hops(
        &self,
        board: &Board,
        copper: &BoardCopper,
        from: PartId,
        to: PartId,
    ) -> Option<Vec<Hop>> {
        let pads = |net: NetId, part: PartId, pin: Option<PinId>| -> Vec<PadId> {
            let number = pin.map(|p| board.pin(p).number.as_str());
            let layout = copper.layout();
            let own = copper.pads_of(net).iter().copied();
            own.filter(|id| {
                let pad = layout.pad(*id);
                layout.footprint(pad.footprint).part == Some(part)
                    && number.is_none_or(|n| pad.number == n)
            })
            .collect()
        };
        // The joint each net is reached by
        let mut came: BTreeMap<NetId, Option<(Joint, NetId)>> = BTreeMap::new();
        let mut open: VecDeque<NetId> = VecDeque::new();
        for net in &self.nets {
            if !pads(*net, from, None).is_empty() {
                came.insert(*net, None);
                open.push_back(*net);
            }
        }
        let mut end = None;
        while let Some(net) = open.pop_front() {
            if !pads(net, to, None).is_empty() {
                end = Some(net);
                break;
            }
            for joint in &self.joints {
                let far = match joint.nets {
                    [a, b] if a == net => b,
                    [a, b] if b == net => a,
                    _ => continue,
                };
                if let std::collections::btree_map::Entry::Vacant(slot) = came.entry(far) {
                    slot.insert(Some((*joint, net)));
                    open.push_back(far);
                }
            }
        }
        let mut net = end?;
        let mut out = Vec::new();
        let (mut leaves, mut by) = (pads(net, to, None), None);
        loop {
            let pin_on = |joint: &Joint, net: NetId| joint.pins[usize::from(joint.nets[0] != net)];
            let before = came.get(&net).copied().flatten();
            let enters = match &before {
                Some((joint, _)) => pads(net, joint.part, Some(pin_on(joint, net))),
                None => pads(net, from, None),
            };
            out.push(Hop {
                net,
                from: enters,
                to: leaves,
                joint: by,
            });
            let Some((joint, last)) = before else { break };
            leaves = pads(last, joint.part, Some(pin_on(&joint, last)));
            by = Some(joint.part);
            net = last;
        }
        out.reverse();
        Some(out)
    }
}

impl BoardCopper<'_> {
    /// The way over these nets, on each the shortest between the pads that the signal may take (a USB-C receptacle has
    /// each line on two contacts); `None` where copper is missing on one of them
    pub fn way(&self, hops: &[Hop]) -> Option<Way> {
        let mut paths = Vec::new();
        for hop in hops {
            let all = hop
                .from
                .iter()
                .flat_map(|a| hop.to.iter().map(move |b| (*a, *b)));
            let all = all.filter_map(|(a, b)| self.path(hop.net, a, b));
            paths.push(all.min_by(|a, b| a.length.total_cmp(&b.length))?);
        }
        let inside = |pad: PadId| self.layout().pad(pad).details.die_length.unwrap_or(0) as f64;
        let packages = inside(paths.first()?.from) + inside(paths.last()?.to);
        let along: f64 = paths.iter().map(|p| p.length).sum();
        let height = paths.iter().map(Path::height).sum();
        let vague = paths.iter().any(|p| p.by_outline || self.is_poured(p));
        Some(Way {
            delays: self.delays(&paths, along, packages),
            joints: hops.iter().filter_map(|h| h.joint).collect(),
            paths,
            length: along + packages,
            height,
            vague,
        })
    }

    /// Whether a path leads over a pour that is no teardrop
    fn is_poured(&self, path: &Path) -> bool {
        let Some(copper) = self.net(path.net) else {
            return false;
        };
        path.nodes.iter().any(|(node, _)| {
            matches!(copper.nodes[*node], Node::Pour(i) if !is_teardrop(self.pours[i].zone))
        })
    }

    /// The delay by layer; `None` where the stackup lacks a figure. A package counts as fast as the tracks are on
    /// average.
    fn delays(
        &self,
        paths: &[Path],
        along: f64,
        packages: f64,
    ) -> Option<BTreeMap<Option<LayerRole>, f64>> {
        let mut out: BTreeMap<Option<LayerRole>, f64> = BTreeMap::new();
        for path in paths {
            let mut speeds = path.legs.iter().filter_map(|leg| match leg {
                Leg::Track { layer, width, .. } => Some((*layer, *width)),
                _ => None,
            });
            // Pads that touch have no track between them
            let Some((layer, width)) = speeds.next() else {
                continue;
            };
            let mut on = (layer, self.ps_per_nm(layer, width)?);
            for leg in &path.legs {
                let (at, ps) = match leg {
                    Leg::Track {
                        layer,
                        width,
                        places,
                    } => {
                        on = (*layer, self.ps_per_nm(*layer, *width)?);
                        let length = places.last()?.0 - places.first()?.0;
                        (Some(on.0), length * on.1)
                    }
                    // As fast as on the track before it, or after it at the start
                    Leg::Across { from, to, .. } => (Some(on.0), distance(*from, *to) * on.1),
                    Leg::Through {
                        from, to, height, ..
                    } => {
                        let er = self.epsilon_between(*from, *to)?;
                        (None, (*height)? * er.sqrt() * PS_PER_NM)
                    }
                };
                *out.entry(at).or_default() += ps;
            }
        }
        let tracks: f64 = out
            .iter()
            .filter(|(l, _)| l.is_some())
            .map(|(_, d)| d)
            .sum();
        if packages > 0.0 && along > 0.0 {
            *out.entry(None).or_default() += packages * tracks / along;
        }
        (!out.is_empty()).then_some(out)
    }
}

impl Way {
    /// How often it changes its layer
    pub fn holes(&self) -> usize {
        self.paths.iter().map(|p| p.holes().count()).sum()
    }

    /// With the vias where the stackup states their height, nm
    pub fn whole(&self) -> f64 {
        self.length + self.height.unwrap_or(0.0)
    }

    /// ps; `None` without the stackup
    pub fn delay(&self) -> Option<f64> {
        self.delays.as_ref().map(|d| d.values().sum())
    }

    /// How far from the start each of its paths begins, nm
    pub fn starts(&self) -> Vec<f64> {
        let mut along = 0.0;
        let begins = |path: &Path| {
            let start = along;
            along += path.length;
            start
        };
        self.paths.iter().map(begins).collect()
    }

    /// The places along its tracks, each with its layer and its distance from the start, nm
    fn places(&self) -> Vec<(LayerRole, f64, Pt)> {
        let mut out = Vec::new();
        for (path, start) in self.paths.iter().zip(self.starts()) {
            for leg in &path.legs {
                if let Leg::Track { layer, places, .. } = leg {
                    out.extend(
                        places
                            .iter()
                            .map(|(along, at)| (*layer, start + along, *at)),
                    );
                }
            }
        }
        out
    }

    /// How far along another way its place is that lies beside the place `along` this one, nm: what one of the two is
    /// longer by up to there is not in the way. `None` where one has no tracks.
    pub fn beside(&self, along: f64, other: &Way) -> Option<f64> {
        let own = self.places();
        let off = |place: &(LayerRole, f64, Pt)| (place.1 - along).abs();
        let (_, _, at) = own.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let theirs = other.places();
        let gap = |place: &(LayerRole, f64, Pt)| distance(place.2, *at);
        let nearest = theirs.iter().min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
        Some(nearest.1)
    }

    /// The places along its tracks, each with its distance from another way
    pub fn apart(&self, other: &Way) -> Vec<Apart> {
        let theirs = other.places();
        let nearest = |(layer, along, at): (LayerRole, f64, Pt)| Apart {
            along,
            at,
            off: theirs
                .iter()
                .filter(|t| t.0 == layer)
                .map(|t| distance(t.2, at))
                .fold(f64::INFINITY, f64::min),
        };
        self.places().into_iter().map(nearest).collect()
    }

    /// The layers between which its vias lead, the upper one first, sorted
    fn changes(&self) -> Vec<[LayerRole; 2]> {
        let mut out: Vec<[LayerRole; 2]> = self
            .paths
            .iter()
            .flat_map(Path::holes)
            .filter_map(|leg| match leg {
                Leg::Through { from, to, .. } => Some([*from.min(to), *from.max(to)]),
                _ => None,
            })
            .collect();
        out.sort_unstable();
        out
    }

    /// How much longer it is than another one
    pub fn difference(&self, other: &Way) -> Difference {
        let length = match (self.height, other.height) {
            (Some(a), Some(b)) => Some(self.length + a - other.length - b),
            // The same vias cancel out, however deep they are
            _ => (self.changes() == other.changes()).then_some(self.length - other.length),
        };
        let mut out = Difference {
            length,
            delay: None,
            sure: None,
            per_nm: 0.0,
        };
        if let (Some(a), Some(b)) = (&self.delays, &other.delays) {
            let layers: BTreeSet<Option<LayerRole>> = a.keys().chain(b.keys()).copied().collect();
            let on = |of: &BTreeMap<Option<LayerRole>, f64>, layer| {
                of.get(layer).copied().unwrap_or(0.0)
            };
            let (mut whole, mut moved) = (0.0_f64, 0.0_f64);
            for layer in &layers {
                let more = on(a, layer) - on(b, layer);
                whole += more;
                moved += more.abs();
            }
            out.delay = Some(whole);
            // On one layer an error of the model scales both ways alike; what one has on another layer is off by itself
            out.sure = Some((whole.abs() - DELAY_ERROR * (moved - whole.abs())).max(0.0));
            out.per_nm = a.values().sum::<f64>() / self.whole().max(1.0);
        }
        out
    }
}

impl Difference {
    /// By how much they differ as a length, without a sign, nm: by the delay where the stackup gives it, so that a
    /// faster layer counts
    pub fn nm(&self) -> Option<f64> {
        match self.delay {
            Some(ps) if self.per_nm > 0.0 => Some(ps.abs() / self.per_nm),
            _ => self.length.map(f64::abs),
        }
    }

    /// The least the two differ by, as a length, nm: by the delay where the stackup gives it. `None` where neither is
    /// known.
    pub fn least_nm(&self) -> Option<f64> {
        match self.sure {
            Some(ps) if self.per_nm > 0.0 => Some(ps / self.per_nm),
            _ => self.length.map(f64::abs),
        }
    }

    /// The least the two differ by, ps: without a stackup as if the signal ran at the speed of light
    pub fn least_ps(&self) -> Option<f64> {
        self.sure
            .or_else(|| self.length.map(|nm| nm.abs() * PS_PER_NM))
    }
}

/// The two ways of several that surely differ most, the longer one first, by index. `None` where no two compare.
pub fn widest(ways: &[Way]) -> Option<(usize, usize, Difference)> {
    let mut out: Option<(usize, usize, Difference)> = None;
    for (i, a) in ways.iter().enumerate() {
        for (j, b) in ways.iter().enumerate() {
            let found = a.difference(b);
            let is_longer = found.delay.or(found.length).is_some_and(|d| d > 0.0);
            let Some(least) = found.least_nm().filter(|_| i != j && is_longer) else {
                continue;
            };
            if out.is_none_or(|(_, _, last)| last.least_nm().is_none_or(|l| least > l)) {
                out = Some((i, j, found));
            }
        }
    }
    out
}
