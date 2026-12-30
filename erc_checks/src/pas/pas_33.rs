//! `PAS-33` Inductor self-resonance below the frequencies it blocks

use super::paspower_circuit::{joined, order_code, switches};
use crate::losses::about;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::rail::rail_switching::Frequency;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::PartClass;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::power_tree::Converter;
use erc_model::passive::PassiveParam;
use erc_model::system::primary_name;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Pas33;

static META: CheckMeta = CheckMeta {
    id: "PAS-33",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    // The voltages of the rails do not count, and a parts snapshot or the maker's series may state the self-resonance
    // in place of the part data
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[Param {
        name: "srf_share",
        default: 0.7,
        unit: "",
        doc: "the highest frequency an inductor blocks well, over its self-resonant frequency",
        choices: &[],
    }],
};

impl Check for Pas33 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The inductors that feed DC into a line with a signal, against the speed the project states for the line, and
    /// those that filter the input or the output of a switching converter, against its frequency
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let filters: BTreeSet<PartId> = [PassiveRole::BiasTee, PassiveRole::RailFilter]
            .into_iter()
            .flat_map(|role| cx.passive_roles().with_role(role))
            .map(|(part, _)| part)
            .filter(|part| cx.classes().get(*part) == PartClass::Inductor)
            .collect();
        filters
            .into_iter()
            .filter_map(|inductor| {
                let mut windings = cx
                    .conduction()
                    .edges
                    .iter()
                    .filter(|e| e.part == inductor && e.element == Element::Inductor);
                let winding = windings.next().filter(|_| windings.next().is_none())?;
                let blocked = signal(cx, winding).or_else(|| ripple(cx, winding))?;
                let low = resonances(cx, inductor, blocked.hertz());
                (!low.is_empty()).then(|| finding(cx, inductor, &blocked, &low))
            })
            .collect()
    }
}

/// What an inductor keeps from the other side
enum Blocked {
    /// The signal on a line that the inductor feeds, bits or cycles per second
    Signal {
        line: NetId,
        stated: NetId,
        rate: f64,
    },
    /// The ripple of a switching converter
    Ripple {
        converter: PartId,
        frequency: Frequency,
    },
}

impl Blocked {
    /// The lowest frequency that the inductor must block. The project states a bit rate or a clock: bits that
    /// alternate make half the rate, so that a clock is judged too mildly and never too strictly.
    fn hertz(&self) -> f64 {
        match self {
            Blocked::Signal { rate, .. } => rate / 2.0,
            Blocked::Ripple { frequency, .. } => frequency.hertz,
        }
    }
}

/// The signal of a line at one end of an inductor from a rail: of the line itself, or behind the capacitor that
/// couples it
fn signal(cx: &Ctx, winding: &Edge) -> Option<Blocked> {
    let line = [winding.a, winding.b]
        .into_iter()
        .find(|net| !cx.power().is_power_net(*net))?;
    let behind = cx
        .conduction()
        .edges_at(line)
        .filter(|e| matches!(e.element, Element::Capacitor(_)))
        .map(|e| e.far(line))
        .filter(|net| !cx.power().is_power_net(*net));
    [line]
        .into_iter()
        .chain(behind)
        .filter_map(|net| Some((net, cx.project_net(net)?.speed?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(stated, rate)| Blocked::Signal { line, stated, rate })
}

/// The converter whose ripple an inductor between two rails keeps from the other one: the one that makes a rail, or
/// takes its power from the side away from a connector. `None` with converters on both sides.
fn ripple(cx: &Ctx, winding: &Edge) -> Option<Blocked> {
    let sides = [winding.a, winding.b].map(|net| joined(cx, net, 0.0, false));
    let at = |side: &BTreeSet<NetId>| -> Vec<&Converter> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| switches(c))
            .filter(|c| {
                let made = c.output.is_some_and(|net| side.contains(&net));
                made || c.power_input.is_some_and(|net| side.contains(&net))
            })
            .collect()
    };
    let [a, b] = [at(&sides[0]), at(&sides[1])];
    let found = match (a.is_empty(), b.is_empty()) {
        (false, true) => a,
        (true, false) => b,
        _ => return None,
    };
    // The slowest is the easiest to block; one of unknown frequency may be slower still
    let known: Option<Vec<Blocked>> = found
        .into_iter()
        .map(|c| {
            Some(Blocked::Ripple {
                converter: c.part,
                frequency: Frequency::of(cx, c.part)?,
            })
        })
        .collect();
    known?
        .into_iter()
        .min_by(|a, b| a.hertz().total_cmp(&b.hertz()))
}

/// The self-resonance of one order code
struct Resonance {
    code: Option<String>,
    hertz: f64,
    source: Provenance,
}

/// The order codes whose self-resonance is too low to block a frequency; one without a figure is left out
fn resonances(cx: &Ctx, inductor: PartId, blocked: f64) -> Vec<Resonance> {
    let Some(passive) = cx.passive_tech().get(inductor) else {
        return Vec::new();
    };
    let share = cx.param(&META, "srf_share");
    passive
        .each(PassiveParam::Srf)
        .into_iter()
        .flatten()
        .filter_map(|stated| {
            let hertz = stated.value().number()?;
            (blocked > hertz * share).then(|| Resonance {
                code: order_code(cx, inductor, stated).map(str::to_owned),
                hertz,
                source: stated.fact.source.clone(),
            })
        })
        .collect()
}

/// What the inductor does at the frequency it must block: above its resonance, or below but too close to it
fn outcome(blocked: &Blocked, low: &[Resonance]) -> &'static str {
    let above = low.iter().any(|r| blocked.hertz() >= r.hertz);
    match (blocked, above) {
        (Blocked::Signal { .. }, true) => {
            "there it loads the line as a capacitor instead of blocking the signal"
        }
        (Blocked::Signal { .. }, false) => {
            "too close, as the board's capacitance lowers the resonance, and above it the inductor loads the line as a capacitor"
        }
        (Blocked::Ripple { .. }, true) => "there and above it passes the ripple as a capacitor",
        (Blocked::Ripple { .. }, false) => {
            "too close, as the board's capacitance lowers the resonance, and above it the inductor passes the ripple as a capacitor"
        }
    }
}

fn finding(cx: &Ctx, inductor: PartId, blocked: &Blocked, low: &[Resonance]) -> Finding {
    let b = cx.board();
    let name = &b.part(inductor).designator;
    let hertz = |f: f64| about(f, Unit::Hertz);
    let label = |r: &Resonance| {
        r.code
            .as_ref()
            .map_or_else(|| name.clone(), |code| format!("{name} {code}"))
    };
    let resonate: Vec<String> = low
        .iter()
        .map(|r| {
            format!(
                "{} resonates with its own capacitance at {}",
                label(r),
                hertz(r.hertz)
            )
        })
        .collect();
    let resonate = and_list(&resonate);
    let what = match blocked {
        Blocked::Signal { line, .. } => format!(
            "{resonate} and feeds {}, whose signal reaches {}: {}",
            b.net(*line).name,
            hertz(blocked.hertz()),
            outcome(blocked, low),
        ),
        Blocked::Ripple { converter, .. } => format!(
            "{resonate} and is to keep back the ripple of {} at {}: {}",
            b.part(*converter).designator,
            hertz(blocked.hertz()),
            outcome(blocked, low),
        ),
    };
    let mut f = cx.finding(&META).part(inductor).message(what);
    f = match blocked {
        Blocked::Signal { line, stated, rate } => {
            let net = &b.net(*stated).name;
            let source = Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("nets.{}.speed", toml_key(primary_name(net))),
            };
            f.related_nets(BTreeSet::from([*line, *stated]))
                .fact(format!("{net} speed"), hertz(*rate), source)
                .input("speed", rate)
        }
        Blocked::Ripple {
            converter,
            frequency,
        } => frequency.state(cx, *converter, f.related_parts([*converter])),
    };
    for r in low {
        let label = label(r);
        f = f
            .fact(
                format!("{label} self-resonant frequency"),
                hertz(r.hertz),
                r.source.clone(),
            )
            .input(format!("{label} srf"), r.hertz);
    }
    f.input("srf_share", cx.param(&META, "srf_share"))
        .fix("an inductor whose self-resonant frequency is well above: a smaller inductance, a part made for high frequencies, or two different inductors in series")
        .build()
}

inventory::submit!(Registered(&Pas33));

#[cfg(test)]
mod tests {
    use super::{Blocked, Pas33, Resonance, outcome};
    use crate::testing::{fingerprints_of_with, with_project};
    use erc_model::{NetId, Provenance};

    #[test]
    fn a_signal_at_and_below_the_resonance() {
        let line = NetId::from_index(0);
        let blocked = Blocked::Signal {
            line,
            stated: line,
            rate: 100e6,
        };
        let at = |hertz: f64| {
            let rule = "test".to_owned();
            let source = Provenance::Assumed { rule };
            outcome(
                &blocked,
                &[Resonance {
                    code: None,
                    hertz,
                    source,
                }],
            )
        };
        assert!(at(20e6).starts_with("there it loads"), "{}", at(20e6));
        assert!(at(60e6).starts_with("too close"), "{}", at(60e6));
    }

    #[test]
    fn lines_on_a_board_without_rail_voltages() {
        let sheet =
            include_str!("../../../test_schematics/sources/pas-33_self_resonance.kicad_sch");
        let text = sheet.replace("+12V", "VIN").replace("+3V3", "VOUT");
        let opts = with_project("pas-33_self_resonance");
        let found = fingerprints_of_with(&Pas33, &text, &opts);
        for inductor in ["PAS-33:part L1", "PAS-33:part L7"] {
            assert!(found.iter().any(|f| f == inductor), "{found:?}");
        }
    }

    #[test]
    fn inductors_above_their_resonance() {
        // L1 (13 MHz) and L7 (20 MHz) feed lines of 100 Mbit/s, L3 (1.8 MHz) stands before the converter U3 of 2 MHz. Right or not
        // judged: L2 (130 MHz) on such a line, L4 (3.5 MHz) before U4, L5 (nothing states its resonance), L6 (13 MHz)
        // on a line without a stated speed, L31 and L41 (the inductors of the converters)
        let found = crate::testing::fingerprints(&super::Pas33, "pas-33_self_resonance");
        assert_eq!(
            found,
            ["PAS-33:part L1", "PAS-33:part L3", "PAS-33:part L7"],
            "{found:?}"
        );
    }
}
