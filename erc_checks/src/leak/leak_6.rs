//! `LEAK-6` Pull-up on a line held low in sleep

use crate::board_facts::{Budget, Damage, Fact, FactRules, Follows};
use crate::io::{drives, net_pulls};
use crate::meta::*;
use crate::project_file::nets::{SleepLevel, toml_key};
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pull::Pull;
use erc_analysis::supply::part_rails;
use erc_analysis::value::format_si;
use erc_model::part_data::PullSide;
use erc_model::system::primary_name;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Leak6;

static META: CheckMeta = CheckMeta {
    id: "LEAK-6",
    category: "LEAK",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    // The pin roles add the pulls inside parts: the resistors on the board are judged without them
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Project("nets.sleep"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_current",
        default: 50e-6,
        unit: "A",
        doc: "the current one pull resistor may carry while the product sleeps",
        choices: &[],
    }],
};

const FACTS: FactRules = FactRules {
    damage: Damage::Never("nothing on the board is stressed: the energy is what is lost"),
    follows: &[Follows::budget(
        Budget {
            param: "max_current",
            very_low: 5e-6,
            unlimited: Some(500e-6),
        },
        "how much a board may lose at rest depends on what supplies it",
    )],
};

/// A net with its voltage, and what that is from
struct Rail {
    net: NetId,
    volts: f64,
    source: Provenance,
}

fn rail(cx: &Ctx, net: NetId) -> Option<Rail> {
    cx.power_tree().voltage(net).map(|fact| Rail {
        net,
        volts: fact.value.0.nominal,
        source: fact.source.clone(),
    })
}

/// The rail whose voltage a line held high has: that of the parts that can drive it, when all have the same one
fn high_level(cx: &Ctx, net: NetId) -> Option<Rail> {
    let b = cx.board();
    let drivers: BTreeSet<PartId> = net_pins(b, net)
        .filter(|p| drives(cx, *p))
        .map(|p| b.pin(p).part)
        .collect();
    let mut rails = drivers
        .iter()
        .flat_map(|p| part_rails(cx.view(), cx.power(), *p))
        .filter_map(|n| rail(cx, n));
    let first = rails.next()?;
    rails.all(|r| r.volts == first.volts).then_some(first)
}

/// The finding for one pull, `None` when it draws little or a value is not known
fn judge(cx: &Ctx, net: NetId, sleep: SleepLevel, pull: &Pull) -> Option<Finding> {
    let b = cx.board();
    let ohms = pull
        .ohms(cx.classes(), cx.values())
        .filter(|ohms| *ohms > 0.0)?;
    let from = match sleep {
        SleepLevel::Low => rail(cx, pull.to),
        SleepLevel::High => high_level(cx, net),
    }?;
    let amperes = from.volts / ohms;
    let allowed = cx.budget(&META, "max_current", pull.part);
    if amperes <= allowed.reported {
        return None;
    }
    let (kind, other_way) = match sleep {
        SleepLevel::Low => ("pull-up", "down"),
        SleepLevel::High => ("pull-down", "up"),
    };
    let name = &b.net(net).name;
    let level = sleep.name();
    Some(
        cx.finding(&META)
            .net(net)
            .part(pull.part)
            .related_parts(pull.via)
            .related_nets([from.net, pull.to])
            .message(format!(
                "{name} is held {level} in sleep, and the {kind} {} ({}) carries {} all that time",
                designators(cx, pull.parts()),
                format_si(ohms, Unit::Ohm),
                format_si(amperes, Unit::Ampere),
            ))
            .fact(format!("level of {name} in sleep"), level, stated(cx, net))
            .fact(
                format!("{} voltage", b.net(from.net).name),
                format_si(from.volts, Unit::Volt),
                from.source,
            )
            .fact(
                "max_current",
                format_si(allowed.value, Unit::Ampere),
                allowed.source,
            )
            .follows(Fact::Supply, amperes <= allowed.value)
            .input("resistance", ohms)
            .fix(format!(
                "a higher resistance, a pull {other_way} instead, or firmware that leaves the line at the level of its pull"
            ))
            .build(),
    )
}

/// A resistor inside a part that pulls one of its control inputs
struct Inside {
    pin: PinId,
    ohms: f64,
    from: Rail,
    doc: Provenance,
}

/// The pulls inside parts that work against the level of a line in sleep. One of a controller is left out: its
/// firmware turns it on and off.
fn inside(cx: &Ctx, net: NetId, sleep: SleepLevel) -> Vec<Inside> {
    let b = cx.board();
    let against = match sleep {
        SleepLevel::Low => PullSide::Up,
        SleepLevel::High => PullSide::Down,
    };
    let pull = |pin: PinId| {
        let part = b.pin(pin).part;
        if !cx.fitted(part) || cx.classes().get(part).is_programmable() {
            return None;
        }
        let own = cx.pins().get(pin)?;
        // Of a strap or a data pin the pull may be there in reset only
        own.what.as_ref()?.value.runs_high()?;
        let pull = own.pull.as_ref().filter(|p| p.value.side == against)?;
        let figure = pull.value.ohms.as_ref()?;
        let from = match sleep {
            SleepLevel::Low => rail(cx, own.supply.as_ref()?.value),
            SleepLevel::High => high_level(cx, net),
        }?;
        Some(Inside {
            pin,
            ohms: figure.typ.or(figure.min).filter(|ohms| *ohms > 0.0)?,
            from,
            doc: pull.source.clone(),
        })
    };
    net_pins(b, net).filter_map(pull).collect()
}

/// The finding for a pull inside a part, `None` when it draws little
fn judge_inside(cx: &Ctx, net: NetId, sleep: SleepLevel, pull: Inside) -> Option<Finding> {
    let b = cx.board();
    let part = b.pin(pull.pin).part;
    let amperes = pull.from.volts / pull.ohms;
    let allowed = cx.budget(&META, "max_current", part);
    if amperes <= allowed.reported {
        return None;
    }
    let kind = match sleep {
        SleepLevel::Low => "pull-up",
        SleepLevel::High => "pull-down",
    };
    let (name, level) = (&b.net(net).name, sleep.name());
    let ohms = format_si(pull.ohms, Unit::Ohm);
    Some(
        cx.finding(&META)
            .net(net)
            .pin(pull.pin)
            .related_parts([part])
            .related_nets([pull.from.net])
            .message(format!(
                "{name} is held {level} in sleep, and the {kind} inside {} ({ohms}) carries {} all that time",
                pin_list(cx, &[pull.pin]),
                format_si(amperes, Unit::Ampere),
            ))
            .fact(format!("level of {name} in sleep"), level, stated(cx, net))
            .fact(format!("{kind} of {}", b.pin_name(pull.pin)), ohms, pull.doc)
            .fact(
                format!("{} voltage", b.net(pull.from.net).name),
                format_si(pull.from.volts, Unit::Volt),
                pull.from.source,
            )
            .fact(
                "max_current",
                format_si(allowed.value, Unit::Ampere),
                allowed.source,
            )
            .follows(Fact::Supply, amperes <= allowed.value)
            .input("resistance", pull.ohms)
            .fix("firmware that leaves the line at the level of the pull, or a supply of the part that is off in sleep")
            .build(),
    )
}

/// Where the project says at which level a net rests in sleep
fn stated(cx: &Ctx, net: NetId) -> Provenance {
    let name = primary_name(&cx.board().net(net).name);
    Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: format!("nets.{}.sleep", toml_key(name)),
    }
}

impl Check for Leak6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// The nets with a stated `sleep` level: each pull resistor to the opposite level, on the board or always there
    /// inside a part, with the current that the voltage across it drives
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for net in (0..cx.board().nets.len()).map(NetId::from_index) {
            let Some(sleep) = cx.project_net(net).and_then(|facts| facts.sleep) else {
                continue;
            };
            if cx.power().is_power_net(net) {
                continue;
            }
            let pulls = net_pulls(cx, net);
            let against = match sleep {
                SleepLevel::Low => &pulls.up,
                SleepLevel::High => &pulls.down,
            };
            out.extend(against.iter().filter_map(|p| judge(cx, net, sleep, p)));
            let inside = inside(cx, net, sleep).into_iter();
            out.extend(inside.filter_map(|pull| judge_inside(cx, net, sleep, pull)));
        }
        out
    }
}

inventory::submit!(Registered(&Leak6));

#[cfg(test)]
mod tests {
    #[test]
    fn pulls_against_the_sleep_level() {
        let found = crate::testing::fingerprints(&super::Leak6, "leak-6_pulls_in_sleep");
        assert_eq!(
            found,
            ["LEAK-6:net /EN_B|part R5", "LEAK-6:net /INT_A|part R1"],
            "{found:?}"
        );
    }

    #[test]
    fn runs_without_pin_roles() {
        assert!(!super::META.needs.contains(&crate::meta::Need::PinRoles));
    }

    #[test]
    fn pulls_inside_parts() {
        // The driver U2 pulls its sleep input down with 500 kΩ and the line rests high: 6.6 µA, above the 5 µA of a
        // board with very low leakage. Right: U3, whose line rests low
        let found = crate::testing::fingerprints(&super::Leak6, "leak-6_inner_pulls");
        assert_eq!(found, ["LEAK-6:net /DRV_ON|pin U2.1"], "{found:?}");
    }
}
