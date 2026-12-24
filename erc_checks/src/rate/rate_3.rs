//! `RATE-3` Shunt power above its rating

use super::rate_3_rating::RatedPower;
use crate::ana::shunts;
use crate::component::{SAME_REL, field};
use crate::losses::{Stated, about, net_current, parallel_current};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Unit};
use std::collections::BTreeSet;

pub struct Rate3;

static META: CheckMeta = CheckMeta {
    id: "RATE-3",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_shunt",
        default: 1.0,
        unit: "ohm",
        doc: "a resistor below this value is a current shunt",
        choices: &[],
    }],
};

/// The derating key of a resistor's power
const DERATING: &str = "resistor_p";

impl Check for Rate3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted resistor below `max_shunt` with a stated current through it and a power rating: rated power at
    /// least `derating.resistor_p` times I²R. A part with a `Pworking` field is `RATE-2`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let all = shunts(cx, cx.param(&META, "max_shunt"));
        all.iter()
            .filter(|shunt| field(cx, shunt.0, "Pworking").is_none())
            .filter_map(|shunt| judge(cx, *shunt, &all))
            .collect()
    }
}

/// A shunt with its two nets
type Shunt = (PartId, NetId, NetId);

/// The stated current of a supply through a shunt, and through those in parallel with it, and the share of it that
/// this part carries
fn supply_current(cx: &Ctx, shunt: Shunt, all: &[Shunt]) -> Option<(Stated, f64)> {
    let (part, a, b) = shunt;
    let siemens = |p: PartId| cx.values().get(p).value.map(f64::recip);
    let parallel: BTreeSet<PartId> = all
        .iter()
        .filter(|(_, x, y)| (*x, *y) == (a, b) || (*x, *y) == (b, a))
        .map(|(p, ..)| *p)
        .collect();
    let together: f64 = parallel.iter().map(|p| siemens(*p)).sum::<Option<f64>>()?;
    let own = siemens(part)?;
    let share = if parallel.len() > 1 {
        own / together
    } else {
        1.0
    };
    Some((parallel_current(cx, &parallel)?.stated, share))
}

/// The stated current through a shunt and the share of it that this part carries
fn current(cx: &Ctx, shunt: Shunt, all: &[Shunt]) -> Option<(Stated, f64)> {
    let (part, a, b) = shunt;
    let power = cx.power();
    let load = match (power.is_ground(a), power.is_ground(b)) {
        (false, false) => return supply_current(cx, shunt, all),
        (true, false) => b,
        (false, true) => a,
        (true, true) => return None,
    };
    // In the return of a load: its current goes to ground through all the shunts on the net
    let mut siemens = 0.0;
    let mut own = 0.0;
    for edge in cx.conduction().edges_at(load) {
        if !power.is_ground(edge.far(load)) {
            continue;
        }
        match edge.element {
            Element::Resistor(Some(ohms)) if ohms > 0.0 => {
                siemens += ohms.recip();
                if edge.part == part {
                    own += ohms.recip();
                }
            }
            Element::Resistor(_)
            | Element::Short
            | Element::Inductor
            | Element::Ferrite
            | Element::Fuse => return None,
            _ => {}
        }
    }
    (own > 0.0).then_some((net_current(cx, load)?, own / siemens))
}

fn judge(cx: &Ctx, shunt: Shunt, all: &[Shunt]) -> Option<Finding> {
    let part = shunt.0;
    let rated = RatedPower::of(cx, part)?;
    let ohms = cx.values().get(part).value?;
    let (stated, share) = current(cx, shunt, all)?;
    let amperes = stated.amperes * share;
    let watts = amperes * amperes * ohms;
    let factor = cx
        .derating()
        .get(DERATING)
        .expect("resistor_p is a derating key");
    if rated.watts * (1.0 + SAME_REL) >= factor * watts {
        return None;
    }
    let who = &cx.board().part(part).designator;
    let split = if share < 1.0 {
        format!("{} of ", about(amperes, Unit::Ampere))
    } else {
        String::new()
    };
    let limit = if watts > rated.watts {
        "above the".to_owned()
    } else {
        format!("and a margin of {factor}× does not fit the")
    };
    let finding = cx.finding(&META).part(part).message(format!(
        "shunt {who} ({}) carries {split}the {} and dissipates {}, {limit} {} it is rated for",
        format_si(ohms, Unit::Ohm),
        stated.describe(cx),
        about(watts, Unit::Watt),
        format_si(rated.watts, Unit::Watt),
    ));
    Some(
        rated
            .state(stated.state(cx, finding))
            .fact(
                format!("derating.{DERATING}"),
                factor,
                cx.derating().source(DERATING),
            )
            .input("ohms", ohms)
            .input("share", share)
            .input("factor", factor)
            .fix("a shunt with a higher power rating, or a lower resistance with more amplifier gain")
            .build(),
    )
}

inventory::submit!(Registered(&Rate3));

#[cfg(test)]
mod tests {
    use super::Rate3;
    use crate::testing::{fingerprints_with, with_lock, with_project};

    #[test]
    fn shunts_above_their_rating() {
        // R1 10 mΩ at 8 A: 0.64 W on 0.5 W by its Power field; R2 50 mΩ at 3 A in a ground return: 0.45 W on 0.5 W by
        // its MPN, below the margin; R3 and R4 share 8 A in a ground return, 0.16 W each on 0.25 W; R10 and R11 share
        // 20 A of a supply, 1 W each on 1 W. Right or not judged: R5 (10 mΩ at 3 A on 1 W), R6 (no stated current),
        // R7 (no rating), R8 (Pworking, RATE-2's), R12 and R13 (R10's circuit on 3 W)
        let name = "rate-3_shunt_power";
        let mut opts = with_lock(name);
        opts.config = with_project(name).config;
        let found = fingerprints_with(&Rate3, name, &opts);
        assert_eq!(
            found,
            [
                "RATE-3:part R1",
                "RATE-3:part R10",
                "RATE-3:part R11",
                "RATE-3:part R2",
                "RATE-3:part R3",
                "RATE-3:part R4"
            ],
            "{found:?}"
        );
    }
}
