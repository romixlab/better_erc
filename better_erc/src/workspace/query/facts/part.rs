//! The ratings of a part beside what the board puts on it, what it is for, and where its units are.

use super::{quantity, title};
use crate::workspace::ItemRef;
use crate::workspace::query::{Named, On, Selection};
use erc_analysis::passive_tech::{Passive, PassiveKind, Stated};
use erc_analysis::pins::PinUse;
use erc_model::part_data::{Figure, PartEntry};
use erc_model::passive::{ParamKind, PassiveParam, PassiveValue, Technology};
use erc_model::{Fact, PartId, Provenance, Subject};
use erc_parts::db::FIGURES;
use erc_parts::lock::{FILE_NAME, FactValue};
use erc_parts::mpn::mpn_entries;

/// What is known of a part beside its fields and pins
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartFacts {
    /// The ratings that matter most for a part of its kind, known or not, then the others that a source states
    pub ratings: Vec<Rating>,
    /// What a passive is for (NET-23)
    pub roles: Vec<RoleFact>,
    /// Whether it is a kind of part that has roles: one without any then has none that berc knows
    pub has_roles: bool,
    /// Every unit with its number and the sheet it is on
    pub units: Vec<(u32, Named)>,
    /// The entry of the part database for it
    pub entry: Option<String>,
}

/// A rating or a figure of a part
#[derive(Clone, Debug, PartialEq)]
pub struct Rating {
    /// `Rated voltage`
    pub name: String,
    /// What it means; empty where the name says it
    pub help: String,
    /// The value in words with what states it; else what would make it known
    pub value: Result<Fact<String>, String>,
    /// What other sources say against it
    pub conflicts: Vec<Fact<String>>,
    /// What the board puts on it, or why berc cannot tell; `None` for a figure that nothing on the board is held against
    pub on_board: Option<Result<OnBoard, String>>,
}

/// What a part sees on the board, to hold against a rating
#[derive(Clone, Debug, PartialEq)]
pub struct OnBoard {
    /// `3.3 V`
    pub text: String,
    /// How it is known (`+3V3 (3.3 V) to GND (0 V)`)
    pub how: String,
    /// It is outside the rating
    pub is_outside: bool,
}

/// What a passive is for
#[derive(Clone, Debug, PartialEq)]
pub struct RoleFact {
    /// The role in words with the rule that gave it (`output capacitor`)
    pub role: Fact<String>,
    /// The pins it serves, or else the part
    pub serves: Vec<Named>,
}

impl Selection {
    /// What is known of the part `item` names; `None` when that is no part on a selected board
    pub fn part_facts(&self, item: &ItemRef) -> Option<PartFacts> {
        let (selected, Subject::Part(board, own)) = self.find(item)? else {
            return None;
        };
        let on = selected.circuit(board)?;
        let part = on.circuit.part(board, own)?;
        let units = selected.snapshot.design.board(board).part(own).units.iter();
        let units = units.map(|u| (u.unit, selected.sheet_named((board, u.sheet))));
        let mut units: Vec<(u32, Named)> = units.collect();
        units.sort_by_key(|(unit, _)| *unit);
        let analyses = &on.circuit.analyses;
        let roles = analyses.passive_roles.get(part).iter();
        Some(PartFacts {
            ratings: on.ratings(part),
            roles: roles
                .map(|fact| {
                    let given = &fact.value;
                    let pins = given.serves.iter().map(|pin| on.pin(*pin));
                    let mut serves: Vec<Named> = pins.collect();
                    if serves.is_empty() {
                        serves.extend(given.part.map(|part| on.part(part)));
                    }
                    RoleFact {
                        role: fact.clone().map(|a| a.role.name().to_owned()),
                        serves,
                    }
                })
                .collect(),
            has_roles: analyses.passive_tech.get(part).is_some(),
            units,
            entry: analyses
                .part_data
                .entries
                .get(&part)
                .map(|e| e.entry.clone()),
        })
    }
}

impl On<'_> {
    fn ratings(&self, part: PartId) -> Vec<Rating> {
        let analyses = &self.circuit.analyses;
        let mut out = match analyses.passive_tech.get(part) {
            Some(passive) => self.passive_ratings(part, passive),
            None => self.locked(part),
        };
        if let Some(entry) = analyses.part_data.entries.get(&part) {
            for (key, figure) in &entry.data.figures {
                out.push(self.figure(part, entry, (key, figure)));
            }
        }
        out
    }

    /// The parameters of a passive: those a person asks for first, known or not, then every other one stated
    fn passive_ratings(&self, part: PartId, passive: &Passive) -> Vec<Rating> {
        use PassiveParam as P;
        let first: &[P] = match passive.kind {
            PassiveKind::Resistor => &[P::Power, P::WorkingVoltage, P::Tolerance, P::Technology],
            PassiveKind::Thermistor => &[P::NtcB, P::Power, P::Tolerance],
            PassiveKind::Capacitor => {
                &[P::RatedVoltage, P::Dielectric, P::Tolerance, P::Technology]
            }
            PassiveKind::Inductor => &[P::Isat, P::Irms, P::Dcr, P::Tolerance],
            PassiveKind::FerriteBead => &[P::Impedance, P::RatedCurrent, P::Dcr],
        };
        let others = P::all().filter(|p| !first.contains(p) && passive.best(*p).is_some());
        let all = first.iter().copied().chain(others);
        all.map(|param| {
            let best = passive.best(param);
            let what = match param {
                P::RatedVoltage | P::WorkingVoltage => Some(self.volts_across(part)),
                P::Power if passive.kind == PassiveKind::Resistor => Some(self.watts(part)),
                _ => None,
            };
            let limit = best.and_then(|s| s.value().number());
            Rating {
                name: title(param.name()),
                help: String::new(),
                value: best.map(stated).ok_or_else(|| would_tell(param)),
                conflicts: passive.conflicts(param).into_iter().map(stated).collect(),
                on_board: what.map(|what| {
                    let ((value, unit), how) = what?;
                    Ok(OnBoard {
                        text: quantity(value, unit),
                        how,
                        is_outside: limit.is_some_and(|limit| value > limit),
                    })
                }),
            }
        })
        .collect()
    }

    /// The voltage across a two-terminal part, as the rating checks have it
    fn volts_across(&self, part: PartId) -> Result<((f64, &'static str), String), String> {
        let across = self.circuit.analyses.electrical.across.get(&part);
        let across = across.ok_or(
            "The voltage across it is not known: a net of it is a signal, or a rail without a voltage. A Vworking \
             field states it",
        )?;
        Ok(((across.volts.value, "V"), across.how.clone()))
    }

    /// The power a resistor turns into heat with the whole voltage across it all the time
    fn watts(&self, part: PartId) -> Result<((f64, &'static str), String), String> {
        let ((volts, _), how) = self.volts_across(part)?;
        let ohms = self.circuit.analyses.values.get(part).value;
        let ohms = ohms.filter(|r| *r > 0.0);
        let ohms = ohms.ok_or("Its power is not known: its value does not read as a resistance")?;
        let how = format!("{how}, all the time, in {}", quantity(ohms, "Ω"));
        Ok(((volts * volts / ohms, "W"), how))
    }

    /// What the parts snapshot states of a part that is no passive; the analysis of the passives reads it for them
    fn locked(&self, part: PartId) -> Vec<Rating> {
        let Some(lock) = &self.circuit.analyses.lock else {
            return Vec::new();
        };
        let mut out: Vec<Rating> = Vec::new();
        for code in mpn_entries(self.circuit.view(), part) {
            let facts = lock.part_of(&code.key()).into_iter();
            for fact in facts.flat_map(|p| &p.facts) {
                let text = match &fact.value {
                    FactValue::Number { value, unit } => quantity(*value, unit),
                    FactValue::Tolerance { minus, plus, unit } => {
                        format!("+{} / -{}", quantity(*plus, unit), quantity(*minus, unit))
                    }
                    FactValue::Range { min, max, unit } => {
                        format!("{} to {}", quantity(*min, unit), quantity(*max, unit))
                    }
                    FactValue::Text { text } => text.clone(),
                };
                let source = Provenance::PartDb {
                    file: FILE_NAME.to_owned(),
                    entry: format!("{} {} ({})", code.mpn, fact.key, fact.source),
                };
                let value = Fact::new(text, source);
                let name = title(&fact.key);
                // Several order codes: the first one's value, and the others where they differ
                match out.iter_mut().find(|r| r.name == name) {
                    Some(known) if known.value.as_ref().is_ok_and(|v| v.value == value.value) => {}
                    Some(known) => known.conflicts.push(value),
                    None => out.push(Rating {
                        name,
                        help: String::new(),
                        value: Ok(value),
                        conflicts: Vec::new(),
                        on_board: None,
                    }),
                }
            }
        }
        out
    }

    /// A figure of the part database
    fn figure(&self, part: PartId, entry: &PartEntry, (key, figure): (&str, &Figure)) -> Rating {
        let spec = FIGURES.iter().find(|f| f.key == key);
        let unit = spec.map_or("", |f| f.unit);
        let of = |v: Option<f64>| v.map(|v| quantity(v, unit));
        let text = match (of(figure.min), of(figure.typ), of(figure.max)) {
            (Some(min), None, Some(max)) => format!("{min} to {max}"),
            (Some(min), Some(typ), Some(max)) => format!("{typ} ({min} to {max})"),
            (Some(min), Some(typ), None) => format!("{typ}, at least {min}"),
            (None, Some(typ), Some(max)) => format!("{typ}, at most {max}"),
            (Some(min), None, None) => format!("at least {min}"),
            (None, None, Some(max)) => format!("at most {max}"),
            (None, Some(typ), None) => format!("{typ}, typical"),
            (None, None, None) => String::new(),
        };
        let source = Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        };
        Rating {
            name: title(key),
            help: spec.map_or("", |f| f.doc).to_owned(),
            value: match text.is_empty() {
                true => Err("The part database names it without a number".to_owned()),
                false => Ok(Fact::new(text, source).with_note(figure.doc.clone())),
            },
            conflicts: Vec::new(),
            on_board: matches!(key, "vin" | "vin_abs_max").then(|| self.supplied(part, figure)),
        }
    }

    /// The highest voltage on the supply pins of a part, held against the range of its supply
    fn supplied(&self, part: PartId, figure: &Figure) -> Result<OnBoard, String> {
        let analyses = &self.circuit.analyses;
        let is_supply = |what| what == PinUse::Supply;
        let pins = analyses.pins.of_part(self.circuit.view(), part, is_supply);
        let nets = pins.filter_map(|pin| self.circuit.on().pin(pin).net);
        let known = nets.filter_map(|net| Some((net, self.voltage(net)?.0)));
        let highest = known.max_by(|(_, a), (_, b)| a.max.total_cmp(&b.max));
        let (net, span) = highest.ok_or("No supply pin of it is on a rail with a known voltage")?;
        Ok(OnBoard {
            text: quantity(span.max, "V"),
            how: format!("{}, at its highest", self.net(net).name),
            is_outside: figure.max.is_some_and(|max| span.max > max)
                || figure.min.is_some_and(|min| span.min < min),
        })
    }
}

/// A statement about a passive in words
fn stated(stated: &Stated) -> Fact<String> {
    let text = match (stated.value(), stated.param.kind()) {
        (PassiveValue::Number(n), ParamKind::Number(unit)) => quantity(*n, unit),
        (PassiveValue::Word(word), _) if stated.param == PassiveParam::Technology => {
            let known = Technology::from_name(word);
            known.map_or_else(|| word.clone(), |t| t.describe().to_owned())
        }
        (PassiveValue::Word(word), ParamKind::Word(_)) => word.replace('_', " "),
        (value, _) => value.to_string(),
    };
    stated.fact.clone().map(|_| text)
}

/// What would make a parameter known
fn would_tell(param: PassiveParam) -> String {
    let field = match param {
        PassiveParam::RatedVoltage => " or a Voltage field",
        PassiveParam::Power => " or a Power field",
        PassiveParam::Tolerance => " or a Tolerance field",
        PassiveParam::Dielectric => " or a Dielectric field",
        _ => "",
    };
    format!(
        "No source states it: an order code that the parts snapshot or a part file knows{field} would"
    )
}
