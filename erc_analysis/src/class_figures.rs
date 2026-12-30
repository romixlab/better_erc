//! The class figure table (CFG-8): which figures of the part data a stage of a [chain](crate::chain) has, what each
//! says about the reading, how it is referred to the converter, and how the stages combine on it.
//!
//! A figure's key is the same for every part of a class, so a check needs no rule for a pair of parts: it takes the
//! [`contributions`] of all stages, each a share of the converter's full scale, and compares them.
//!
//! | Quantity | What it is | How stages combine |
//! |---|---|---|
//! | [`Quantity::Error`] | how far the reading is off before a calibration | sum, the worst case |
//! | [`Quantity::Drift`] | how far it moves per kelvin | sum, the worst case |
//! | [`Quantity::Noise`] | how far it wanders within 10 s, from peak to peak (0.1 Hz to 10 Hz) | root of the sum of squares |
//!
//! A stage that has no figure for a quantity in this table adds nothing to it. A stage whose part data lacks one that
//! it should have gives a contribution that is not [complete](Contribution::complete), or none.

use crate::chain::{Chain, Path, Stage, StageKind, Way};
use crate::passive_tech::PassiveTech;
use erc_model::PartId;
use erc_model::part_data::{Figure, PartEntry};
use erc_model::passive::PassiveParam;
use erc_model::view::View;
use std::collections::BTreeMap;

/// The peak-to-peak value of a noise of 1 RMS, which it stays within for 99.9 % of the time
const PEAKS_OF_RMS: f64 = 6.6;

/// What a figure says about the reading
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quantity {
    /// The error before a calibration, a share of full scale
    Error,
    /// The change of that error, a share of full scale per kelvin
    Drift,
    /// The noise from 0.1 Hz to 10 Hz, from peak to peak, a share of full scale
    Noise,
}

impl Quantity {
    pub const ALL: [Quantity; 3] = [Quantity::Error, Quantity::Drift, Quantity::Noise];

    /// The contributions of several stages together
    pub fn combine(self, shares: impl IntoIterator<Item = f64>) -> f64 {
        let shares = shares.into_iter();
        match self {
            Quantity::Error | Quantity::Drift => shares.sum(),
            Quantity::Noise => shares.map(|s| s * s).sum::<f64>().sqrt(),
        }
    }
}

/// How a figure is referred to the converter
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Referred {
    /// Volts at the stage's input: times its noise gain and the gains behind it, over the reference voltage
    Input,
    /// The same for a noise given as RMS
    InputRms,
    /// A share of the signal, which it is of full scale too
    Share,
}

/// One figure of a class of stage
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassFigure {
    pub stage: StageKind,
    pub quantity: Quantity,
    /// The key in the part data
    pub figure: &'static str,
    pub referred: Referred,
    /// Another figure that says all of the quantity by itself, where the part data has it
    pub instead: Option<&'static str>,
}

const fn row(
    stage: StageKind,
    quantity: Quantity,
    figure: &'static str,
    referred: Referred,
) -> ClassFigure {
    ClassFigure {
        stage,
        quantity,
        figure,
        referred,
        instead: None,
    }
}

const fn unless(instead: &'static str, row: ClassFigure) -> ClassFigure {
    ClassFigure {
        instead: Some(instead),
        ..row
    }
}

/// The figures of each class of stage. The passives of a stage have their tolerance and temperature coefficient, which
/// [`crate::passive_tech`] knows, not the part data.
pub const CLASS_FIGURES: &[ClassFigure] = &[
    row(
        StageKind::Converter,
        Quantity::Error,
        "adc_error",
        Referred::Share,
    ),
    unless(
        "adc_error",
        row(
            StageKind::Converter,
            Quantity::Error,
            "gain_error",
            Referred::Share,
        ),
    ),
    unless(
        "adc_error",
        row(
            StageKind::Converter,
            Quantity::Error,
            "offset_voltage",
            Referred::Input,
        ),
    ),
    row(
        StageKind::Converter,
        Quantity::Drift,
        "gain_drift",
        Referred::Share,
    ),
    row(
        StageKind::Converter,
        Quantity::Drift,
        "offset_drift",
        Referred::Input,
    ),
    row(
        StageKind::Converter,
        Quantity::Noise,
        "adc_noise",
        Referred::InputRms,
    ),
    row(
        StageKind::Amplifier,
        Quantity::Error,
        "offset_voltage",
        Referred::Input,
    ),
    row(
        StageKind::Amplifier,
        Quantity::Drift,
        "offset_drift",
        Referred::Input,
    ),
    row(
        StageKind::Amplifier,
        Quantity::Noise,
        "noise_low_frequency",
        Referred::Input,
    ),
    row(
        StageKind::SenseAmplifier,
        Quantity::Error,
        "gain_error",
        Referred::Share,
    ),
    row(
        StageKind::SenseAmplifier,
        Quantity::Error,
        "offset_voltage",
        Referred::Input,
    ),
    row(
        StageKind::SenseAmplifier,
        Quantity::Drift,
        "gain_drift",
        Referred::Share,
    ),
    row(
        StageKind::SenseAmplifier,
        Quantity::Drift,
        "offset_drift",
        Referred::Input,
    ),
    row(
        StageKind::SenseAmplifier,
        Quantity::Noise,
        "noise_low_frequency",
        Referred::Input,
    ),
    row(
        StageKind::Reference,
        Quantity::Error,
        "reference_error",
        Referred::Share,
    ),
    row(
        StageKind::Reference,
        Quantity::Drift,
        "reference_drift",
        Referred::Share,
    ),
    row(
        StageKind::Reference,
        Quantity::Noise,
        "reference_noise",
        Referred::Share,
    ),
];

/// The figures of a class of stage for a quantity that count for a part with this data
fn rows<'d>(
    stage: StageKind,
    quantity: Quantity,
    figures: &'d BTreeMap<String, Figure>,
) -> impl Iterator<Item = &'static ClassFigure> + 'd {
    CLASS_FIGURES
        .iter()
        .filter(move |row| row.stage == stage && row.quantity == quantity)
        .filter(move |row| match row.instead {
            // The figure that says it all is alone where there is one, and not asked for where there is none
            Some(all) => !figures.contains_key(all),
            None => row.figure != "adc_error" || figures.contains_key(row.figure),
        })
}

/// Where in a chain a contribution comes from
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Converter,
    /// The stage with this index on that way, from the converter back
    Stage(Way, usize),
}

/// A figure that a contribution was computed from
#[derive(Clone, Debug, PartialEq)]
pub struct Used {
    pub part: PartId,
    pub figure: &'static str,
    /// The limit, else the typical value, in the unit of the figure
    pub value: f64,
    pub typical: bool,
    /// Its document, for a figure of the part data
    pub doc: Option<String>,
}

/// What one part, or the passives of one stage, add to one quantity
#[derive(Clone, Debug, PartialEq)]
pub struct Contribution {
    pub place: Place,
    /// The IC; `None` for the passives of the stage
    pub part: Option<PartId>,
    pub quantity: Quantity,
    /// The share of the converter's full scale, for [`Quantity::Drift`] per kelvin
    pub share: f64,
    /// Whether every figure of the table was there; otherwise the share is the least it can be
    pub complete: bool,
    /// Whether a typical value stands in for a limit that the datasheet does not give
    pub typical: bool,
    pub used: Vec<Used>,
}

/// What the stages of a chain and its converter add to the reading
pub fn contributions(
    chain: &Chain,
    view: View,
    data: &BTreeMap<PartId, PartEntry>,
    passives: &PassiveTech,
) -> Vec<Contribution> {
    let converter = view.board.pin(chain.sink.pin).part;
    let mut found = of_part(
        converter,
        StageKind::Converter,
        data,
        Place::Converter,
        |v| Some(v / chain.full_scale?),
    );
    for way in [Way::Signal, Way::Reference] {
        let path: &Path = chain.path(way);
        for (i, stage) in path.stages.iter().enumerate() {
            let place = Place::Stage(way, i);
            if let Some(part) = stage.part {
                let referred = |volts| chain.share_of_volts(way, i, volts);
                found.extend(of_part(part, stage.kind, data, place, referred));
            }
            found.extend(of_passives(stage, place, passives));
        }
    }
    found
}

/// The contributions of one IC. `referred` refers volts at its input to the converter.
fn of_part(
    part: PartId,
    kind: StageKind,
    data: &BTreeMap<PartId, PartEntry>,
    place: Place,
    referred: impl Fn(f64) -> Option<f64>,
) -> Vec<Contribution> {
    let Some(entry) = data.get(&part) else {
        return Vec::new();
    };
    let figures = &entry.data.figures;
    let mut found = Vec::new();
    for quantity in Quantity::ALL {
        let (mut shares, mut used, mut complete) = (Vec::new(), Vec::new(), true);
        for row in rows(kind, quantity, figures) {
            let read = figures.get(row.figure).and_then(|figure| {
                let value = figure.max.or(figure.typ)?.abs();
                let share = match row.referred {
                    Referred::Share => value,
                    Referred::Input => referred(value)?,
                    Referred::InputRms => referred(value * PEAKS_OF_RMS)?,
                };
                let used = Used {
                    part,
                    figure: row.figure,
                    value,
                    typical: figure.max.is_none(),
                    doc: Some(figure.doc.clone()),
                };
                Some((share, used))
            });
            match read {
                Some((share, figure)) => {
                    shares.push(share);
                    used.push(figure);
                }
                None => complete = false,
            }
        }
        if !used.is_empty() {
            found.push(Contribution {
                place,
                part: Some(part),
                quantity,
                share: quantity.combine(shares),
                complete,
                typical: used.iter().any(|u| u.typical),
                used,
            });
        }
    }
    found
}

/// What the tolerances and the temperature coefficients of the resistors of a stage add
fn of_passives(stage: &Stage, place: Place, passives: &PassiveTech) -> Vec<Contribution> {
    let tolerance = |part: PartId| Some(passives.get(part)?.tolerance_pct()? / 100.0);
    let coefficient = |part: PartId| {
        // Whichever order code is mounted
        let each = passives.get(part)?.each(PassiveParam::Tcr);
        let ppm: Vec<f64> = each
            .into_iter()
            .map(|s| Some(s?.value().band()?.widest()))
            .collect::<Option<_>>()?;
        Some(ppm.into_iter().reduce(f64::max)? * 1e-6)
    };
    let sum = |quantity: Quantity, figure: &'static str, read: &dyn Fn(PartId) -> Option<f64>| {
        let counted = || stage.passives.iter().filter(|p| p.weight > 0.0);
        let used: Vec<(f64, Used)> = counted()
            .filter_map(|p| {
                let value = read(p.part)?;
                let used = Used {
                    part: p.part,
                    figure,
                    value,
                    typical: false,
                    doc: None,
                };
                Some((value * p.weight, used))
            })
            .collect();
        (!used.is_empty()).then(|| Contribution {
            place,
            part: None,
            quantity,
            share: quantity.combine(used.iter().map(|(share, _)| *share)),
            complete: used.len() == counted().count(),
            typical: false,
            used: used.into_iter().map(|(_, used)| used).collect(),
        })
    };
    [
        sum(Quantity::Error, "tolerance", &tolerance),
        sum(Quantity::Drift, "tcr", &coefficient),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::Sink;
    use crate::power_states::tests::board;
    use erc_model::{NetId, PinId};
    use erc_parts::db::{BoardParts, FIGURES};

    const PARTS: &str = r#"[docs]
TEST = "Made up for this test"

[[part]]
name = "EXADC"
match = ["EXADC"]

[part.figures]
adc_error = { max = 2e-3, doc = "TEST p. 1" }
adc_noise = { min = 1e-6, max = 1e-5, doc = "TEST p. 1" }
gain_error = { max = 0.5, doc = "TEST p. 1" }
gain_drift = { typ = 1e-6, doc = "TEST p. 1" }

[[part]]
name = "EXOPA"
match = ["EXOPA"]

[part.figures]
offset_voltage = { typ = 1e-4, max = 1e-3, doc = "TEST p. 1" }
offset_drift = { typ = 1e-6, doc = "TEST p. 1" }

[[part]]
name = "EXREF"
match = ["EXREF"]

[part.figures]
reference_error = { max = 1e-3, doc = "TEST p. 1" }
reference_drift = { max = 1e-5, doc = "TEST p. 1" }
"#;

    #[test]
    fn every_figure_is_a_key_of_the_part_data() {
        for row in CLASS_FIGURES {
            for key in std::iter::once(row.figure).chain(row.instead) {
                assert!(FIGURES.iter().any(|f| f.key == key), "{key}");
            }
        }
    }

    #[test]
    fn errors_add_and_noise_adds_in_squares() {
        assert!((Quantity::Error.combine([3.0, 4.0]) - 7.0).abs() < 1e-12);
        assert!((Quantity::Drift.combine([3.0, 4.0]) - 7.0).abs() < 1e-12);
        assert!((Quantity::Noise.combine([3.0, 4.0]) - 5.0).abs() < 1e-12);
    }

    /// An op-amp at a gain of 10 before an ADC of 2 V full scale, with a reference
    fn chain(net: NetId, pin: PinId, op_amp: PartId, reference: PartId) -> Chain {
        let stage = |kind, part, gain| Stage {
            kind,
            part: Some(part),
            passives: Vec::new(),
            gain,
            noise_gain: gain,
            output: net,
        };
        let path = |stage| Path {
            stages: vec![stage],
            nets: vec![net],
        };
        Chain {
            sink: Sink {
                pin,
                reference: pin,
                reference_net: net,
            },
            signal: path(stage(StageKind::Amplifier, op_amp, Some(10.0))),
            reference: path(stage(StageKind::Reference, reference, None)),
            full_scale: Some(2.0),
            ratiometric: false,
        }
    }

    #[test]
    fn figures_referred_to_the_converter() {
        let pins: &[(&str, &str, &str)] = &[("A", "passive", "/A"), ("B", "passive", "/A")];
        let board = board(&[
            ("U1", "Test:EXADC", "EXADC", "", pins),
            ("U2", "Test:EXOPA", "EXOPA", "", pins),
            ("U3", "Test:EXREF", "EXREF", "", pins),
        ]);
        let view = board.view(None);
        let files = BTreeMap::from([("own.toml".to_owned(), PARTS.to_owned())]);
        let data = BoardParts::of(view, &files);
        assert!(data.errors.is_empty(), "{:?}", data.errors);
        let part = |designator: &str| board.part_by_designator(designator).unwrap();
        let pin = board.part(part("U1")).pins[0];
        let net = board.pin(pin).net.unwrap();
        let chain = chain(net, pin, part("U2"), part("U3"));
        let found = contributions(&chain, view, &data.entries, &PassiveTech::default());
        let of = |designator: &str, quantity: Quantity| {
            found
                .iter()
                .find(|c| c.part == Some(part(designator)) && c.quantity == quantity)
        };
        let share = |designator: &str, quantity: Quantity, wanted: f64| {
            let share = of(designator, quantity).unwrap().share;
            assert!(
                (share - wanted).abs() < 1e-6 * wanted,
                "{designator}: {share}"
            );
        };
        // The total error stands alone, the gain error beside it does not count
        share("U1", Quantity::Error, 2e-3);
        share("U1", Quantity::Noise, 6.6e-5 / 2.0);
        // 1 mV × 10 over 2 V, and 1 µV/K × 10 over 2 V
        share("U2", Quantity::Error, 5e-3);
        share("U2", Quantity::Drift, 5e-6);
        share("U3", Quantity::Error, 1e-3);
        share("U3", Quantity::Drift, 1e-5);
        assert_eq!(of("U2", Quantity::Noise), None);
        // The ADC's offset drift is not known, and the drift of the op-amp is typical
        assert!(!of("U1", Quantity::Drift).unwrap().complete);
        assert!(of("U2", Quantity::Drift).unwrap().typical);
        assert!(!of("U2", Quantity::Error).unwrap().typical);
    }
}
