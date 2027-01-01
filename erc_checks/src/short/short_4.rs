//! `SHORT-4` Power to ground through low-value resistors

use crate::losses::about;
use crate::meta::*;
use crate::rate::rate_2;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::{SeriesPath, series_paths};
use erc_analysis::package::{CaseSize, Package};
use erc_analysis::value::format_si;
use erc_model::passive::PassiveParam;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};

pub struct Short4;

static META: CheckMeta = CheckMeta {
    id: "SHORT-4",
    category: "SHORT",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "max_current",
            default: 0.05,
            unit: "A",
            doc: "the current a resistor path from a rail to ground may draw",
            choices: &[],
        },
        Param {
            name: "max_chain",
            default: 3.0,
            unit: "",
            doc: "the most resistors in series followed from a rail to a ground",
            choices: &[],
        },
    ],
};

/// What usual thick-film chip resistors are rated for, watts by imperial case code. An 0603 above
/// [`FULL_0603_OHMS_MAX`] has [`HIGH_OHM_0603_WATTS`].
const CHIP_WATTS: [(&str, f64); 9] = [
    ("01005", 0.03),
    ("0201", 0.05),
    ("0402", 0.1),
    ("0603", 0.125),
    ("0805", 0.25),
    ("1206", 0.25),
    ("1210", 0.5),
    ("2010", 0.75),
    ("2512", 1.0),
];

/// The highest resistance of an 0603 with the rating in [`CHIP_WATTS`], ohms: RK73B has 1.1 kΩ to 22 MΩ with less
const FULL_0603_OHMS_MAX: f64 = 1e3;

/// What an 0603 of more resistance is rated for, watts
const HIGH_OHM_0603_WATTS: f64 = 0.1;

/// The most power a resistor may take
struct Rated {
    watts: f64,
    source: Provenance,
}

/// The lowest rating stated for the order codes of a resistor, by the parts snapshot, its part data, its order code,
/// its `Power` field or its value (`1/4W`)
fn stated_rating(cx: &Ctx, part: PartId) -> Option<Rated> {
    let passive = cx.passive_tech().get(part)?;
    passive
        .each(PassiveParam::Power)
        .into_iter()
        .flatten()
        .filter_map(|s| {
            Some(Rated {
                watts: s.value().number()?,
                source: s.fact.source.clone(),
            })
        })
        .min_by(|a, b| a.watts.total_cmp(&b.watts))
}

/// What a chip resistor of the part's case size usually is rated for
fn usual_rating(cx: &Ctx, part: PartId) -> Option<Rated> {
    let package = Package::of(cx.board(), part)?;
    let code = CaseSize::parse(package.size?)?.code();
    let (_, usual) = CHIP_WATTS.iter().find(|(size, _)| *size == code)?;
    let high_ohm = cx
        .values()
        .get(part)
        .value
        .is_some_and(|ohms| ohms > FULL_0603_OHMS_MAX);
    let watts = if code == "0603" && high_ohm {
        HIGH_OHM_0603_WATTS
    } else {
        *usual
    };
    Some(Rated {
        watts,
        source: Provenance::Assumed {
            rule: format!(
                "a usual thick-film resistor in {code}: KOA RK73B, applications and ratings p. 2"
            ),
        },
    })
}

/// Whether something else than the path may carry current at a net between two of its resistors: a resistor beside the
/// next one, a zener or an LED. The current of the whole path is then not that of each resistor.
fn is_branched(cx: &Ctx, rail: NetId, path: &SeriesPath) -> bool {
    let b = cx.board();
    path.parts
        .iter()
        .flat_map(|p| &b.part(*p).pins)
        .filter_map(|q| b.pin(*q).net)
        .filter(|net| *net != rail && *net != path.end)
        .flat_map(|net| cx.conduction().edges_at(net))
        .any(|e| {
            let carries_none = matches!(
                e.element,
                Element::Capacitor(_)
                    | Element::Clamp
                    | Element::BodyDiode
                    | Element::Buffered
                    | Element::Isolated
                    | Element::Coupled
                    | Element::Inner
            );
            !carries_none && !path.parts.contains(&e.part)
        })
}

impl Check for Short4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Paths of fitted resistors in series from a rail to a ground (through signal nets, dividers included): a
    /// 0 Ω path is a dead short; with the rail's voltage, a path drawing more than `max_current`, or burning more
    /// than a resistor's power rating: the stated one, else the usual one of its case size.
    /// `RATE-2` has the power of a resistor that it reports by the parts snapshot.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let classes = cx.classes();
        let values = cx.values();
        let power = cx.power();
        let max_current = cx.param(&META, "max_current");
        let max_chain = cx.param(&META, "max_chain") as usize;
        let resistor = |p: PartId| {
            cx.fitted(p) && classes.get(p) == PartClass::Resistor && values.get(p).value.is_some()
        };
        let node = |n: NetId| !power.is_power_net(n) && !power.switching_nodes.contains(&n);
        let mut out = Vec::new();
        for (rail, r) in &power.rails {
            for path in series_paths(b, *rail, &resistor, &node, max_chain) {
                if !power.is_ground(path.end) {
                    continue;
                }
                let ohms: f64 = path.parts.iter().filter_map(|p| values.get(*p).value).sum();
                let volts = r.volts().map(f64::abs);
                let current = volts.map(|v| if ohms > 0.0 { v / ohms } else { f64::INFINITY });
                let over_current = current.is_some_and(|i| i > max_current);
                // The usual rating of a case size makes an estimate, so it is left out of a finding on the current
                let overheated: Vec<(PartId, Rated)> = match current {
                    Some(i) if i.is_finite() && !is_branched(cx, *rail, &path) => path
                        .parts
                        .iter()
                        .filter(|p| over_current || !rate_2::is_overloaded(cx, **p))
                        .filter_map(|p| {
                            let rated = stated_rating(cx, *p).or_else(|| {
                                (!over_current).then(|| usual_rating(cx, *p)).flatten()
                            })?;
                            (i * i * values.get(*p).value? > rated.watts).then_some((*p, rated))
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                if ohms > 0.0 && !over_current && overheated.is_empty() {
                    continue;
                }
                let names: Vec<&str> = path
                    .parts
                    .iter()
                    .map(|p| b.part(*p).designator.as_str())
                    .collect();
                let mut f = cx
                    .finding(&META)
                    .nets([*rail, path.end])
                    .parts(path.parts.iter().copied())
                    .fact(
                        "path resistance",
                        format_si(ohms, Unit::Ohm),
                        Provenance::Derived {
                            rule: "the Value fields along the path, in series".into(),
                        },
                    );
                let what = if ohms == 0.0 {
                    "a dead short".to_string()
                } else if let Some(i) = current {
                    format!(
                        "{} from {}",
                        format_si(i, Unit::Ampere),
                        format_si(volts.unwrap_or(0.0), Unit::Volt)
                    )
                } else {
                    unreachable!("a nonzero path is reported only with a current")
                };
                if let Some(v) = r.voltage.resolve() {
                    f = f.fact(
                        "rail voltage",
                        format_si(v.value, Unit::Volt),
                        v.source.clone(),
                    );
                }
                if over_current {
                    f = f.fact(
                        "max_current",
                        format_si(max_current, Unit::Ampere),
                        cx.param_source(&META, "max_current"),
                    );
                }
                let mut hot = String::new();
                for (p, rated) in &overheated {
                    let name = &b.part(*p).designator;
                    let watts =
                        current.unwrap_or(0.0).powi(2) * values.get(*p).value.unwrap_or(0.0);
                    let limit = format_si(rated.watts, Unit::Watt);
                    hot += &format!(
                        "; {name} dissipates {} and is rated for {limit}",
                        about(watts, Unit::Watt)
                    );
                    f = f.fact(format!("{name} rated power"), limit, rated.source.clone());
                }
                out.push(
                    f.message(format!(
                        "{} to {} through {} ({}): {what}{hot}",
                        b.net(*rail).name,
                        b.net(path.end).name,
                        names.join(", "),
                        format_si(ohms, Unit::Ohm)
                    ))
                    .fix("correct the value (10 for 10k?) or the wiring; size a real load for its current and power")
                    .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Short4));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_lock};

    #[test]
    fn low_resistance_to_ground() {
        // R8, 1k on 24 V, takes 0.58 W in an 0603, and R9 0.29 W on 0.25 W by its Power field. Right: R10, as R8 in a
        // 2512, R11 with no rating and no case size,
        // R12 with R13 and R14 in parallel behind it, 64 mW each. R15 and R16 in series take 0.14 W each in an 0603.
        assert_eq!(
            crate::testing::fingerprints(&super::Short4, "short-4_power_rating"),
            [
                "SHORT-4:net +24V|net GND|part R15|part R16",
                "SHORT-4:net +24V|net GND|part R8",
                "SHORT-4:net +24V|net GND|part R9",
            ]
        );
        assert_eq!(
            crate::testing::fingerprints(&super::Short4, "short-4_low_resistance"),
            [
                "SHORT-4:net +3V3|net GND|part R1",
                "SHORT-4:net +5V|net GND|part R3|part R4",
            ]
        );
    }

    #[test]
    fn rating_of_an_0603_by_its_value() {
        // R1, 1.2 kΩ on 12 V, takes 0.12 W and is rated for 0.1 W. Right: R2 (1 kΩ on 11 V takes 0.121 W of 0.125 W),
        // R3 (1.5 kΩ on 12 V takes 0.096 W)
        assert_eq!(
            crate::testing::fingerprints(&super::Short4, "short-4_rating_by_value"),
            ["SHORT-4:net +12V|net GND|part R1"]
        );
    }

    #[test]
    fn power_that_rate_2_reports() {
        // R1 and R7 take 250 mW at 50 mA; the parts snapshot rates them for 100 mW
        let name = "rate-2_resistor_power";
        let found = fingerprints_with(&super::Short4, name, &with_lock(name));
        assert!(found.is_empty(), "RATE-2 has them: {found:?}");
        assert_eq!(
            crate::testing::fingerprints(&super::Short4, name),
            [
                "SHORT-4:net +5V|net GND|part R1",
                "SHORT-4:net +5V|net GND|part R7",
            ]
        );
    }
}
