//! `RATE-22` Zener power at the maximum current its series resistor allows

use super::diode_source::{
    Behind, Beside, Channels, Rating, Toward, Worst, about, behind, beside, rail_facts, rail_names,
    rails_of, rating,
};
use super::rate_11_supply::{database, part_number};
use crate::component::SAME_REL;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};

pub struct Rate22;

static META: CheckMeta = CheckMeta {
    id: "RATE-22",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

const ZENER: PartClass = PartClass::Diode {
    kind: Some(DiodeKind::Zener),
};

impl Check for Rate22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each zener with its voltage and power rating in the part database, behind series resistors from rails of known
    /// voltage: the power it takes at the rails' highest voltage with no load beside it. Zeners in series are judged
    /// together, in one finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut worst = Worst::default();
        for zener in cx.conduction().edges.iter().filter(|e| is_zener(cx, e)) {
            let Some(string) = string_from(cx, zener) else {
                continue;
            };
            if let Some((part, share, finding)) = judge(cx, &string) {
                worst.add(part, share, finding);
            }
        }
        worst.findings()
    }
}

fn is_zener(cx: &Ctx, edge: &Edge) -> bool {
    edge.element == Element::Zener && cx.classes().is(edge.part, ZENER)
}

/// The zeners in series from `zener` up, one cathode at the next anode; one alone is a string too. `None` when
/// `zener` is not the lowest of its string, and when one package holds several of them, whose rating is not for each.
fn string_from<'c>(cx: &'c Ctx, zener: &'c Edge) -> Option<Vec<&'c Edge>> {
    if next_at(cx, zener, zener.a).is_some_and(|below| below.b == zener.a) {
        return None;
    }
    let mut string = vec![zener];
    let mut top = zener;
    while let Some(above) = next_at(cx, top, top.b).filter(|e| e.a == top.b) {
        if string.iter().any(|e| e.part == above.part) {
            return None;
        }
        string.push(above);
        top = above;
    }
    Some(string)
}

/// The one zener that `net` joins to `zener`, when it joins nothing else but capacitors and test points: all the
/// current of one goes through the other
fn next_at<'c>(cx: &'c Ctx, zener: &Edge, net: NetId) -> Option<&'c Edge> {
    let power = cx.power();
    if power.is_ground(net) || power.is_rail(net) {
        return None;
    }
    let mut others = cx
        .conduction()
        .edges_at(net)
        .filter(|e| *e != zener && !matches!(e.element, Element::Capacitor(_)));
    let (Some(next), None) = (others.next(), others.next()) else {
        return None;
    };
    let b = cx.board();
    let carries_nothing = |part: PartId| {
        let class = cx.classes().get(part);
        class.is_capacitor() || matches!(class, PartClass::TestPoint)
    };
    let alone = net_pins(b, net).map(|p| b.pin(p).part).all(|part| {
        part == zener.part || part == next.part || !cx.fitted(part) || carries_nothing(part)
    });
    (alone && is_zener(cx, next)).then_some(next)
}

/// The zener voltage a data sheet allows
struct Span<'c> {
    part: PartId,
    lowest: f64,
    highest: f64,
    figure: &'c Figure,
    source: Provenance,
}

impl<'c> Span<'c> {
    fn of(cx: &'c Ctx, part: PartId) -> Option<Span<'c>> {
        let entry = cx.part_data().get(part)?;
        let figure = entry.data.figures.get("zener_voltage")?;
        Some(Span {
            part,
            lowest: figure.min.or(figure.typ).or(figure.max)?,
            highest: figure.max.or(figure.typ).or(figure.min)?,
            figure,
            source: database(entry),
        })
    }
}

/// The voltage without the zeners, and the resistance and the conductance around them
struct Source {
    volts: f64,
    ohms: f64,
    siemens: f64,
}

/// The working point of a zener with the most power
struct Load {
    volts: f64,
    amperes: f64,
}

impl Source {
    /// The zeners in series with this one hold `rest`. Of the voltages the tolerance allows, the one that takes the
    /// most power: the nearest to half the open voltage that is left.
    fn load(&self, span: &Span, rest: f64) -> Load {
        // The open voltage falls by this factor behind the resistors across the zeners
        let divided = 1.0 + self.ohms * self.siemens;
        let left = self.volts - rest * divided;
        let volts = (left / (2.0 * divided)).clamp(span.lowest, span.highest);
        Load {
            volts,
            amperes: (left - volts * divided) / self.ohms,
        }
    }
}

/// A zener above its rating
struct Hot<'s, 'c> {
    span: &'s Span<'c>,
    load: Load,
    watts: f64,
    limit: Rating,
}

/// The first zener of the string above its rating, the highest power over rating, and the finding on all of them
fn judge(cx: &Ctx, string: &[&Edge]) -> Option<(PartId, f64, Finding)> {
    let spans: Vec<Span> = string
        .iter()
        .map(|z| Span::of(cx, z.part))
        .collect::<Option<_>>()?;
    let Beside {
        siemens,
        same_way: false,
        other_way: false,
    } = beside(cx, string)?
    else {
        return None;
    };
    let (bottom, top) = (string.first()?.a, string.last()?.b);
    let high = behind(cx, string, top, Toward::High, Channels::Conducting)?;
    let low = behind(cx, string, bottom, Toward::Low, Channels::Conducting)?;
    let source = Source {
        volts: high.volts - low.volts,
        ohms: high.ohms + low.ohms,
        siemens,
    };
    if source.ohms <= 0.0 {
        return None;
    }
    let hot: Vec<Hot> = spans
        .iter()
        .filter_map(|span| {
            let limit = rating(cx, span.part, "power_max")?;
            // The current is the highest with the others at their lowest voltage
            let others = spans.iter().filter(|s| s.part != span.part);
            let load = source.load(span, others.map(|s| s.lowest).sum());
            let watts = load.volts * load.amperes;
            let above = load.amperes > 0.0 && watts > limit.value * (1.0 + SAME_REL);
            above.then_some(Hot {
                span,
                load,
                watts,
                limit,
            })
        })
        .collect();
    let share = hot
        .iter()
        .map(|h| h.watts / h.limit.value)
        .max_by(f64::total_cmp)?;
    let first = hot.first()?.span.part;
    Some((
        first,
        share,
        finding(cx, string, &source, (&high, &low), hot),
    ))
}

fn finding(
    cx: &Ctx,
    string: &[&Edge],
    source: &Source,
    (high, low): (&Behind, &Behind),
    hot: Vec<Hot>,
) -> Finding {
    let resistors: Vec<PartId> = high
        .resistors
        .iter()
        .chain(&low.resistors)
        .copied()
        .collect();
    let supply = format!(
        "from {} through {}",
        rail_names(cx, &high.rails),
        designators(cx, resistors.iter().copied())
    );
    let each: Vec<String> = hot
        .iter()
        .map(|h| {
            let part = h.span.part;
            let others = string.iter().map(|z| z.part).filter(|p| *p != part);
            let beside = if string.len() > 1 {
                format!(" in series with {}", designators(cx, others))
            } else {
                String::new()
            };
            format!(
                "{} ({}){beside} takes about {} {supply} and dissipates {}, above its power rating of {}",
                cx.board().part(part).designator,
                part_number(cx, part),
                about(h.load.amperes, Unit::Ampere),
                about(h.watts, Unit::Watt),
                format_si(h.limit.value, Unit::Watt)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .parts(hot.iter().map(|h| h.span.part))
        .related_parts(string.iter().map(|z| z.part))
        .related_parts(resistors.iter().copied())
        .related_nets(high.rails.iter().copied())
        .message(each.join("; "));
    f = rail_facts(cx, f, rails_of(high, low));
    for h in hot {
        let reference = &cx.board().part(h.span.part).designator;
        // One zener alone needs no name on its facts
        let whose = if string.len() > 1 {
            format!("{reference} ")
        } else {
            String::new()
        };
        f = f
            .fact(
                format!("{whose}zener voltage"),
                format!(
                    "{} ({})",
                    about(h.load.volts, Unit::Volt),
                    h.span.figure.doc
                ),
                h.span.source.clone(),
            )
            .fact(
                format!("{whose}power rating"),
                format!("{} ({})", format_si(h.limit.value, Unit::Watt), h.limit.doc),
                h.limit.source,
            )
            .input(format!("{reference}.zener_voltage"), h.load.volts)
            .input(format!("{reference}.power_max"), h.limit.value);
    }
    f.input("ohms", source.ohms)
        .fix("a larger series resistor, or a zener in a package with a higher power rating")
        .build()
}

inventory::submit!(Registered(&Rate22));

#[cfg(test)]
mod tests {
    use super::Rate22;

    #[test]
    fn zeners_above_their_power() {
        // D1 5.1 V behind 100 Ω from +24V; D4 between the gate and +24V of a P-channel MOSFET whose gate a transistor
        // pulls down through 220 Ω; D7 and D8 in series behind 100 Ω from +24V. Right or not judged: D2 (1 kΩ from
        // +12V), D3 (two resistors divide +24V), D5 (no part data), D6 (behind an input of no known voltage), D9 and
        // D10 (D7 and D8 behind 1 kΩ)
        let found = crate::testing::fingerprints(&Rate22, "rate-22_zener_power");
        assert_eq!(
            found,
            [
                "RATE-22:part D1",
                "RATE-22:part D4",
                "RATE-22:part D7|part D8"
            ],
            "{found:?}"
        );
    }
}
