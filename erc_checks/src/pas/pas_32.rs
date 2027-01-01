//! `PAS-32` Unshielded inductor near a magnetically sensitive circuit

use crate::ana::ana_23_taps::sensed_shunts;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::board::copper::pads_gap;
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::passive_tech::Stated;
use erc_model::layout::{BoardData, Layout, Pad};
use erc_model::passive::PassiveParam;
use erc_model::{PartClass, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas32;

static META: CheckMeta = CheckMeta {
    id: "PAS-32",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
        Need::Layout,
        Need::Board(BoardData::Pads),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "unshielded",
            default: 10.0,
            unit: "mm",
            doc: "how far an unshielded inductor stays from a sensitive part or another unshielded inductor, from pad edge to pad edge",
            choices: &[],
        },
        Param {
            name: "semi_shielded",
            default: 5.0,
            unit: "mm",
            doc: "how far a semi-shielded inductor stays from a sensitive part, from pad edge to pad edge",
            choices: &[],
        },
    ],
};

const NM_PER_MM: f64 = 1e6;

/// The words of a description that name a part which measures a magnetic field or is switched by one
const MAGNETIC: &[&str] = &[
    "hall",
    "magnetometer",
    "magnetoresistive",
    "reed",
    "compass",
];

/// The words that, next to `audio`, name a part with an audio input of low level
const AUDIO_INPUTS: &[&str] = &["codec", "adc", "preamplifier", "preamp"];

/// The words that make an `input` beside `audio` the one of a power amplifier (`class-D`), which has no low level
const POWER_AMPLIFIER: &[&str] = &["power", "speaker", "loudspeaker", "class"];

/// How far two axes may be from parallel, degrees: nearer to a right angle the fields hardly couple
const PARALLEL: f64 = 45.0;

/// How open an inductor's magnetic circuit is, by the words of its shielding
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Shield {
    Semi,
    None,
}

impl Shield {
    fn of(stated: &Stated) -> Option<Shield> {
        match stated.value().word()? {
            "none" => Some(Shield::None),
            "semi" => Some(Shield::Semi),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Shield::Semi => "semi-shielded",
            Shield::None => "unshielded",
        }
    }

    /// The parameter with its distance
    fn distance(self) -> &'static str {
        match self {
            Shield::Semi => "semi_shielded",
            Shield::None => "unshielded",
        }
    }
}

/// The least shielded of the order codes of an inductor, when one is not fully shielded
fn open_circuit<'c>(cx: &'c Ctx, part: PartId) -> Option<(Shield, &'c Stated)> {
    cx.passive_tech()
        .get(part)?
        .each(PassiveParam::Shielding)
        .into_iter()
        .flatten()
        .filter_map(|s| Some((Shield::of(s)?, s)))
        .max_by_key(|(shield, _)| *shield)
}

/// The fitted parts that a magnetic field disturbs, and what each is
fn sensitive(cx: &Ctx) -> Vec<(PartId, &'static str)> {
    let mut out: Vec<(PartId, &'static str)> = cx
        .components()
        .filter(|p| cx.fitted(*p))
        .filter_map(|p| Some((p, by_kind(cx, p)?)))
        .collect();
    out.extend(
        sensed_shunts(cx)
            .into_iter()
            .map(|s| (s.part, "current shunt")),
    );
    out
}

fn by_kind(cx: &Ctx, part: PartId) -> Option<&'static str> {
    let class = cx.classes().get(part);
    if class == PartClass::Crystal {
        return Some("crystal");
    }
    if class == PartClass::Opamp && cx.config().intent.audio == Some(true) {
        return Some("audio amplifier");
    }
    let judged = matches!(
        class,
        PartClass::Ic | PartClass::Opamp | PartClass::Unknown | PartClass::Switch { .. }
    );
    if !judged {
        return None;
    }
    let p = cx.board().part(part);
    let symbol = p.symbol.map(|s| &cx.board().symbols[s.index()]);
    let texts = [
        p.field("Description").unwrap_or(""),
        symbol.map_or("", |s| s.description.as_str()),
    ];
    let words: BTreeSet<String> = texts
        .iter()
        .flat_map(|t| t.split(|c: char| !c.is_ascii_alphanumeric()))
        .map(str::to_ascii_lowercase)
        .collect();
    if MAGNETIC.iter().any(|w| words.contains(*w)) {
        Some("magnetic sensor")
    } else if words.contains("microphone") {
        Some("microphone")
    } else if is_audio_input(&words) {
        Some("audio input")
    } else {
        None
    }
}

/// Whether the words of a description, in lower case, name a part with an audio input of low level
fn is_audio_input(words: &BTreeSet<String>) -> bool {
    let any = |of: &[&str]| of.iter().any(|w| words.contains(*w));
    words.contains("audio")
        && (any(AUDIO_INPUTS) || (words.contains("input") && !any(POWER_AMPLIFIER)))
}

fn pads_of(layout: &Layout, part: PartId) -> Vec<&Pad> {
    let own = layout.footprints.iter().filter(|f| f.part == Some(part));
    own.flat_map(|f| &f.pads)
        .map(|id| layout.pad(*id))
        .collect()
}

/// The distance between the pads of two parts, nm; infinite when one is not placed
fn gap(layout: &Layout, a: PartId, b: PartId) -> f64 {
    let others = pads_of(layout, b);
    pads_of(layout, a)
        .iter()
        .flat_map(|x| others.iter().map(|y| pads_gap(x, y)))
        .fold(f64::INFINITY, f64::min)
}

/// The direction of the line through the two pads of an inductor, degrees from 0 to 180; `None` for another number of
/// pads
fn axis(layout: &Layout, part: PartId) -> Option<f64> {
    let pads = pads_of(layout, part);
    let [a, b] = pads[..] else {
        return None;
    };
    let (x, y) = ((b.at.x - a.at.x) as f64, (b.at.y - a.at.y) as f64);
    (x != 0.0 || y != 0.0).then(|| y.atan2(x).to_degrees().rem_euclid(180.0))
}

fn parallel(a: f64, b: f64) -> bool {
    let apart = (a - b).abs();
    apart.min(180.0 - apart) < PARALLEL
}

/// The unshielded inductors of two converters, side by side with parallel axes: each couples its ripple into the other
fn neighbours(
    cx: &Ctx,
    layout: &Layout,
    inductors: &BTreeMap<PartId, Option<PartId>>,
) -> Vec<Finding> {
    let b = cx.board();
    let u = cx.units();
    let distance = cx.param(&META, "unshielded") * NM_PER_MM;
    let open: Vec<(PartId, PartId, &Stated, f64)> = inductors
        .iter()
        .filter_map(|(part, converter)| {
            let (shield, stated) = open_circuit(cx, *part)?;
            let axis = axis(layout, *part)?;
            (shield == Shield::None).then_some((*part, (*converter)?, stated, axis))
        })
        .collect();
    let mut out = Vec::new();
    for (i, one) in open.iter().enumerate() {
        for two in &open[i + 1..] {
            let apart = gap(layout, one.0, two.0);
            if one.1 == two.1 || apart >= distance || !parallel(one.3, two.3) {
                continue;
            }
            let [first, second] = [one.0, two.0].map(|p| &b.part(p).designator);
            out.push(
                cx.finding(&META)
                    .parts([one.0, two.0])
                    .related_parts([one.1, two.1])
                    .message(format!(
                        "the unshielded power inductors {first} and {second} of two converters are {} apart with parallel axes: each couples its ripple into the other",
                        u.len((apart / 1e5).round() as i64 * 100_000)
                    ))
                    .fact(format!("{first} shielding"), Shield::None.name(), one.2.fact.source.clone())
                    .fact(format!("{second} shielding"), Shield::None.name(), two.2.fact.source.clone())
                    .fact(
                        "positions",
                        "pad edge to pad edge",
                        Provenance::Board {
                            file: layout.file.clone(),
                        },
                    )
                    .fact(
                        "distance",
                        format!("at least {}", u.len(distance.round() as i64)),
                        cx.param_source(&META, "unshielded"),
                    )
                    .fix("a shielded or moulded inductor, one of the two turned by 90 degrees, or more distance")
                    .candidate()
                    .build(),
            );
        }
    }
    out
}

fn judge(
    cx: &Ctx,
    layout: &Layout,
    sensitive: &[(PartId, &'static str)],
    part: PartId,
) -> Option<Finding> {
    let (shield, stated) = open_circuit(cx, part)?;
    let distance = cx.param(&META, shield.distance());
    let mut near: Vec<(PartId, &str, f64)> = sensitive
        .iter()
        .map(|(other, kind)| (*other, *kind, gap(layout, part, *other)))
        .filter(|(_, _, gap)| *gap < distance * NM_PER_MM)
        .collect();
    if near.is_empty() {
        return None;
    }
    near.sort_by(|a, b| a.2.total_cmp(&b.2));
    let b = cx.board();
    let u = cx.units();
    let said: Vec<String> = near
        .iter()
        .map(|(other, kind, gap)| {
            format!(
                "{} from the {kind} {}",
                u.len((gap / 1e5).round() as i64 * 100_000),
                b.part(*other).designator
            )
        })
        .collect();
    let code = stated
        .mpn
        .as_ref()
        .and_then(|field| cx.view().field(part, field))
        .map(|mpn| format!(" ({mpn})"))
        .unwrap_or_default();
    Some(
        cx.finding(&META)
            .part(part)
            .related_parts(near.iter().map(|(other, _, _)| *other))
            .message(format!(
                "the {} power inductor {}{code} is {}: its stray field reaches them",
                shield.name(),
                b.part(part).designator,
                and_list(&said)
            ))
            .fact("shielding", shield.name(), stated.fact.source.clone())
            .fact(
                "positions",
                "pad edge to pad edge",
                Provenance::Board {
                    file: layout.file.clone(),
                },
            )
            .fact(
                "distance",
                format!("at least {}", u.len((distance * NM_PER_MM).round() as i64)),
                cx.param_source(&META, shield.distance()),
            )
            .input("shielding", shield.name())
            .fix("a shielded or moulded inductor, or more distance")
            .build(),
    )
}

impl Check for Pas32 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The inductors of switching converters with an order code that is stated to be unshielded or semi-shielded, each
    /// with the crystals, magnetic sensors, microphones, audio inputs and measured shunts nearer than the distance for
    /// its shielding. Two unshielded ones side by side are a candidate.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let inductors: BTreeMap<PartId, Option<PartId>> = cx
            .passive_roles()
            .with_role(PassiveRole::PowerInductor)
            .map(|(part, role)| (part, role.value.part))
            .collect();
        let sensitive = sensitive(cx);
        let mut out: Vec<Finding> = inductors
            .keys()
            .filter_map(|part| judge(cx, layout, &sensitive, *part))
            .collect();
        out.extend(neighbours(cx, layout, &inductors));
        out
    }
}

inventory::submit!(Registered(&Pas32));

#[cfg(test)]
mod tests {
    #[test]
    fn audio_inputs_of_low_level() {
        let is_input = |text: &str| {
            let words = text.split(' ').map(str::to_owned).collect();
            super::is_audio_input(&words)
        };
        assert!(is_input("stereo audio codec with speaker driver"));
        assert!(is_input("audio input selector"));
        assert!(!is_input("class d audio amplifier with differential input"));
        assert!(!is_input("audio power amplifier analog input"));
        assert!(!is_input("audio dac"));
    }

    // L1 (unshielded) 6 mm from the crystal Y1. L2 (semi-shielded) 3 mm from the Hall sensor U5. Right: L3 (shielded) 3 mm
    // from the crystal Y2, L4 (semi-shielded) 8 mm from the crystal Y3
    #[test]
    fn open_inductors_near_sensitive_parts() {
        let found = crate::testing::fingerprints(&super::Pas32, "pas-32_stray_fields");
        assert_eq!(found, ["PAS-32:part L1", "PAS-32:part L2"], "{found:?}");
    }

    // L1 and L2 (unshielded, of two converters) lie parallel 4 mm apart, and L1 is 6 mm from the audio codec U9. Right:
    // L3 and L4 (at a right angle), L5 and L6 (L6 is shielded)
    #[test]
    fn open_inductors_side_by_side() {
        let found = crate::testing::fingerprints(&super::Pas32, "pas-32_inductor_pairs");
        assert_eq!(
            found,
            ["PAS-32:part L1", "PAS-32:part L1|part L2"],
            "{found:?}"
        );
    }
}
