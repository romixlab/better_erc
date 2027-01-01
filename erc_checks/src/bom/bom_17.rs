//! `BOM-17` One MPN with two different values (a copy-paste part)

use super::mpns;
use super::written_value::{is_expression, is_name, names_code};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::{PartClass, PartId, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bom17;

static META: CheckMeta = CheckMeta {
    id: "BOM-17",
    category: "BOM",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Values, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

/// One value of an MPN: as written first, with its parts
struct Side {
    text: String,
    parts: BTreeSet<PartId>,
}

/// MPNs that carry the same different values, by the key of [`value_key`]
struct Conflict {
    mpns: Vec<String>,
    values: BTreeMap<String, Side>,
}

impl Conflict {
    /// Whether another MPN with these values comes from the same edited part: the values are the same, and a part
    /// carries both MPNs
    fn same_edit(&self, values: &BTreeMap<String, Side>) -> bool {
        self.values.keys().eq(values.keys())
            && self
                .values
                .values()
                .zip(values.values())
                .any(|(a, b)| !a.parts.is_disjoint(&b.parts))
    }

    fn add(&mut self, mpn: String, values: BTreeMap<String, Side>) {
        self.mpns.push(mpn);
        for (key, side) in values {
            if let Some(mine) = self.values.get_mut(&key) {
                mine.parts.extend(side.parts);
            }
        }
    }
}

/// Whether the value of such a part says what it is for (`Display` on a connector, `BOOT` on a button), not what it is
fn label(class: PartClass) -> bool {
    class.is_connector()
        || class.is_switch()
        || class.is_mechanical()
        || matches!(class, PartClass::TestPoint | PartClass::Jumper)
}

/// What a part's value is compared as: the quantity, else the text. A value that has the MPN as a word agrees with
/// every other that has it (a part with an order code per variant). `None` for an expression and for a resistor,
/// capacitor or inductor whose value is a name (`RID_BOM`): the order codes are the value then, and may be those of any
/// other part. The name of another part says what it is (`LDO_3V3`), so it is compared, but not that of a part whose
/// value is a [`label`].
fn value_key(cx: &Ctx, part: PartId, mpn: &str) -> Option<String> {
    let v = cx.values().get(part);
    let class = cx.classes().get(part);
    if label(class) {
        return None;
    }
    if let Some(q) = v.quantity() {
        return Some(format!("{:.6e} {}", q.value, q.unit.name()));
    }
    if names_code(&v.text, mpn) {
        return Some(mpn.to_uppercase());
    }
    let has_quantity = class.is_resistor() || class.is_capacitor() || class == PartClass::Inductor;
    let open = is_expression(&v.text) || (has_quantity && is_name(&v.text));
    (!open).then(|| {
        v.text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_uppercase()
    })
}

impl Check for Bom17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Parts grouped by every MPN they carry (`Mpn1`, `Mpn2`, ...); a group whose values differ once read (`4k7`
    /// and `4.7k` are one value) is a finding. DNP parts count: another variant may fit them. The MPNs of one edited
    /// part that stand against the same values are one finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let view = cx.view();
        let mut by_mpn: BTreeMap<String, (String, Vec<PartId>)> = BTreeMap::new();
        for p in cx.components() {
            for (_, mpn) in mpns(view, p) {
                let e = by_mpn
                    .entry(mpn.to_ascii_uppercase())
                    .or_insert_with(|| (mpn.to_string(), Vec::new()));
                if !e.1.contains(&p) {
                    e.1.push(p);
                }
            }
        }
        let mut conflicts: Vec<Conflict> = Vec::new();
        for (mpn, parts) in by_mpn.into_values() {
            let mut values: BTreeMap<String, Side> = BTreeMap::new();
            for p in parts {
                let text = cx.values().get(p).text.trim();
                if let Some(key) = value_key(cx, p, &mpn) {
                    let side = values.entry(key).or_insert_with(|| Side {
                        text: text.to_owned(),
                        parts: BTreeSet::new(),
                    });
                    side.parts.insert(p);
                }
            }
            if values.len() < 2 {
                continue;
            }
            match conflicts.iter_mut().find(|c| c.same_edit(&values)) {
                Some(c) => c.add(mpn, values),
                None => conflicts.push(Conflict {
                    mpns: vec![mpn],
                    values,
                }),
            }
        }
        let mut out = Vec::new();
        for Conflict { mpns, values } in conflicts {
            let mut sides: Vec<(String, Vec<PartId>)> = values
                .into_values()
                .map(|s| (s.text, s.parts.into_iter().collect()))
                .collect();
            for (_, ps) in &mut sides {
                ps.sort_by(|a, c| natural_cmp(&b.part(*a).designator, &b.part(*c).designator));
            }
            // The most used value first: the one the MPN was most likely chosen for
            sides.sort_by_key(|g| std::cmp::Reverse(g.1.len()));
            let shown: Vec<String> = sides
                .iter()
                .map(|(text, ps)| {
                    let names: Vec<&str> =
                        ps.iter().map(|p| b.part(*p).designator.as_str()).collect();
                    let text = if text.is_empty() { "(no value)" } else { text };
                    format!("{text} on {}", names.join(", "))
                })
                .collect();
            let who = if let [one] = mpns.as_slice() {
                format!("MPN {one} carries")
            } else {
                format!("MPNs {} carry", and_list(&mpns))
            };
            let mut f = cx
                .finding(&META)
                .parts(sides.iter().flat_map(|(_, ps)| ps.iter().copied()))
                .message(format!(
                    "{who} {} different values: {}",
                    sides.len(),
                    shown.join("; ")
                ))
                .fix("correct the MPN on the parts whose value was edited");
            for p in sides.iter().flat_map(|(_, ps)| ps) {
                if let Some(fact) = view.field_fact(*p, "Value") {
                    f = f.fact(
                        format!("{} Value", b.part(*p).designator),
                        &fact.value,
                        fact.source.clone(),
                    );
                }
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Bom17));

#[cfg(test)]
mod tests {
    /// Two parts of one symbol with the same MPN, each with its reference and value
    fn same_mpn(lib: &str, parts: [(&str, &str); 2]) -> String {
        let property = |name: &str, value: &str| {
            format!(
                "(property \"{name}\" \"{value}\" (at 0 0 0) (effects (font (size 1.27 1.27))))"
            )
        };
        let prefix = parts[0].0.trim_end_matches(|c: char| c.is_ascii_digit());
        let placed: String = (1..)
            .zip(parts)
            .map(|(n, (reference, value))| {
                let fields = property("Reference", reference)
                    + &property("Value", value)
                    + &property("Mpn1", "PH2-02-UA");
                format!(
                    "(symbol (lib_id \"{lib}\") (at {}.8 50.8 0) (unit 1) (in_bom yes) (on_board yes) (dnp no) \
                     (uuid \"b1700000-0000-4000-8000-00000000000{n}\") {fields} (instances (project \"t\" \
                     (path \"/b1700000-0000-4000-8000-000000000000\" (reference \"{reference}\") (unit 1)))))",
                    n * 50
                )
            })
            .collect();
        let name = lib.split_once(':').map_or(lib, |(_, name)| name);
        format!(
            "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") \
             (uuid \"b1700000-0000-4000-8000-000000000000\") (paper \"A4\") (lib_symbols \
             (symbol \"{lib}\" (in_bom yes) (on_board yes) {} {} (symbol \"{name}_1_1\" \
             (pin passive line (at -5.08 0 0) (length 2.54) (name \"A\") (number \"1\")) \
             (pin passive line (at -5.08 -2.54 0) (length 2.54) (name \"B\") (number \"2\"))))) \
             {placed} (sheet_instances (path \"/\" (page \"1\"))))",
            property("Reference", prefix),
            property("Value", name),
        )
    }

    /// Two headers of one MPN that name their use, two buttons and two test points; two drivers of one MPN say what
    /// they are
    #[test]
    fn a_value_that_is_a_label() {
        let found = |lib: &str, parts: [(&str, &str); 2]| {
            crate::testing::fingerprints_of(&super::Bom17, &same_mpn(lib, parts))
        };
        for (lib, parts) in [
            (
                "Connector:Conn_01x02_Pin",
                [("J2", "SWD"), ("J3", "Display")],
            ),
            ("Switch:SW_Push", [("SW1", "RESET"), ("SW2", "BOOT")]),
            (
                "Connector:TestPoint_2Pole",
                [("TP1", "3V3"), ("TP2", "GND")],
            ),
        ] {
            assert_eq!(found(lib, parts), Vec::<String>::new(), "{lib}");
        }
        let drivers = found("Driver:DRV", [("U1", "DRV_12V"), ("U2", "DRV_5V")]);
        assert_eq!(drivers, ["BOM-17:part U1|part U2"]);
    }

    #[test]
    fn one_mpn_two_values() {
        // R1 and R2 share RC0402FR-074K7L as 4k7 and 4.7k; R3 carries it as 100k; C1, C2 differ in MPN
        assert_eq!(
            crate::testing::fingerprints(&super::Bom17, "bom-17_mpn_values"),
            ["BOM-17:part R1|part R2|part R3"]
        );
    }

    /// R3 and R4 have names for the values that their order codes give, and R6 an expression: neither stands against
    /// R1, R2 and R5. D2 names the order code of each variant, so it agrees with D1 and D3. C3 is a copy of C1 and C2
    /// with its value edited: one finding for its three order codes. D5 says other than D4 with the same code,
    /// and so does the regulator U2 with U1: the names of ICs are compared.
    #[test]
    fn names_and_order_codes_as_values() {
        assert_eq!(
            crate::testing::fingerprints(&super::Bom17, "bom-17_order_codes"),
            [
                "BOM-17:part C1|part C2|part C3",
                "BOM-17:part D4|part D5",
                "BOM-17:part U1|part U2",
            ]
        );
    }
}
