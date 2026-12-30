//! `RATE-3` Shunt power above its rating

use super::rate_3_fault::{Fuse, fuse_before, is_limited};
use super::rate_3_rating::RatedPower;
use crate::ana::shunts;
use crate::component::{SAME_REL, field};
use crate::losses::{
    SeriesCurrent, Stated, about, assumed, hottest_ambient, net_current, parallel_current,
};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};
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
    params: &[
        Param {
            name: "max_shunt",
            default: 1.0,
            unit: "ohm",
            doc: "a resistor below this value is a current shunt",
            choices: &[],
        },
        Param {
            name: "zero_power",
            default: 155.0,
            unit: "°C",
            doc: "the ambient temperature at which the rated power of a shunt, which holds up to 70 °C, is down to nothing",
            choices: &[],
        },
    ],
};

/// The derating key of a resistor's power
const DERATING: &str = "resistor_p";

/// The ambient temperature up to which the rated power of a chip resistor holds, °C
const RATED_AT: f64 = 70.0;

impl Check for Rate3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted resistor below `max_shunt` with a stated current through it and a power rating: rated power at
    /// least `derating.resistor_p` times I²R, at least I²R at the hottest ambient, and at least what the current of a
    /// fuse in front makes of it, unless a controller at the shunt limits the current. A part with a `Pworking` field is `RATE-2`'s.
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

/// The current through a shunt
struct Through {
    /// Through this one and those in parallel with it
    stated: Stated,
    /// The share of it that this part carries
    share: f64,
    /// The net on the supply's side, for a shunt in series with a supply
    from: Option<NetId>,
}

/// The stated current of a supply through a shunt
fn supply_current(cx: &Ctx, shunt: Shunt, all: &[Shunt]) -> Option<Through> {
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
    let SeriesCurrent { stated, from, .. } = parallel_current(cx, &parallel)?;
    Some(Through {
        stated,
        share,
        from: Some(from),
    })
}

/// The stated current through a shunt
fn current(cx: &Ctx, shunt: Shunt, all: &[Shunt]) -> Option<Through> {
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
    (own > 0.0).then_some(Through {
        stated: net_current(cx, load)?,
        share: own / siemens,
        from: None,
    })
}

/// Why a shunt's rating is too low
enum Miss {
    /// Not `derating.resistor_p` times the dissipation
    Margin,
    /// Too low at the hottest ambient, where the rating is down to `watts`
    Hot {
        celsius: f64,
        ambient: Provenance,
        watts: f64,
    },
    /// Too low for the current that the fuse in front lets through for good
    Overload(Fuse),
}

/// The rated power at the hottest ambient of the project, when that is above the temperature the rating holds for
fn derated(cx: &Ctx, watts: f64) -> Option<Miss> {
    let (celsius, ambient) = hottest_ambient(cx).filter(|(celsius, _)| *celsius > RATED_AT)?;
    let zero = cx.param(&META, "zero_power");
    let left = if celsius < zero {
        (zero - celsius) / (zero - RATED_AT)
    } else {
        0.0
    };
    Some(Miss::Hot {
        celsius,
        ambient,
        watts: watts * left,
    })
}

/// What is wrong with the rating of a shunt, the margin at the stated current first
fn miss(cx: &Ctx, rated: f64, shunt: Shunt, through: &Through, factor: f64) -> Option<Miss> {
    let (part, one, other) = shunt;
    let ohms = cx.values().get(part).value?;
    let amperes = through.stated.amperes * through.share;
    let watts = amperes * amperes * ohms;
    if rated * (1.0 + SAME_REL) < factor * watts {
        return Some(Miss::Margin);
    }
    if let Some(hot) = derated(cx, rated)
        && matches!(hot, Miss::Hot { watts: left, .. } if left * (1.0 + SAME_REL) < watts)
    {
        return Some(hot);
    }
    if is_limited(cx, one, other) {
        return None;
    }
    let fuse = fuse_before(cx, through.from?)?;
    let most = fuse.amperes * through.share;
    (rated * (1.0 + SAME_REL) < most * most * ohms).then_some(Miss::Overload(fuse))
}

fn judge(cx: &Ctx, shunt: Shunt, all: &[Shunt]) -> Option<Finding> {
    let part = shunt.0;
    let rated = RatedPower::of(cx, part)?;
    let ohms = cx.values().get(part).value?;
    let through = current(cx, shunt, all)?;
    let factor = cx
        .derating()
        .get(DERATING)
        .expect("resistor_p is a derating key");
    let miss = miss(cx, rated.watts, shunt, &through, factor)?;
    let Through { stated, share, .. } = through;
    let amperes = stated.amperes * share;
    let watts = amperes * amperes * ohms;
    let who = &cx.board().part(part).designator;
    let split = |amperes: f64| {
        if share < 1.0 {
            format!("{} of ", about(amperes, Unit::Ampere))
        } else {
            String::new()
        }
    };
    let shown = format!("shunt {who} ({})", format_si(ohms, Unit::Ohm));
    let rating = format_si(rated.watts, Unit::Watt);
    let load = format!(
        "{shown} carries {}the {} and dissipates {}",
        split(amperes),
        stated.describe(cx),
        about(watts, Unit::Watt),
    );
    let message = match &miss {
        Miss::Margin if watts > rated.watts => {
            format!("{load}, above the {rating} it is rated for")
        }
        Miss::Margin => {
            format!("{load}, and a margin of {factor}× does not fit the {rating} it is rated for")
        }
        Miss::Hot { celsius, watts, .. } => format!(
            "{load}, and of the {rating} it is rated for up to {RATED_AT} °C about {} are left at {celsius} °C ambient",
            about(*watts, Unit::Watt),
        ),
        Miss::Overload(fuse) => {
            let most = fuse.amperes * share;
            format!(
                "{shown} can carry {}the {} that fuse {} lets through for good, and then dissipates {}, above the {rating} it is rated for",
                split(most),
                format_si(fuse.amperes, Unit::Ampere),
                cx.board().part(fuse.part).designator,
                about(most * most * ohms, Unit::Watt),
            )
        }
    };
    let finding = stated.state(cx, cx.finding(&META).part(part).message(message));
    let finding = rated.state(finding);
    let finding = match miss {
        Miss::Margin => finding,
        Miss::Hot {
            celsius, ambient, ..
        } => finding
            .fact("ambient", format!("{celsius} °C"), ambient)
            .fact(
                "no power left at",
                format!("{} °C", cx.param(&META, "zero_power")),
                assumed(cx, &META, "zero_power"),
            )
            .input("ambient", celsius)
            .input("zero_power", cx.param(&META, "zero_power")),
        Miss::Overload(fuse) => finding
            .related_parts([fuse.part])
            .fact(
                format!("{} carries", cx.board().part(fuse.part).designator),
                format_si(fuse.amperes, Unit::Ampere),
                fuse.source,
            )
            .input("fuse", fuse.amperes),
    };
    Some(
        finding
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

    #[test]
    fn overloads_and_heat() {
        // 10 mΩ of 0.5 W each. R1 carries 3 A behind a 10 A fuse: 1 W before that opens. Right: R2 (5 A behind a 5 A
        // fuse, 0.25 W), R3 (behind a 10 A fuse from a regulator of the board), R4 (4 A behind a 10 A fuse, at a
        // controller that drives the gate of Q1). R5 is R4 with nothing at the gate output
        let name = "rate-3_fault_current";
        let mut opts = with_project(name);
        let found = fingerprints_with(&Rate3, name, &opts);
        assert_eq!(found, ["RATE-3:part R1", "RATE-3:part R5"], "{found:?}");
        // At 120 °C 0.21 W of the 0.5 W are left
        opts.config.intent.ambient = Some((0.0, 120.0));
        let found = fingerprints_with(&Rate3, name, &opts);
        assert_eq!(
            found,
            ["RATE-3:part R1", "RATE-3:part R2", "RATE-3:part R5"],
            "{found:?}"
        );
    }
}
