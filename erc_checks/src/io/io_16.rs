//! `IO-16` Pull-up and pull-down both on one net

use super::net_pulls;
use crate::bkf::bkf_10::carries_supply;
use crate::meta::*;
use crate::text::designators;
use crate::usb::cc_path;
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::analog::is_analog_input;
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::connector::{TypeCPin, type_c_pins};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::{net_pins, net_pins_with_mated};
use erc_analysis::pins::PinUse;
use erc_analysis::pull::{Pull, Pulls};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Io16;

static META: CheckMeta = CheckMeta {
    id: "IO-16",
    category: "IO",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Values,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Io16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A signal net with a fitted resistor to a rail and another to a ground, unless the net or one series part
    /// away reaches an analog input by name or by the alternate chosen on the placed symbol (`FB`, `ADC`, `VREF`,
    /// `PA5/ADC1_IN5`, amplifier inputs), a pin of an op-amp, comparator, regulator or load switch (feedback, enable
    /// and UVLO thresholds are dividers on purpose), a [`sense_divider`], a divider whose pull-ups all come from
    /// rails above the supplies of its readers or from outside the board ([`above_readers`]), a CC line between two boards
    /// ([`cc_of_two_boards`]), a pull-up or pull-down that is a thermistor ([`thermistor_divider`]): a temperature
    /// sensor divider, made on purpose, or a net that no logic input reads ([`read_as_logic`]): a bias voltage; with the divided voltage where values and the rail's voltage are known
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut out = Vec::new();
        for net in (0..b.nets.len()).map(NetId::from_index) {
            if power.is_power_net(net) {
                continue;
            }
            let p = net_pulls(cx, net);
            if p.up.is_empty() || p.down.is_empty() {
                continue;
            }
            let mut reach = vec![net];
            reach.extend(
                series_neighbours(cx.view(), cx.classes(), power, net)
                    .into_iter()
                    .map(|(_, n)| n),
            );
            let analog = reach.iter().flat_map(|n| net_pins(b, *n)).any(|pin| {
                let p = b.pin(pin);
                let class = cx.classes().get(p.part);
                cx.fitted(p.part)
                    && (p.function_texts().any(is_analog_input)
                        || matches!(
                            class,
                            PartClass::Opamp
                                | PartClass::Comparator
                                | PartClass::Regulator { .. }
                                | PartClass::LoadSwitch
                        ))
            });
            if analog
                || sense_divider(cx, net, &p.up)
                || above_readers(cx, &reach, &p)
                || thermistor_divider(cx, &p)
                || cc_of_two_boards(cx, net, &p)
                || !read_as_logic(cx, net, &reach)
            {
                continue;
            }
            let mut f = cx.finding(&META).net(net).parts(p.parts());
            let mut level = String::new();
            let parallel = |rs: &[Pull]| -> Option<f64> {
                rs.iter()
                    .map(|r| r.ohms(cx.classes(), cx.values()).filter(|v| *v > 0.0))
                    .try_fold(0.0, |g, v| v.map(|v| g + 1.0 / v))
                    .map(|g| 1.0 / g)
            };
            let rails: Vec<f64> = p.up.iter().filter_map(|r| power.volts(r.to)).collect();
            if let (Some(ru), Some(rd), Some(v)) =
                (parallel(&p.up), parallel(&p.down), rails.first())
                && rails.len() == p.up.len()
                && rails.iter().all(|x| (x - v).abs() < 1e-9)
            {
                let mid = v * rd / (ru + rd);
                level = format!(": the net sits at {}", format_si(mid, Unit::Volt));
                f = f.fact(
                    "divided voltage",
                    format_si(mid, Unit::Volt),
                    erc_model::Provenance::Derived {
                        rule: "IO-16: rail voltage × Rdown / (Rup + Rdown)".into(),
                    },
                );
            }
            out.push(
                f.message(format!(
                    "{} has a pull-up ({}) and a pull-down ({}){level}, neither level clean",
                    b.net(net).name,
                    designators(cx, p.up.iter().map(|r| r.part)),
                    designators(cx, p.down.iter().map(|r| r.part))
                ))
                .fix("remove one, or make one of them DNP for a strap option")
                .build(),
            );
        }
        out
    }
}

/// Whether something may read the net as a logic level: a pin on `reach` (the net and the nets one series part away), or
/// an IC's pin that the signal gets to through more resistors, transistors and switches
fn read_as_logic(cx: &Ctx, net: NetId, reach: &[NetId]) -> bool {
    let b = cx.board();
    let read = |net: NetId, accept: &dyn Fn(PinId) -> bool| net_pins(b, net).any(accept);
    reach.iter().any(|n| read(*n, &|pin| may_read(cx, pin)))
        || cx
            .conduction()
            .reach(cx.power(), net, Mode::Logic, Limits::default())
            .iter()
            .filter(|path| !cx.power().is_power_net(path.end))
            .any(|path| {
                read(path.end, &|pin| {
                    cx.classes().get(b.pin(pin).part).is_ic() && may_read(cx, pin)
                })
            })
}

/// Whether a pin may be a logic input: an IC's pin that is not known to be analog or a supply, a transistor's gate or
/// base, a pin of a part of no known kind, or a contact of a connector to a device that has a supply. A connector
/// without one leads to a passive part such as a sensor element, unless the project file says that the device has its
/// own (`own_supply`).
fn may_read(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    if !cx.fitted(part) {
        return false;
    }
    let what = cx.pins().what(pin);
    match cx.classes().get(part) {
        PartClass::Connector { .. } => {
            let who = cx.board().part(part).designator.as_str();
            let stated = cx.config().connectors.get(who).and_then(|c| c.own_supply);
            stated.unwrap_or(false) || carries_supply(cx, part, &BTreeSet::new())
        }
        PartClass::Resistor
        | PartClass::Thermistor { .. }
        | PartClass::Capacitor { .. }
        | PartClass::Inductor
        | PartClass::FerriteBead
        | PartClass::Diode { .. }
        | PartClass::TestPoint
        | PartClass::Switch { .. }
        | PartClass::Relay
        | PartClass::Motor
        | PartClass::Solenoid
        | PartClass::Crystal
        | PartClass::Fuse { .. }
        | PartClass::Battery
        | PartClass::Transformer
        | PartClass::NetTie
        | PartClass::Jumper
        | PartClass::Fiducial
        | PartClass::MountingHole
        // An op-amp's or a comparator's inputs are analog
        | PartClass::Opamp
        | PartClass::Comparator => false,
        _ => !matches!(
            what,
            Some(
                PinUse::AnalogInput
                    | PinUse::AnalogOutput
                    | PinUse::Sense
                    | PinUse::Reference
                    | PinUse::Supply
                    | PinUse::Ground
                    | PinUse::PowerOutput
                    | PinUse::InternalSupply
                    | PinUse::ExposedPad
                    | PinUse::NoConnect
                    | PinUse::Drain
                    | PinUse::Source
                    | PinUse::Collector
                    | PinUse::Emitter
            )
        ),
    }
}

/// Whether a fitted diode clamps `net` to a rail none of the pull-ups go to (anode on the net, cathode on the rail),
/// and no pull-up's rail is known to sit at or below that rail: the pull-ups and pull-downs bring a higher rail down
/// to the reader's level, a sense divider (VBUS detect)
fn sense_divider(cx: &Ctx, net: NetId, ups: &[Pull]) -> bool {
    let b = cx.board();
    let power = cx.power();
    let side = |part: PartId, names: &[&str]| {
        b.part(part)
            .pins
            .iter()
            .map(|p| b.pin(*p))
            .find(|p| names.iter().any(|n| p.name.eq_ignore_ascii_case(n)))
            .and_then(|p| p.net)
    };
    net_pins(b, net).any(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        if !cx.fitted(part) || !class.is_diode() || class.is_led() {
            return false;
        }
        let (Some(anode), Some(clamp)) =
            (side(part, &["A", "ANODE"]), side(part, &["K", "CATHODE"]))
        else {
            return false;
        };
        anode == net
            && power.is_rail(clamp)
            && ups.iter().all(|u| {
                u.to != clamp
                    && match (power.volts(u.to), power.volts(clamp)) {
                        (Some(up), Some(down)) => up > down,
                        _ => true,
                    }
            })
    })
}

/// Whether every pull-up comes from a rail above the highest rail any reader of the net sits on: the fitted parts
/// with a pin on `reach`, two-terminal passives and the pulls left out, each with a pin on a rail of known voltage
/// (an IC's supply, a module header's 3.3 V pin). Such a pull-up alone would drive the input past its supply, so
/// the pull-down is what makes it work: the pair scales a higher rail down to be measured (12 V into an ADC), not a
/// logic level. A rail of unknown voltage counts when only connectors bring it and no reader is supplied from it,
/// directly or through the parts that [`same_supply`] follows: an input supply or VBUS being measured. A reader
/// with no rail of known voltage leaves the IO voltage unknown, and the check stays.
fn above_readers(cx: &Ctx, reach: &[NetId], p: &Pulls) -> bool {
    let b = cx.board();
    let power = cx.power();
    let pulls: BTreeSet<PartId> = p.parts().collect();
    let readers: BTreeSet<PartId> = reach
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .map(|pin| b.pin(pin).part)
        .filter(|part| {
            let class = cx.classes().get(*part);
            cx.fitted(*part)
                && !pulls.contains(part)
                && !(class.is_resistor()
                    || class.is_capacitor()
                    || class.is_diode()
                    || matches!(class, PartClass::Inductor | PartClass::FerriteBead))
        })
        .collect();
    let supply = |part: PartId| {
        b.part(part)
            .pins
            .iter()
            .filter_map(|pin| b.pin(*pin).net)
            .filter(|n| power.is_rail(*n))
            .filter_map(|n| power.volts(n))
            .reduce(f64::max)
    };
    let Some(io) = readers
        .iter()
        .map(|r| supply(*r))
        .try_fold(f64::NEG_INFINITY, |m, v| v.map(|v| m.max(v)))
    else {
        return false;
    };
    let measured_from_outside = |rail: NetId| {
        let sources = cx.feeds().sources_on(rail);
        !sources.is_empty()
            && sources.iter().all(|s| s.kind == SourceKind::Connector)
            && !same_supply(cx, rail)
                .into_iter()
                .flat_map(|net| net_pins(b, net))
                .any(|pin| readers.contains(&b.pin(pin).part))
    };
    !readers.is_empty()
        && p.up.iter().all(|u| match power.volts(u.to) {
            Some(v) => v > io + 1e-6,
            None => measured_from_outside(u.to),
        })
}

/// The rails at about the voltage of `rail`, itself among them: behind ferrites, fuses, jumpers, switches, small
/// resistors, and an inductor or a diode. Not behind both of these: an inductor and a diode make a boost converter,
/// whose output is another voltage
fn same_supply(cx: &Ctx, rail: NetId) -> BTreeSet<NetId> {
    let behind = |filter: LinkKind| {
        let pass = move |link: &Link| match link.kind {
            LinkKind::Resistor => link.ohms.is_some_and(|r| r <= MAX_FEED_OHMS),
            LinkKind::Transistor => false,
            LinkKind::Inductor | LinkKind::Diode => link.kind == filter,
            LinkKind::Ferrite
            | LinkKind::Fuse
            | LinkKind::Switch
            | LinkKind::Jumper
            | LinkKind::NetTie
            | LinkKind::Internal => true,
        };
        cx.feeds().reach([rail], &pass)
    };
    let mut out: BTreeSet<NetId> = [LinkKind::Inductor, LinkKind::Diode]
        .into_iter()
        .flat_map(|filter| behind(filter).into_keys())
        .filter(|net| cx.power().is_rail(*net))
        .collect();
    out.insert(rail);
    out
}

/// Whether a pull-up or pull-down of the divider is a thermistor (NTC or PTC): the divider measures temperature on
/// purpose, not an accidental strap
fn thermistor_divider(cx: &Ctx, p: &Pulls) -> bool {
    p.up.iter()
        .chain(&p.down)
        .any(|pull| cx.classes().get(pull.part).is_thermistor())
}

/// Whether `net` is a CC line through a mated Type-C connector with its pull-ups on one board and its pull-downs on the
/// other: the source's Rp and the sink's Rd, a divider that USB Type-C asks for
fn cc_of_two_boards(cx: &Ctx, net: NetId, p: &Pulls) -> bool {
    let b = cx.board();
    let line = cc_path(cx, net);
    let mated_cc = line
        .iter()
        .flat_map(|n| net_pins_with_mated(b, *n))
        .any(|pin| {
            let part = b.pin(pin).part;
            cx.classes().get(part) == PartClass::Mated
                && [TypeCPin::Cc1, TypeCPin::Cc2]
                    .iter()
                    .any(|cc| type_c_pins(b, part, *cc).contains(&pin))
        });
    // A linked board's parts carry its name in front (`adapter/R1`)
    let boards = |pulls: &[Pull]| -> BTreeSet<Option<&str>> {
        pulls
            .iter()
            .map(|r| b.part(r.part).designator.rsplit_once('/').map(|d| d.0))
            .collect()
    };
    mated_cc && boards(&p.up).is_disjoint(&boards(&p.down))
}

inventory::submit!(Registered(&Io16));

#[cfg(test)]
mod tests {
    #[test]
    fn pull_up_and_down() {
        let found = crate::testing::fingerprints(&super::Io16, "io-16_pull_up_and_down");
        assert_eq!(found, ["IO-16:net /BOOT|part R1|part R2"], "{found:?}");
    }

    #[test]
    fn chosen_adc_alternate_is_a_sense_divider() {
        let found = crate::testing::fingerprints(&super::Io16, "io-16_adc_alternate");
        assert_eq!(found, ["IO-16:net /LEVEL_B|part R3|part R4"], "{found:?}");
    }

    #[test]
    fn divider_from_a_rail_above_its_reader() {
        let found = crate::testing::fingerprints(&super::Io16, "io-16_high_rail_divider");
        assert_eq!(found, ["IO-16:net /BOOT_SEL|part R3|part R4"], "{found:?}");
    }

    /// U1 measures a supply of unknown voltage from J1; U2 runs its IO from the rail its strap is pulled to. U3 is
    /// supplied from the rail of its strap through a ferrite
    #[test]
    fn divider_from_a_supply_outside() {
        let found = crate::testing::fingerprints(&super::Io16, "io-16_outside_supply");
        assert_eq!(
            found,
            [
                "IO-16:net /MODE_STRAP|part R3|part R4",
                "IO-16:net /X_STRAP|part R5|part R6"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn sense_divider_with_clamp() {
        let found = crate::testing::fingerprints(&super::Io16, "io-16_sense_divider");
        assert_eq!(
            found,
            [
                "IO-16:net /SENSE_LOW|part R5|part R6",
                "IO-16:net /STRAP|part R3|part R4"
            ],
            "{found:?}"
        );
    }

    /// BIAS_1 goes to a piezo element on J1 and through R3 to the source of Q1, which shorts it out. MODE reaches the
    /// input of U1 through the channel of Q2, and J2 with a supply leads to a device that may read SEL
    #[test]
    fn bias_without_a_reader() {
        let found = crate::testing::fingerprints(&super::Io16, "io-16_bias_without_reader");
        assert_eq!(
            found,
            [
                "IO-16:net /MODE|part R5|part R6",
                "IO-16:net /SEL|part R7|part R8"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn cc_between_two_boards() {
        // The host's Rd (R1) and the adapter's Rp (adapter/R1) meet on CC1 through the mated connectors
        let found = crate::testing::fingerprints(&super::Io16, "conn-13_usb_c_flipped");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn thermistor_divider_is_a_sensor() {
        let found = crate::testing::fingerprints(&super::Io16, "io-16_thermistor_divider");
        assert_eq!(found, ["IO-16:net /PLAIN|part R2|part R3"], "{found:?}");
    }
}
