//! `PIN-7` Fuse rating does not fit the expected current

use crate::component::{self, SAME_REL, candidates};
use crate::losses::{
    SeriesCurrent, SupplySide, about, datasheet, hottest_ambient, series_current, supply_side,
};
use crate::meta::*;
use crate::rail::rail_6::highest_limit;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::feed::SourceKind;
use erc_analysis::power_tree::ConverterKind;
use erc_model::class::FuseKind;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pin7;

static META: CheckMeta = CheckMeta {
    id: "PIN-7",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "max_load",
            default: 0.75,
            unit: "",
            doc: "the most of its rated current a one-time fuse may carry in normal operation at 25 °C, as a fraction",
            choices: &[],
        },
        Param {
            name: "fault_min",
            default: 2.0,
            unit: "",
            doc: "the least current that the source must give into a short, as a multiple of the fuse's rated current",
            choices: &[],
        },
    ],
};

/// The parts snapshot's key of a rated current
const RATED_CURRENT: &str = "rated_current";

/// What a fuse is rated for
pub(super) struct Rated {
    pub amperes: f64,
    /// `F1 value`, `0451001 rated current`
    pub name: String,
    pub source: Provenance,
}

/// The ambient that a fuse's rating is for, and the one its rerating is given at, °C
const ROOM: f64 = 25.0;
const WARM: f64 = 70.0;

/// What a fuse carries at the hottest ambient, as a share of what it carries at [`ROOM`]
struct Rerating {
    share: f64,
    celsius: f64,
    /// Where the ambient comes from
    ambient: Provenance,
    source: Provenance,
}

impl Rerating {
    /// By the part data, on a straight line from [`ROOM`] to [`WARM`]. `None` without an ambient above [`ROOM`] and
    /// without data.
    fn of(cx: &Ctx, fuse: PartId) -> Option<Rerating> {
        let (celsius, ambient) = hottest_ambient(cx).filter(|(celsius, _)| *celsius > ROOM)?;
        let entry = cx.part_data().get(fuse)?;
        let figure = entry.data.figures.get("fuse_rerating_70")?;
        let warm = figure.typ.or(figure.min)?;
        let source = if celsius >= WARM {
            datasheet(figure)
        } else {
            Provenance::Assumed {
                rule: format!("on a line through 25 °C and {}", figure.doc),
            }
        };
        Some(Rerating {
            share: rerated(warm, celsius),
            celsius,
            ambient,
            source,
        })
    }

    /// The temperature that the share is for: the ambient, and [`WARM`] above it
    fn judged_at(&self) -> f64 {
        self.celsius.min(WARM)
    }

    /// ` at 60 °C`, or ` at 70 °C, and less at 85 °C`
    fn describe(&self) -> String {
        let judged_at = self.judged_at();
        if self.celsius > judged_at {
            format!(" at {judged_at} °C, and less at {} °C", self.celsius)
        } else {
            format!(" at {judged_at} °C")
        }
    }
}

/// The share at `celsius` on the straight line from 1 at [`ROOM`] to `warm` at [`WARM`]. Above [`WARM`] it stays at
/// `warm`: the fuse carries less there, but the data does not say how much.
fn rerated(warm: f64, celsius: f64) -> f64 {
    1.0 + (warm - 1.0) * (celsius.min(WARM) - ROOM) / (WARM - ROOM)
}

impl Check for Pin7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted one-time fuse in series with a supply: the current that the project states against the share of the
    /// rated current that the fuse carries for good, then what its source gives into a short against the current that
    /// opens the fuse
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let one_time = PartClass::Fuse {
            kind: Some(FuseKind::Fuse),
        };
        component::fitted_sorted(cx)
            .into_iter()
            .filter(|p| cx.classes().get(*p) == one_time)
            .filter_map(|p| judge(cx, p).or_else(|| stays_closed(cx, p)))
            .collect()
    }
}

/// The lowest rated current of the fuse's MPNs in the parts snapshot, else the one its value states
pub(super) fn rated(cx: &Ctx, part: PartId) -> Option<Rated> {
    let mpns = candidates(cx, part);
    let lowest = mpns
        .iter()
        .filter_map(|c| Some((c.number(RATED_CURRENT)?, c)))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((amperes, mpn)) = lowest {
        return Some(Rated {
            amperes,
            name: format!("{} rated current", mpn.mpn),
            source: mpn.source(RATED_CURRENT),
        });
    }
    let value = cx.values().get(part);
    let amperes = value.value.filter(|_| value.unit == Some(Unit::Ampere))?;
    Some(Rated {
        amperes,
        name: format!("{} value", cx.board().part(part).designator),
        source: value.source.clone()?,
    })
}

fn judge(cx: &Ctx, part: PartId) -> Option<Finding> {
    let SeriesCurrent { stated, from, to } = series_current(cx, part)?;
    let rated = rated(cx, part).filter(|r| r.amperes > 0.0)?;
    let share = cx.param(&META, "max_load");
    let hot = Rerating::of(cx, part);
    let rerating = hot.as_ref().map_or(1.0, |hot| hot.share);
    let carries = rated.amperes * share * rerating;
    if stated.amperes <= carries * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let limit = about(rated.amperes, Unit::Ampere);
    let finding = cx.finding(&META).part(part).nets([from, to]).message(format!(
        "Fuse {} between {} and {} is rated {limit} and carries the {}: a fuse carries {} of its rating for good, {} here{}",
        b.part(part).designator,
        b.net(from).name,
        b.net(to).name,
        stated.describe(cx),
        percent(share),
        about(carries, Unit::Ampere),
        hot.as_ref().map_or_else(String::new, Rerating::describe),
    ));
    let more = match &hot {
        None => ", and more in a hot enclosure,".to_owned(),
        Some(hot) if hot.celsius > hot.judged_at() => {
            format!(", and more at {} °C,", hot.celsius)
        }
        Some(_) => String::new(),
    };
    let finding = match hot {
        Some(hot) => finding
            .fact(
                "ambient",
                format!("{} °C", hot.celsius),
                hot.ambient.clone(),
            )
            .fact(
                format!("current at {} °C against 25 °C", hot.judged_at()),
                percent(hot.share),
                hot.source.clone(),
            )
            .input("ambient", hot.celsius)
            .input("rerating", format!("{:.3}", hot.share)),
        None => finding,
    };
    Some(
        stated
            .state(cx, finding)
            .fact(rated.name.as_str(), &limit, rated.source)
            .fact("max_load", share, cx.param_source(&META, "max_load"))
            .input(rated.name.as_str(), rated.amperes)
            .input("max_load", share)
            .fix(format!(
                "a fuse rated for at least {}{more} that still opens at the lowest fault current",
                about(stated.amperes / (share * rerating), Unit::Ampere),
            ))
            .build(),
    )
}

/// What limits the current of a source, for each of its parts
type Limits = BTreeMap<PartId, (f64, Provenance)>;

/// The highest current of everything that feeds the rail. `None` when one of its sources has no known limit: a
/// connector, a battery, a supply behind a diode, or a regulator without the figure.
fn limits(cx: &Ctx, side: &SupplySide) -> Option<Limits> {
    if side.behind_diode {
        return None;
    }
    let mut out = Limits::new();
    for net in &side.rail {
        for source in cx.feeds().sources_on(*net) {
            match source.kind {
                SourceKind::LoadSwitch | SourceKind::Regulator => {
                    out.insert(source.part, limit_of(cx, source.part, &side.rail)?);
                }
                SourceKind::Connector | SourceKind::PowerOut | SourceKind::Battery => return None,
            }
        }
        // The output pin of a switching converter is on the other side of its inductor
        if let Some(converter) = cx.power_tree().made_by(*net) {
            out.insert(converter.part, limit_of(cx, converter.part, &side.rail)?);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The limit that a resistor sets, else the switch limit of a step-down converter, whose output current is never above
/// the peak current of its inductor
fn limit_of(cx: &Ctx, part: PartId, rail: &BTreeSet<NetId>) -> Option<(f64, Provenance)> {
    if let Some(limit) = highest_limit(cx, part) {
        return Some((limit.value, limit.source));
    }
    let mut converters = cx.power_tree().of_part(part);
    let (Some(converter), None) = (converters.next(), converters.next()) else {
        return None;
    };
    let makes_rail = converter.output.is_some_and(|n| rail.contains(&n));
    if converter.kind != ConverterKind::Buck || !makes_rail {
        return None;
    }
    let figure = cx
        .part_data()
        .get(part)?
        .data
        .figures
        .get("switch_limit")?;
    Some((figure.max?, datasheet(figure)))
}

/// A fuse whose source limits its current so low that a short behind the fuse does not open it in a stated time. The
/// source protects the board then, so this is a suggestion.
fn stays_closed(cx: &Ctx, part: PartId) -> Option<Finding> {
    let side = supply_side(cx, part)?;
    let rated = rated(cx, part).filter(|r| r.amperes > 0.0)?;
    let limits = limits(cx, &side)?;
    let most: f64 = limits.values().map(|(amperes, _)| amperes).sum();
    let fault_min = cx.param(&META, "fault_min");
    let opens_at = rated.amperes * fault_min;
    if most >= opens_at * (1.0 - SAME_REL) {
        return None;
    }
    let b = cx.board();
    let limit = about(rated.amperes, Unit::Ampere);
    let sources = designators(cx, limits.keys().copied());
    let verb = if limits.len() == 1 { "gives" } else { "give" };
    let mut f = cx
        .finding(&META)
        .severity(Severity::Suggestion)
        .part(part)
        .nets([side.from, side.to])
        .related_parts(limits.keys().copied())
        .message(format!(
            "Fuse {} between {} and {} is rated {limit}, and {sources} {verb} at most {} into a short behind it: below {} the fuse opens late or never",
            b.part(part).designator,
            b.net(side.from).name,
            b.net(side.to).name,
            about(most, Unit::Ampere),
            about(opens_at, Unit::Ampere),
        ))
        .fact(rated.name.as_str(), &limit, rated.source)
        .fact("fault_min", fault_min, cx.param_source(&META, "fault_min"))
        .fact(
            "charge of the capacitors",
            "does not open the fuse",
            Provenance::Assumed {
                rule: "the capacitors in front of a fuse are too small to open it".to_owned(),
            },
        )
        .input(rated.name.as_str(), rated.amperes)
        .input("fault_min", fault_min);
    for (source, (amperes, from)) in limits {
        let name = format!("{} current limit", b.part(source).designator);
        f = f
            .fact(name.as_str(), about(amperes, Unit::Ampere), from)
            .input(name, amperes);
    }
    Some(
        f.fix(format!(
            "a fuse rated for at most {}, or none where the limit of the source protects what is behind it",
            about(most / fault_min, Unit::Ampere),
        ))
        .build(),
    )
}

fn percent(share: f64) -> String {
    format!("{} %", (share * 1000.0).round() / 10.0)
}

inventory::submit!(Registered(&Pin7));

#[cfg(test)]
mod tests {
    use super::Pin7;
    use crate::testing::{fingerprints_with, report_with, with_lock, with_project};

    #[test]
    fn loads_on_one_time_fuses() {
        // F1 is a 1 A fuse with 800 mA through it, F2 a 5 A one by its value and 1 A by its MPN with 900 mA. Right or
        // not judged: F3 (2 A at 1 A), F4 (resettable), F5 (no stated current), F6 (no rating)
        let name = "pin-7_fuse_load";
        let mut opts = with_lock(name);
        opts.config = with_project(name).config;
        let found = fingerprints_with(&Pin7, name, &opts);
        assert_eq!(
            found,
            [
                "PIN-7:net +5V|net +5V_A|part F1",
                "PIN-7:net +5V|net +5V_B|part F2",
            ],
            "{found:?}"
        );
        let found = fingerprints_with(&Pin7, name, &with_lock(name));
        assert!(found.is_empty(), "no stated current: {found:?}");
    }

    #[test]
    fn hot_fuses() {
        // At 70 °C F1 (0468001, 1 A) carries 600 mA for good and has 650 mA through it. Right: F2 (0685T1000, 735 mA)
        // with 700 mA, F3 (as F1) with 550 mA
        let name = "pin-7_hot_fuses";
        let found = fingerprints_with(&Pin7, name, &with_project(name));
        assert_eq!(found, ["PIN-7:net +5V|net +5V_A|part F1"], "{found:?}");
        let mut opts = with_project(name);
        opts.config.intent.ambient = None;
        let found = fingerprints_with(&Pin7, name, &opts);
        assert!(found.is_empty(), "no ambient: {found:?}");
    }

    #[test]
    fn hotter_than_the_data() {
        // The part data has the share at 70 °C, none at 85 °C
        let name = "pin-7_hot_fuses";
        let mut opts = with_project(name);
        opts.config.intent.ambient = Some((-20.0, 85.0));
        let report = report_with(&Pin7, name, &opts);
        let [finding] = &report.findings[..] else {
            panic!("one finding: {:?}", report.findings);
        };
        let said = "600 mA here at 70 °C, and less at 85 °C";
        assert!(finding.message.ends_with(said), "{}", finding.message);
    }

    #[test]
    fn current_of_another_branch() {
        // Only +5V_B states a current, 700 mA: it goes through F2, never through F1 and F3 beside it
        let name = "pin-7_hot_fuses";
        let mut opts = with_project(name);
        opts.config.nets.retain(|net, _| net == "+5V_B");
        let found = fingerprints_with(&Pin7, name, &opts);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn sources_that_cannot_open_a_fuse() {
        // U1, a load switch limited to 2.04 A at most, feeds F1 of 2 A, and U2, a step-down converter with a switch
        // limit of 4.9 A, feeds F2 of 3 A. Right: F3 (500 mA behind the same limit as F1), F4 (1 A behind a converter
        // as U2), F5 (on a connector)
        let name = "pin-7_limited_source";
        let found = fingerprints_with(&Pin7, name, &with_project(name));
        assert_eq!(
            found,
            [
                "PIN-7:net +3V3_B|net +3V3_BF|part F2",
                "PIN-7:net +5V_A|net +5V_AF|part F1",
            ],
            "{found:?}"
        );
        let report = report_with(&Pin7, name, &with_project(name));
        assert!(
            report
                .findings
                .iter()
                .all(|f| f.severity == crate::meta::Severity::Suggestion),
            "{:?}",
            report.findings
        );
        // What the sources give is known without a project file
        let opts = crate::RunOptions::default();
        assert_eq!(fingerprints_with(&Pin7, name, &opts), found);
    }

    #[test]
    fn rerating() {
        for (celsius, share) in [(25.0, 1.0), (47.5, 0.9), (70.0, 0.8)] {
            let found = super::rerated(0.8, celsius);
            assert!((found - share).abs() < 1e-9, "{celsius} °C: {found}");
        }
    }

    #[test]
    fn rerating_past_the_data() {
        let found = super::rerated(0.8, 115.0);
        assert!((found - 0.8).abs() < 1e-9, "115 °C: {found}");
    }
}
