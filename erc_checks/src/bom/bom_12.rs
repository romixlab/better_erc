//! `BOM-12` Value field disagrees with the MPN

use crate::component::{
    self, Candidate, Dielectrics, Judged, RATING_ROUNDING_MAX, Ratings, SAME_REL, Stated,
    dielectric,
};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::PartClass;
use erc_analysis::passive_tech::{self, TechSource};
use erc_analysis::value::{PartValue, format_si};
use erc_model::passive::PassiveParam;
use erc_model::{PartId, Provenance, Subject, Unit, Written};

pub struct Bom12;

static META: CheckMeta = CheckMeta {
    id: "BOM-12",
    category: "BOM",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::PartsLock,
    ],
    overlaps: &[],
    params: &[RATING_ROUNDING_MAX],
};

/// The project's [`RATING_ROUNDING_MAX`], percent
pub(crate) fn rounding_max_pct(cx: &Ctx) -> f64 {
    cx.param(&META, RATING_ROUNDING_MAX.name)
}

impl Check for Bom12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every MPN of each fitted resistor, capacitor and inductor against what the part requires: its value (within
    /// the MPN's tolerance) and tolerance. And the part's display fields, the worst over its MPNs: `Voltage` and
    /// `Power` the lowest rating, as written or rounded at most [`RATING_ROUNDING_MAX`] apart, `Dielectric` the
    /// worst code; a part without the field is held to the board's `DEFAULT_*` text variable.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for p in component::fitted_sorted(cx) {
            let (key, unit) = match cx.classes().get(p) {
                PartClass::Resistor => ("resistance", Unit::Ohm),
                PartClass::Capacitor { .. } => ("capacitance", Unit::Farad),
                PartClass::Inductor => ("inductance", Unit::Henry),
                _ => continue,
            };
            let cands = component::read_candidates(cx, p);
            if cands.is_empty() {
                continue;
            }
            let reference = &cx.board().part(p).designator;
            let pv = cx.values().get(p);
            let wants = Wants::of(cx, p, reference, pv);
            let mut judged: Vec<Judged> = cands
                .iter()
                .map(|c| judge(c, &wants, reference, key, unit))
                .collect();
            let shown = Shown {
                cx,
                p,
                reference,
                cands: &cands,
            };
            for (stated, fact, u) in [
                (&wants.voltage, "rated_voltage", Unit::Volt),
                (&wants.power, "power", Unit::Watt),
            ] {
                if let Some((want, s)) = stated {
                    out.extend(shown.lowest(&mut judged, *want, s, fact, u));
                }
            }
            if let Some(s) = &wants.dielectric {
                out.extend(shown.worst_dielectric(&mut judged, s));
            }
            out.extend(component::report(
                cx,
                &META,
                p,
                judged,
                "correct the MPN to one of the part's value and tolerance",
            ));
        }
        out
    }
}

/// A part's display fields against its MPNs
struct Shown<'s, 'a, 'c> {
    cx: &'s Ctx<'a>,
    p: PartId,
    reference: &'s str,
    cands: &'s [Candidate<'c>],
}

impl Shown<'_, '_, '_> {
    /// A display finding on the field `name` of the part: it names the value to write
    fn finding(
        &self,
        name: &str,
        s: &Stated,
        message: String,
        facts: Vec<(String, String, Provenance)>,
    ) -> Finding {
        let mut f = self
            .cx
            .finding(&META)
            .part(self.p)
            .item(Subject::Part(self.cx.board_id, self.p), format!("{} {name}", self.reference))
            .message(message)
            .fix(format!(
                "write the {name} field as the finding says, or change the MPNs; the field states the worst of them"
            ))
            .fact(&s.from, &s.text, s.source.clone())
            .input(format!("{}.{}", self.reference, s.from), &s.text);
        for (n, v, src) in facts {
            f = f.input(&n, &v).fact(n, v, src);
        }
        f.build()
    }

    /// `Voltage` or `Power` states the lowest rating among the MPNs; an MPN without the rating leaves it not checked
    fn lowest(
        &self,
        judged: &mut [Judged],
        want: Written,
        s: &Stated,
        fact: &'static str,
        unit: Unit,
    ) -> Option<Finding> {
        let ratings = Ratings::of(self.cands, fact);
        for i in &ratings.lacking {
            judged[*i].lacks(fact);
        }
        let (low, by) = ratings.lowest()?;
        let max_pct = rounding_max_pct(self.cx);
        if component::states(want, low, max_pct) {
            return None;
        }
        let name = if fact == "power" { "Power" } else { "Voltage" };
        let write = component::display_text(low, unit, max_pct);
        let limit = (
            RATING_ROUNDING_MAX.name.to_owned(),
            max_pct.to_string(),
            self.cx.param_source(&META, RATING_ROUNDING_MAX.name),
        );
        let facts = ratings
            .known
            .iter()
            .map(|(v, c)| (format!("{}.{fact}", c.field), v.to_string(), c.source(fact)))
            .chain([limit])
            .collect();
        Some(self.finding(
            name,
            s,
            format!(
                "{}: {} states {}, the lowest rating of its MPNs is {} ({} {}): write {name} {write}",
                self.reference,
                s.from,
                format_si(want.value, unit),
                format_si(low, unit),
                by.field,
                by.mpn,
            ),
            facts,
        ))
    }

    /// `Dielectric` equals the worst code among the ceramic MPNs: the one every other covers
    fn worst_dielectric(&self, judged: &mut [Judged], s: &Stated) -> Option<Finding> {
        let found = Dielectrics::of(self.cands);
        for i in &found.lacking {
            judged[*i].lacks("dielectric");
        }
        // A code no reading knows is not judged
        if !found.judgeable() || dielectric::covers(&s.text, &s.text).is_none() {
            return None;
        }
        let worst = found.worst();
        if worst.is_some_and(|w| component::same_dielectric(&s.text, w)) {
            return None;
        }
        let listed: Vec<String> = found
            .codes
            .iter()
            .map(|(d, c)| format!("{} {d}", c.field))
            .collect();
        let write = match worst {
            Some(w) => format!(": write Dielectric {w}"),
            None => ": no one of them is worse than the others".to_owned(),
        };
        let facts = found
            .codes
            .iter()
            .map(|(d, c)| {
                (
                    format!("{}.dielectric", c.field),
                    (*d).to_owned(),
                    c.source("dielectric"),
                )
            })
            .collect();
        Some(self.finding(
            "Dielectric",
            s,
            format!(
                "{}: {} states {}, its MPNs are {}{write}",
                self.reference,
                s.from,
                s.text,
                listed.join(", ")
            ),
            facts,
        ))
    }
}

/// What a part states: requirements each MPN must meet, and display fields stating the worst of its MPNs
struct Wants {
    /// The value in its class's unit, and where it is written
    value: Option<(f64, String, Provenance)>,
    tolerance: Option<(f64, Stated)>,
    dielectric: Option<Stated>,
    voltage: Option<(Written, Stated)>,
    power: Option<(Written, Stated)>,
}

impl Wants {
    /// Value, tolerance and dielectric as NET-24 reads them from the drawing; a rating keeps its text, as
    /// [`component::states`] judges the precision it is written with
    fn of(cx: &Ctx, p: PartId, reference: &str, pv: &PartValue) -> Wants {
        let tech = cx.passive_tech().get(p);
        let drawn = |param| tech.and_then(|t| t.all(param).find(|s| is_drawn(s.from)));
        let value = tech.and_then(|t| {
            let s = t
                .all(t.kind.main_value())
                .find(|s| s.from == TechSource::Value)?;
            let number = s.value().number().filter(|v| *v > 0.0)?;
            Some((number, pv.label(), s.fact.source.clone()))
        });
        let nominal = value.as_ref().map(|(v, ..)| *v);
        let tolerance = drawn(PassiveParam::Tolerance).and_then(|s| {
            let percent = s.value().band()?.percent(nominal)?;
            Some((
                percent,
                written_as(s, "Tolerance", format!("{percent}%"), pv),
            ))
        });
        let dielectric = drawn(PassiveParam::Dielectric)
            .filter(|_| !component::is_other_capacitor(cx, p))
            .and_then(|s| {
                Some(written_as(
                    s,
                    "Dielectric",
                    s.value().word()?.to_owned(),
                    pv,
                ))
            });
        let with_default =
            |name: &str| component::stated(cx, p, name, component::default_var(reference, name));
        let rating = |name: &str, u: Unit| {
            component::field(cx, p, name)
                .and_then(|s| component::written(&s.text, u).map(|v| (v, s)))
                .or_else(|| {
                    let q = pv.ratings.iter().find(|q| q.unit == u)?;
                    let s = Stated {
                        text: format_si(q.value, u),
                        from: format!("{} (rating)", pv.label()),
                        source: pv.source.clone()?,
                    };
                    Some((*q, s))
                })
                .or_else(|| {
                    with_default(name).and_then(|s| component::written(&s.text, u).map(|v| (v, s)))
                })
        };
        Wants {
            value,
            tolerance,
            dielectric,
            voltage: rating("Voltage", Unit::Volt),
            power: rating("Power", Unit::Watt),
        }
    }
}

/// Whether a source is the drawing: a field, the value or the board's default, which the MPNs are held to
fn is_drawn(from: TechSource) -> bool {
    matches!(
        from,
        TechSource::Field | TechSource::Value | TechSource::BoardDefault
    )
}

/// What the drawing states, with where a person finds it: the field, the value or the text variable of the default
fn written_as(s: &passive_tech::Stated, field: &str, text: String, pv: &PartValue) -> Stated {
    let from = match (s.from, &s.fact.note) {
        (TechSource::Value, _) => format!("{} ({})", pv.label(), field.to_lowercase()),
        (TechSource::BoardDefault, Some(var)) => var.clone(),
        _ => field.to_owned(),
    };
    Stated {
        text,
        from,
        source: s.fact.source.clone(),
    }
}

fn judge<'c>(
    c: &Candidate<'c>,
    w: &Wants,
    reference: &str,
    key: &'static str,
    unit: Unit,
) -> Judged<'c> {
    let mut j = Judged::new(c);
    if let Some((want, label, src)) = &w.value {
        match c.number(key) {
            None => j.lacks(key),
            Some(got) => {
                j.input(
                    format!("{reference}.{label}"),
                    want.to_string(),
                    src.clone(),
                );
                j.input(format!("{}.{key}", c.field), got.to_string(), c.source(key));
                let apart_pct = (got - want).abs() / want * 100.0;
                if apart_pct > SAME_REL * 100.0 {
                    match c.tolerance_pct(Some(got)) {
                        None => j.lacks("tolerance"),
                        Some(tol) => {
                            j.input(
                                format!("{}.tolerance", c.field),
                                tol.to_string(),
                                c.source("tolerance"),
                            );
                            if apart_pct > tol {
                                j.miss(format!(
                                    "{} where {label} says {}, {apart_pct:.1} % apart, beyond its ±{tol} %",
                                    format_si(got, unit),
                                    format_si(*want, unit),
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some((want, s)) = &w.tolerance {
        match c.tolerance_pct(c.number(key)) {
            None => j.lacks("tolerance"),
            Some(got) => {
                j.input(
                    format!("{reference}.{}", s.from),
                    s.text.clone(),
                    s.source.clone(),
                );
                j.input(
                    format!("{}.tolerance", c.field),
                    got.to_string(),
                    c.source("tolerance"),
                );
                if got > *want {
                    j.miss(format!("±{got} %, {} asks ±{want} %", s.from));
                }
            }
        }
    }
    j
}

inventory::submit!(Registered(&Bom12));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{report_with, with_lock};

    // The snapshot lacks what these order codes say. Right: R1 is ±0.1 % as its field asks, C2 25 V as drawn. Wrong:
    // R2 is ±1 % where its field asks ±0.1 %, C1 is 25 V and states 50 V. C3 is an electrolytic capacitor: the board's
    // DEFAULT_C_DIELECTRIC is not asked of it.
    #[test]
    fn facts_from_the_order_code() {
        let sch = "bom-12_order_codes";
        let report = report_with(&Bom12, sch, &with_lock(sch));
        let mut messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        messages.sort_unstable();
        assert_eq!(
            messages,
            [
                "C1: Voltage states 50 V, the lowest rating of its MPNs is 25 V (Mpn1 CL05A104KA5NNNC): write Voltage \
                 25V",
                "R2 Mpn1 RT0603FRE0710KL: ±1 %, Tolerance asks ±0.1 %",
            ]
        );
    }
}
