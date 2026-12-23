//! `PAS-12` Class 2 ceramic or polyester film in a high-dV/dt or high-AC-current position

use super::pasdiel::{Body, Unfit, capacitors, finding, listed, network, signal_ends, unfit};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::passive_role::PassiveRole;
use erc_model::passive::Technology;
use erc_model::{NetId, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas12;

static META: CheckMeta = CheckMeta {
    id: "PAS-12",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &["RATE-25"],
    params: &[Param {
        name: "swing",
        default: 30.0,
        unit: "V",
        doc: "the swing of a switched node from which the losses of its snubber capacitor matter; they grow with its square",
        choices: &[],
    }],
};

/// A rail and its voltage farthest from ground
#[derive(Clone)]
pub(crate) struct Level {
    pub net: NetId,
    pub volts: f64,
    pub source: Provenance,
}

/// What a node switches between: ground and the highest rail around it, or the lowest one, or from the one below
/// ground to the one above it, as in an inverting buck
#[derive(Clone)]
pub(crate) struct Swing {
    pub volts: f64,
    /// The rail below ground, then the one above it; at least one of them
    pub levels: Vec<Level>,
}

impl Swing {
    /// `None` when no rail is above or below ground
    fn between(levels: Vec<Level>) -> Option<Swing> {
        let (above, below): (Vec<Level>, Vec<Level>) = levels
            .into_iter()
            .filter(|l| l.volts != 0.0)
            .partition(|l| l.volts > 0.0);
        let by_volts = |a: &Level, b: &Level| a.volts.total_cmp(&b.volts);
        let lowest = below.into_iter().min_by(by_volts);
        let highest = above.into_iter().max_by(by_volts);
        let levels: Vec<Level> = lowest.into_iter().chain(highest).collect();
        (!levels.is_empty()).then(|| Swing {
            volts: levels.iter().map(|l| l.volts.abs()).sum(),
            levels,
        })
    }

    pub(crate) fn nets(&self) -> impl Iterator<Item = NetId> + '_ {
        self.levels.iter().map(|l| l.net)
    }

    /// `of +48V`, `from -12V to +24V`
    pub(crate) fn rails(&self, cx: &Ctx) -> String {
        let names: Vec<&str> = self
            .nets()
            .map(|n| cx.board().net(n).name.as_str())
            .collect();
        match names[..] {
            [low, high] => format!("from {low} to {high}"),
            _ => format!("of {}", names.concat()),
        }
    }
}

impl Check for Pas12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The snubber capacitors at nodes that switch a high voltage, when one of their order codes is a class 2 or 3
    /// ceramic or polyester film: one finding for each network
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let least = cx.param(&META, "swing");
        let mut circuits: BTreeMap<NetId, (Swing, Vec<Unfit>)> = BTreeMap::new();
        for edge in snubbers(cx) {
            let Some(net) = signal_ends(cx, edge).first().copied() else {
                continue;
            };
            let Some(swing) = swing(cx, edge).filter(|s| s.volts >= least) else {
                continue;
            };
            let Some(unfit) = unfit(cx, edge.part, is_lossy) else {
                continue;
            };
            let (_, found) = circuits
                .entry(network(cx, net))
                .or_insert_with(|| (swing, Vec::new()));
            if found.iter().all(|u| u.part != unfit.part) {
                found.push(unfit);
            }
        }
        circuits
            .values()
            .map(|(swing, unfit)| report(cx, swing, unfit))
            .collect()
    }
}

fn report(cx: &Ctx, swing: &Swing, unfit: &[Unfit]) -> Finding {
    let (is, a) = if unfit.len() == 1 {
        ("is", "a snubber capacitor")
    } else {
        ("are", "snubber capacitors")
    };
    let f = finding(cx, &META, unfit)
        .related_nets(swing.nets())
        .message(format!(
            "{} {is} {a} at a node that switches the {:.0} V {} or more: the losses of such a dielectric heat it, and its capacitance falls with the voltage",
            listed(cx, unfit),
            swing.volts,
            swing.rails(cx),
        ))
        .input("swing", swing.volts);
    swing
        .levels
        .iter()
        .fold(f, |f, level| {
            f.fact(
                format!("{} voltage", cx.board().net(level.net).name),
                format!("{:.1} V", level.volts),
                level.source.clone(),
            )
        })
        .fix("a C0G (NP0) ceramic of the voltage rating, or a polypropylene film capacitor")
        .build()
}

/// Class 2 and 3 ceramics and polyester film: their losses are many times those of C0G and polypropylene
fn is_lossy(body: &Body) -> bool {
    body.is_ferroelectric() || body.technology == Some(Technology::FilmPet)
}

/// The capacitors that damp a switching node
pub(crate) fn snubbers<'c>(cx: &'c Ctx) -> impl Iterator<Item = &'c Edge> {
    capacitors(cx).filter(move |edge| {
        cx.passive_roles()
            .get(edge.part)
            .iter()
            .any(|f| f.value.role == PassiveRole::Snubber && f.value.pins == edge.pins)
    })
}

/// The parts of the snubbers
pub(super) fn snubber_parts(cx: &Ctx) -> BTreeSet<PartId> {
    snubbers(cx).map(|e| e.part).collect()
}

/// What the node of a snubber switches: the rails of the converter whose node it is, on the other side of the snubber,
/// or behind an inductor. A transformer adds to it, so it is the least the node swings.
pub(crate) fn swing(cx: &Ctx, edge: &Edge) -> Option<Swing> {
    let levels: Vec<Level> = rails_around(cx, edge)
        .into_iter()
        .filter_map(|net| {
            let voltage = cx.power_tree().voltage(net)?;
            let span = voltage.value.0;
            Some(Level {
                net,
                volts: if span.max > 0.0 { span.max } else { span.min },
                source: voltage.source.clone(),
            })
        })
        .collect();
    Swing::between(levels)
}

fn rails_around(cx: &Ctx, edge: &Edge) -> BTreeSet<NetId> {
    let graph = cx.conduction();
    let mut ends = BTreeSet::from([edge.a, edge.b]);
    for net in signal_ends(cx, edge) {
        for resistor in graph.edges_at(net) {
            if matches!(resistor.element, Element::Resistor(_)) {
                ends.insert(resistor.far(net));
            }
        }
    }
    let mut rails = ends.clone();
    for net in ends.iter().filter(|n| !cx.power().is_power_net(**n)) {
        for converter in &cx.power_tree().converters {
            if converter.switch_node == Some(*net) {
                rails.extend(&converter.inputs);
                rails.extend(converter.output);
            }
        }
        for inductor in graph.edges_at(*net) {
            if inductor.element == Element::Inductor {
                rails.insert(inductor.far(*net));
            }
        }
    }
    rails.retain(|n| !cx.power().is_ground(*n));
    rails
}

inventory::submit!(Registered(&Pas12));

#[cfg(test)]
mod tests {
    use super::{Level, Swing};
    use erc_model::{NetId, Provenance};

    #[test]
    fn snubbers() {
        // C1: X7R at 48 V; C4: its second order code is X7R; C5: from 24 V to -12 V. Right: C2 (C0G), C3 (12 V), C6
        // (from 12 V to -15 V)
        let found = crate::testing::fingerprints(&super::Pas12, "pas-12_snubbers");
        assert_eq!(
            found,
            ["PAS-12:part C1", "PAS-12:part C4", "PAS-12:part C5"],
            "{found:?}"
        );
    }

    #[test]
    fn swings() {
        let swing = |volts: &[f64]| {
            let level = |(i, volts): (usize, &f64)| Level {
                net: NetId::from_index(i),
                volts: *volts,
                source: Provenance::Derived {
                    rule: "a test".to_owned(),
                },
            };
            Swing::between(volts.iter().enumerate().map(level).collect())
                .map(|s| (s.volts, s.nets().map(NetId::index).collect::<Vec<_>>()))
        };
        assert_eq!(swing(&[5.0, 48.0]), Some((48.0, vec![1])));
        assert_eq!(swing(&[24.0, -12.0]), Some((36.0, vec![1, 0])));
        assert_eq!(swing(&[-48.0, -5.0]), Some((48.0, vec![0])));
        assert_eq!(swing(&[0.0]), None);
    }
}
