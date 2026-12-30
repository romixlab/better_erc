//! `NAME-11` Negative rail named without its sign

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::power::{NameRole, read_name};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::{NetId, NetKind, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Name11;

static META: CheckMeta = CheckMeta {
    id: "NAME-11",
    category: "NAME",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// Whether a net is the negative half of a pair (`BR_N` beside `BR_P`, the two outputs of a rectifier): its marker
/// says which half, not which sign
fn half_of_pair(cx: &Ctx, name: &str) -> bool {
    let positive = name.strip_suffix("_N").map(|base| format!("{base}_P"));
    positive.is_some_and(|p| cx.board().nets.iter().any(|n| n.name == p))
}

/// The rails that a converter makes below ground, with that converter: its inductor goes from the switching node to
/// ground, or it is a linear regulator whose symbol describes a negative one
fn made_negative(cx: &Ctx) -> BTreeMap<NetId, PartId> {
    let converters = &cx.power_tree().converters;
    converters
        .iter()
        .filter(|c| inverts(cx, c) || is_negative_linear(cx, c))
        .filter_map(|c| Some((c.output?, c.part)))
        .collect()
}

/// Whether the inductor on the switching node goes to ground and to nothing else: a buck regulator turned into an
/// inverting one
fn inverts(cx: &Ctx, c: &Converter) -> bool {
    let Some(node) = c.switch_node else {
        return false;
    };
    // The links of the feeds leave out what goes to ground
    let b = cx.board();
    let ends: BTreeSet<NetId> = net_pins(b, node)
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part) == PartClass::Inductor)
        .flat_map(|part| part_nets(b, part))
        .filter(|net| *net != node)
        .collect();
    c.kind == ConverterKind::Switching
        && !ends.is_empty()
        && ends.iter().all(|net| cx.power().is_ground(*net))
}

fn is_negative_linear(cx: &Ctx, c: &Converter) -> bool {
    let b = cx.board();
    let description = b
        .part(c.part)
        .symbol
        .map(|s| b.symbols[s.index()].description.to_lowercase());
    c.kind == ConverterKind::Linear && description.is_some_and(|d| describes_negative(&d))
}

/// `Negative 1A 35V linear regulator`, not `positive or negative output`
fn describes_negative(description: &str) -> bool {
    description.starts_with("negative")
        || [
            "negative output",
            "negative voltage regulator",
            "negative linear",
            "negative ldo",
        ]
        .iter()
        .any(|words| description.contains(words) && !description.contains("positive"))
}

impl Check for Name11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Named rails with a negative marker (`5V0_NEG`, `VEE`, `VNEG`) whose voltage is not written with a minus
    /// (read by the marker's rule, or not at all), and named rails read as positive or without a voltage where
    /// negative supply pins (`VEE`, `V-`) sit or which a converter makes below ground ([`made_negative`]). The negative half of a pair is left out ([`half_of_pair`]). A marker the grammar does not know (`V5N`) stays unseen.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let made = made_negative(cx);
        let mut out = Vec::new();
        for (net, rail) in &power.rails {
            let n = b.net(*net);
            if !matches!(n.kind, NetKind::Named | NetKind::Power) {
                continue;
            }
            let name = read_name(&n.name, false);
            let positive = rail.volts().is_none_or(|v| v > 0.0);
            let by_marker = name.negative
                && (name.sign_from_marker || name.voltage.is_none())
                && !half_of_pair(cx, &n.name);
            let neg_pins: Vec<PinId> = net_pins(b, *net)
                .filter(|q| {
                    let r = read_name(&b.pin(*q).name, false);
                    matches!(r.role, NameRole::Rail(_)) && r.negative
                })
                .collect();
            let maker = made.get(net).filter(|_| positive && !name.negative);
            let reads = || {
                rail.volts()
                    .map_or("without a sign".into(), |v| format!("+{v} V"))
            };
            let message = if by_marker {
                match rail.volts() {
                    Some(v) => format!(
                        "{} is read as {v} V only by its negative marker: write the sign (`-{}V`)",
                        n.name, -v
                    ),
                    None => format!(
                        "{} is a negative rail by its name, without a voltage or a sign",
                        n.name
                    ),
                }
            } else if positive && !name.negative && !neg_pins.is_empty() {
                let shown: Vec<String> = neg_pins
                    .iter()
                    .map(|q| format!("{} ({})", b.pin_name(*q), b.pin(*q).name))
                    .collect();
                format!(
                    "{} carries negative supply pins {} but reads {}",
                    n.name,
                    shown.join(", "),
                    reads()
                )
            } else if let Some(maker) = maker {
                format!(
                    "{} is made below ground by {} but reads {}",
                    n.name,
                    b.part(*maker).designator,
                    reads()
                )
            } else {
                continue;
            };
            let mut f = cx.finding(&META).net(*net);
            for q in &neg_pins {
                f = f.pin(*q);
            }
            if let Some(maker) = maker {
                f = f.related_parts([*maker]);
            }
            if let Some(v) = rail.voltage.resolve() {
                f = f.fact("voltage", v.value, v.source.clone());
            }
            out.push(
                f.message(message)
                    .fix("name negative rails with a leading minus (`-5V0`, `-12V`)")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Name11));

#[cfg(test)]
mod tests {
    #[test]
    fn unsigned_negative_rails() {
        assert_eq!(
            crate::testing::fingerprints(&super::Name11, "name-11_negative_rail_names"),
            ["NAME-11:net 5V0_NEG|pin U1.4", "NAME-11:net VAUX|pin U2.4",]
        );
    }

    #[test]
    fn rails_of_negative_regulators() {
        // U1, a buck regulator turned into an inverting one, makes +5V_INV; U3, a negative linear regulator, makes
        // VCC_BIAS. Right: U2 makes +3V3 with its inductor to the output, U4 makes -12V
        let found = crate::testing::fingerprints(&super::Name11, "name-11_negative_regulators");
        assert_eq!(
            found,
            ["NAME-11:net /+5V_INV", "NAME-11:net /VCC_BIAS"],
            "{found:?}"
        );
    }

    #[test]
    fn descriptions() {
        assert!(super::describes_negative(
            "negative 1a 35v linear regulator, fixed output -5v, to-220"
        ));
        assert!(super::describes_negative("200ma negative output ldo"));
        assert!(!super::describes_negative("positive 1a linear regulator"));
        assert!(!super::describes_negative(
            "positive or negative output, dual regulator"
        ));
    }

    /// The findings with the two supplies of the first amplifier renamed
    fn supplies(positive: &str, negative: &str) -> Vec<String> {
        let sheet =
            include_str!("../../../test_schematics/sources/name-11_negative_rail_names.kicad_sch");
        let sheet = sheet.replace("+5V0", positive).replace("5V0_NEG", negative);
        crate::testing::fingerprints_of(&super::Name11, &sheet)
    }

    #[test]
    fn a_board_whose_rails_name_no_voltage() {
        let sheet =
            include_str!("../../../test_schematics/sources/name-11_negative_rail_names.kicad_sch");
        let sheet = sheet
            .replace("5V0_NEG", "VBR_N")
            .replace("+5V0", "VBR")
            .replace("-12V", "VEE")
            .replace("+12V", "VAA");
        let found = crate::testing::fingerprints_of(&super::Name11, &sheet);
        let wanted = "NAME-11:net VAUX|pin U2.4";
        assert!(found.iter().any(|f| f == wanted), "{found:?}");
    }

    #[test]
    fn the_negative_half_of_a_pair_has_its_sign() {
        let other = "NAME-11:net VAUX|pin U2.4";
        assert_eq!(supplies("VBR_P", "VBR_N"), [other]);
        assert_eq!(
            supplies("VBR", "VBR_N"),
            [other, "NAME-11:net VBR_N|pin U1.4"]
        );
    }
}
