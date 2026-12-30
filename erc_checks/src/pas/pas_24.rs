//! `PAS-24` Resistor current noise above its share of the budget

use super::paspower_circuit::{joined, order_code};
use super::pasres_net::{Network, Purpose, networks};
use super::pasres_volts::volts;
use crate::losses::{about, assumed, datasheet};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::divider::Divider;
use erc_model::part_data::Figure;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

pub struct Pas24;

static META: CheckMeta = CheckMeta {
    id: "PAS-24",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "passive_share",
            default: 25.0,
            unit: "%",
            doc: "the share of the low-frequency noise of a part that the resistors in front of it may add",
            choices: &[],
        },
        Param {
            name: "thick_film_noise",
            default: 1.0,
            unit: "µV/V",
            doc: "the noise index of a thick film resistor for which no source states one",
            choices: &[],
        },
        Param {
            name: "thin_film_noise",
            default: 0.1,
            unit: "µV/V",
            doc: "the noise index of a thin film or metal film resistor for which no source states one",
            choices: &[],
        },
    ],
};

/// The band that low-frequency noise is given in, hertz
const BAND: (f64, f64) = (0.1, 10.0);

/// Four times the Boltzmann constant times 298 K, joules
const FOUR_KT: f64 = 4.0 * 1.380_649e-23 * 298.0;

impl Check for Pas24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The dividers in front of an ADC's inputs and reference whose part data states its low-frequency noise: the
    /// noise that the DC voltage makes in their resistors, at the tap, against a share of the ADC's own
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        networks(cx)
            .iter()
            .filter(|n| matches!(n.role, Purpose::Reference | Purpose::AdcInput))
            .filter_map(|network| {
                let own = own_noise(cx, network)?;
                let noise = Noise::of(cx, network)?;
                let allowed = own.1 * cx.param(&META, "passive_share") / 100.0;
                (noise.total > allowed).then(|| finding(cx, network, own, &noise, allowed))
            })
            .collect()
    }
}

/// The low-frequency noise of the part that reads a network, with its RMS value in volts
fn own_noise<'c>(cx: &'c Ctx, network: &Network) -> Option<(&'c Figure, f64)> {
    let figure = cx
        .part_data()
        .get(network.reader)?
        .data
        .figures
        .get("adc_noise_low_frequency")?;
    Some((figure, figure.typ.or(figure.max)?))
}

/// The noise index of one order code of a resistor, µV/V in a decade of frequency
struct Index {
    code: Option<String>,
    microvolts: f64,
    source: Provenance,
}

/// The highest noise index of a resistor's order codes. `None` when that of one is not known.
fn index(cx: &Ctx, resistor: PartId) -> Option<Index> {
    let passive = cx.passive_tech().get(resistor)?;
    let stated = passive.each(PassiveParam::NoiseIndex);
    passive
        .each(PassiveParam::Technology)
        .into_iter()
        .zip(stated)
        .map(|(made_of, stated)| {
            if let Some(stated) = stated {
                return Some(Index {
                    code: order_code(cx, resistor, stated).map(str::to_owned),
                    microvolts: stated.value().number()?,
                    source: stated.fact.source.clone(),
                });
            }
            let made_of = made_of?;
            let param = match made_of.technology()? {
                Technology::ThickFilm => "thick_film_noise",
                Technology::ThinFilm | Technology::MetalFilm => "thin_film_noise",
                _ => return None,
            };
            Some(Index {
                code: order_code(cx, resistor, made_of).map(str::to_owned),
                microvolts: cx.param(&META, param),
                source: assumed(cx, &META, param),
            })
        })
        .collect::<Option<Vec<Index>>>()?
        .into_iter()
        .max_by(|a, b| a.microvolts.total_cmp(&b.microvolts))
}

/// The current noise of a divider at its tap, RMS in volts
struct Noise {
    /// Of all resistors together
    total: f64,
    /// Of each resistor, with its index
    each: BTreeMap<PartId, (Index, f64)>,
    /// The voltage at the tap and what states the one it is divided from
    tap: f64,
    source: Provenance,
    /// The thermal noise of the divider in the same band
    thermal: f64,
}

impl Noise {
    fn of(cx: &Ctx, network: &Network) -> Option<Noise> {
        let divider = network.divider.as_ref()?;
        let (top, source) = volts(cx, divider.top.end)?;
        let tap = divider.tap_volts(top).abs();
        let high = BAND.1.min(corner(cx, network, divider)?);
        // The noise has the same power in each decade
        let decades = (high / BAND.0).log10().max(0.0);
        let each: BTreeMap<PartId, (Index, f64)> = network
            .resistors
            .iter()
            .map(|resistor| {
                let index = index(cx, *resistor)?;
                let share = index.microvolts * 1e-6 * decades.sqrt();
                let volts = tap * network.effect(*resistor) * share;
                Some((*resistor, (index, volts)))
            })
            .collect::<Option<_>>()?;
        let power: f64 = each.values().map(|(_, volts)| volts * volts).sum();
        Some(Noise {
            total: power.sqrt(),
            each,
            tap,
            source,
            thermal: (FOUR_KT * divider.source_ohms() * (high - BAND.0).max(0.0)).sqrt(),
        })
    }
}

/// The frequency above which capacitors to ground take the noise away from the pins that read a divider, hertz: those
/// at the tap, and those behind a resistor from the tap to the pin. `None` when one of them has no value; without one
/// there is no such frequency.
fn corner(cx: &Ctx, network: &Network, divider: &Divider) -> Option<f64> {
    let ohms = divider.source_ohms();
    let at_tap = pole(cx, divider.tap, ohms)?;
    let read = |net: NetId| {
        let mut pins = network.pins.iter();
        pins.any(|pin| cx.board().pin(*pin).net == Some(net))
    };
    let behind: Vec<f64> = divider
        .branches
        .iter()
        .filter(|leg| read(leg.end))
        .map(|leg| pole(cx, leg.end, ohms + leg.ohms()))
        .collect::<Option<_>>()?;
    // The pin with the least filter in front of it hears the most
    let least = behind.into_iter().reduce(f64::max);
    Some(match least {
        Some(least) if !read(divider.tap) => at_tap.min(least),
        _ => at_tap,
    })
}

/// The corner frequency of the capacitors from a net to ground with the resistance in front of them, hertz; infinite
/// without a capacitor, `None` when one has no value
fn pole(cx: &Ctx, net: NetId, ohms: f64) -> Option<f64> {
    let mut farads = 0.0;
    for net in joined(cx, net, 0.0, false) {
        for edge in cx.conduction().edges_at(net) {
            if let Element::Capacitor(value) = edge.element
                && cx.power().is_ground(edge.far(net))
            {
                farads += value?;
            }
        }
    }
    Some(if farads > 0.0 {
        1.0 / (TAU * ohms * farads)
    } else {
        f64::INFINITY
    })
}

fn finding(
    cx: &Ctx,
    network: &Network,
    (figure, own): (&Figure, f64),
    noise: &Noise,
    allowed: f64,
) -> Finding {
    let b = cx.board();
    let reader = &b.part(network.reader).designator;
    let micro = |v: f64| format!("{} RMS", about(v, Unit::Volt));
    let label = |part: PartId, index: &Index| {
        let name = &b.part(part).designator;
        index
            .code
            .as_ref()
            .map_or_else(|| name.clone(), |code| format!("{name} {code}"))
    };
    let resistors: Vec<String> = network
        .resistors
        .iter()
        .map(|part| b.part(*part).designator.clone())
        .collect();
    let mut f = cx
        .finding(&META)
        .parts(network.resistors.iter().copied())
        .related_parts([network.reader])
        .related_pins(network.pins.iter().copied())
        .message(format!(
            "{} of the {} of {reader} add {} of current noise at {} V DC, from 0.1 Hz to 10 Hz: more than the {} that {reader}'s own noise of {} leaves them",
            and_list(&resistors),
            network.role.name(false),
            micro(noise.total),
            (noise.tap * 100.0).round() / 100.0,
            micro(allowed),
            micro(own),
        ))
        .fact(
            format!("{reader} low-frequency noise"),
            micro(own),
            datasheet(figure),
        )
        .input("own noise", own)
        .fact(
            "passive_share",
            format!("{} %", cx.param(&META, "passive_share")),
            cx.param_source(&META, "passive_share"),
        )
        .input("passive_share", cx.param(&META, "passive_share"))
        .fact(
            "voltage at the tap",
            about(noise.tap, Unit::Volt),
            noise.source.clone(),
        )
        .input("tap", noise.tap)
        .fact(
            "thermal noise of the divider in the same band",
            micro(noise.thermal),
            Provenance::Derived {
                rule: "4kTRB at 25 °C".to_owned(),
            },
        );
    if let Some(source) = &network.assumed {
        f = f.fact(
            format!("{reader} reads the divider"),
            network.role.name(false),
            source.clone(),
        );
    }
    for (part, (index, volts)) in &noise.each {
        let label = label(*part, index);
        f = f
            .fact(
                format!("{label} noise index"),
                format!(
                    "{} µV/V per decade, {} at the tap",
                    index.microvolts,
                    micro(*volts)
                ),
                index.source.clone(),
            )
            .input(format!("{label} noise index"), index.microvolts);
    }
    // An assumed index may be ten times off, so what it decides is no verdict
    let stated = noise.each.values();
    let stated: f64 = stated
        .filter(|(index, _)| !index.source.is_estimate())
        .map(|(_, volts)| volts * volts)
        .sum();
    if stated.sqrt() <= allowed {
        f = f.candidate();
    }
    f.fix("thin film or metal film resistors, or a capacitor from the tap to ground that takes the noise away below 10 Hz")
        .build()
}

inventory::submit!(Registered(&Pas24));

#[cfg(test)]
mod tests {
    #[test]
    fn noisy_dividers() {
        // Thick film R1 and R2 make 2.5 V for the reference of an ADC of 1.9 µV of noise. Right or not judged: R3 and
        // R4 in thin film, R5 and R6 with 47 µF at the tap, R7 and R8 of unknown technology, R9 and R10 in front of
        // an MCU whose noise nothing states, R11 and R12 with 47 µF at the ADC, behind R13
        let found = crate::testing::fingerprints(&super::Pas24, "pas-24_current_noise");
        assert_eq!(found, ["PAS-24:part R1|part R2"], "{found:?}");
    }

    #[test]
    fn an_assumed_index_makes_a_candidate() {
        let mut options = crate::RunOptions::default();
        let report = |options: &crate::RunOptions| {
            crate::testing::report_with(&super::Pas24, "pas-24_current_noise", options)
        };
        let assumed = report(&options);
        assert!(assumed.findings.is_empty(), "{:?}", assumed.findings);
        assert_eq!(assumed.candidates.len(), 1, "{:?}", assumed.candidates);
        let params = &mut options.config.params;
        params.insert("PAS-24.thick_film_noise".into(), 1.0);
        let stated = report(&options);
        assert_eq!(stated.findings.len(), 1, "{:?}", stated.findings);
        assert!(stated.candidates.is_empty(), "{:?}", stated.candidates);
    }
}
