//! `LIB-32` Variant's symbol has other pins than the base symbol

use super::lib_1::functions;
use crate::meta::*;
use crate::text::{and_list, first_of, pin_list};
use crate::{Ctx, Finding};
use erc_model::{
    Board, EcadPinType, PartId, PartVariant, PinDef, PinId, PinMapChoice, Provenance, SymbolDef,
};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib32;

static META: CheckMeta = CheckMeta {
    id: "LIB-32",
    category: "LIB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph],
    overlaps: &[],
    params: &[],
};

/// How many pins a message names before it counts the rest
const NAMED_MAX: usize = 6;

/// The pins of a symbol by the pad they go to
type Pads<'b> = BTreeMap<String, Vec<&'b PinDef>>;

fn pads<'b>(def: &'b SymbolDef, footprint: &str, choice: &PinMapChoice) -> Pads<'b> {
    let mut out = Pads::new();
    // The second body style draws the same pins again
    let pins = def.pins.iter().filter(|p| p.body_style <= 1);
    for pin in pins.filter(|p| !p.number.is_empty()) {
        for pad in def.pads_of(footprint, choice, &pin.number) {
            out.entry(pad).or_default().push(pin);
        }
    }
    out
}

/// One word for the grounds of a chip, which symbols name as they like
fn word(function: String) -> String {
    match function.as_str() {
        "VSS" | "VSSA" | "VSSD" | "AGND" | "DGND" | "PGND" | "SGND" | "EP" | "PAD" | "EPAD"
        | "TAB" => "GND".to_owned(),
        _ => function,
    }
}

fn words(pins: &[&PinDef]) -> BTreeSet<String> {
    let names = pins.iter().flat_map(|p| functions(&p.name));
    names.map(word).collect()
}

/// Whether the part has nothing at the pad
fn is_open(pins: &[&PinDef]) -> bool {
    let named_open = |p: &&PinDef| {
        let words = functions(&p.name);
        !words.is_empty()
            && words
                .iter()
                .all(|w| matches!(w.as_str(), "NC" | "DNC" | "NIC"))
    };
    pins.iter()
        .all(|p| p.etype == EcadPinType::NoConnect || named_open(p))
}

/// How the pads of two symbols differ
#[derive(Debug, Default, PartialEq, Eq)]
struct Differences {
    /// Pads where one symbol has a function that the other has at another pad
    moved: Vec<String>,
    /// Wired pads that the variant's symbol has no pin for
    missing: Vec<String>,
    /// Pads that only the variant's symbol has a pin for
    extra: Vec<String>,
}

impl Differences {
    /// The pads of the `base` symbol against those of the `other`. A name that one of them has nowhere is another way
    /// to write it, or a function the other part lacks: nothing is said of it. `net_at` gives the net of a wired pad:
    /// a function that moved to a pad on the same net (`EN` tied to `IN`, a spare pin on ground) still has its net.
    fn between<N: PartialEq>(
        base: &Pads,
        other: &Pads,
        net_at: impl Fn(&str) -> Option<N>,
    ) -> Differences {
        let is_wired = |pad: &str| net_at(pad).is_some();
        // Whether `side` has one of the functions at other pads, and none of them on the net of this one
        let elsewhere = |side: &Pads, pad: &str, wanted: &BTreeSet<String>| {
            let here = net_at(pad);
            let mut at = side
                .iter()
                .filter(|(p, pins)| *p != pad && !words(pins).is_disjoint(wanted))
                .peekable();
            at.peek().is_some() && !at.any(|(p, _)| here.is_some() && net_at(p) == here)
        };
        // Whether the variant's function also sits on a pad where the base part has it
        let is_served = |pad: &str, wanted: &BTreeSet<String>| {
            other.iter().any(|(p, pins)| {
                let has = |pins: &[&PinDef]| !words(pins).is_disjoint(wanted);
                p != pad && has(pins) && base.get(p).is_some_and(|pins| has(pins))
            })
        };
        let mut out = Differences::default();
        for (pad, here) in base {
            let Some(there) = other.get(pad) else {
                if is_wired(pad) && !is_open(here) {
                    out.missing.push(pad.clone());
                }
                continue;
            };
            let (was, is) = (words(here), words(there));
            if was.is_empty() || is.is_empty() || !was.is_disjoint(&is) || is_open(there) {
                continue;
            }
            let has_moved = if is_open(here) {
                elsewhere(base, pad, &is) && (is_wired(pad) || !is_served(pad, &is))
            } else {
                elsewhere(other, pad, &was) || elsewhere(base, pad, &is)
            };
            if has_moved {
                out.moved.push(pad.clone());
            }
        }
        let only_there = other.iter().filter(|(pad, _)| !base.contains_key(*pad));
        for (pad, pins) in only_there {
            if !is_open(pins) && !is_served(pad, &words(pins)) {
                out.extra.push(pad.clone());
            }
        }
        out
    }

    fn is_none(&self) -> bool {
        *self == Differences::default()
    }

    /// An error when a function of the variant's part is not where the board has its net, else a warning
    fn severity(&self) -> Severity {
        if self.moved.is_empty() && self.extra.is_empty() {
            Severity::Warning
        } else {
            Severity::Error
        }
    }
}

/// The names of the pins at a pad
fn name(pads: &Pads, pad: &str) -> String {
    let names: BTreeSet<&str> = pads[pad].iter().map(|p| p.name.as_str()).collect();
    names.into_iter().collect::<Vec<_>>().join(", ")
}

/// The variants that draw a part with one other symbol, or its own with another pin map
fn drawn_apart<'b>(cx: &Ctx<'b>, part: PartId) -> Vec<Vec<&'b PartVariant>> {
    let b = cx.board();
    let p = b.part(part);
    let mut out: Vec<Vec<&PartVariant>> = Vec::new();
    for v in &p.variants {
        let is_other = v.symbol.is_some() || v.pin_map != PinMapChoice::default();
        let is_checked = cx.variant.is_none_or(|checked| checked == v.variant);
        // Another footprint has pads of its own, which the board does not show beside the base part's
        let of_variant = b.field(part, "Footprint", Some(v.variant));
        if !is_other
            || !is_checked
            || !b.fitted(part, Some(v.variant))
            || of_variant != p.field("Footprint")
        {
            continue;
        }
        let same =
            |of: &&mut Vec<&PartVariant>| of[0].symbol == v.symbol && of[0].pin_map == v.pin_map;
        match out.iter_mut().find(same) {
            Some(of) => of.push(v),
            None => out.push(vec![v]),
        }
    }
    out
}

/// The pin of `part` at a pad
fn pin_at(b: &Board, part: PartId, pad: &str) -> Option<PinId> {
    b.pins_by_number(part, pad).next()
}

fn finding(cx: &Ctx, part: PartId, variants: &[&PartVariant]) -> Option<Finding> {
    let b = cx.board();
    let p = b.part(part);
    let own = &b.symbols[p.symbol?.index()];
    let first = variants.first()?;
    let symbol = first.symbol.map_or(own, |s| &b.symbols[s.index()]);
    let footprint = p.field("Footprint").unwrap_or("");
    let base = pads(own, footprint, &p.units.first()?.pin_map);
    let other = pads(symbol, footprint, &first.pin_map);
    // A symbol whose pins are not known has nothing to compare
    if base.is_empty() || other.is_empty() {
        return None;
    }
    let net_at = |pad: &str| {
        let mut nets = b.pins_by_number(part, pad).filter_map(|q| b.pin(q).net);
        nets.find(|n| b.net(*n).pins.len() > 1)
    };
    let found = Differences::between(&base, &other, net_at);
    if found.is_none() {
        return None;
    }
    let pin = |pad: &String| {
        pin_at(b, part, pad).map_or_else(|| format!("pad {pad}"), |q| pin_list(cx, &[q]))
    };
    let mut said = Vec::new();
    if !found.moved.is_empty() {
        let moved = found.moved.iter();
        let each = moved.map(|pad| format!("{} is {}", pin(pad), name(&other, pad)));
        said.push(first_of(&each.collect::<Vec<_>>(), NAMED_MAX));
    }
    if !found.missing.is_empty() {
        let missing: Vec<String> = found.missing.iter().map(pin).collect();
        said.push(format!(
            "it has no pin for {}",
            first_of(&missing, NAMED_MAX)
        ));
    }
    if !found.extra.is_empty() {
        let extra = found.extra.iter();
        let each = extra.map(|pad| format!("{pad} ({})", name(&other, pad)));
        said.push(format!(
            "the schematic gives no net to its pin {}",
            first_of(&each.collect::<Vec<_>>(), NAMED_MAX)
        ));
    }
    let names: Vec<String> = variants
        .iter()
        .map(|v| format!("`{}`", b.variants[v.variant.index()].name))
        .collect();
    let drawn_with = if first.symbol.is_some() {
        format!("the symbol {}", symbol.name)
    } else {
        "another pin map".to_owned()
    };
    let at = found.moved.iter().chain(&found.missing);
    Some(
        cx.finding(&META)
            .part(part)
            .pins(at.filter_map(|pad| pin_at(b, part, pad)))
            .severity(found.severity())
            .key(&symbol.name)
            .message(format!(
                "In variant {} {} has {drawn_with}, whose pins are not those of {}: {}",
                and_list(&names),
                p.designator,
                own.name,
                said.join("; ")
            ))
            .fact(
                "variant symbol",
                &symbol.name,
                Provenance::Schematic {
                    file: b.sheet(p.sheet).file.clone(),
                },
            )
            .fix(
                "fit a part with the pinout of the base part, or give each part a place of its own on the board and \
                 fit one of them per variant",
            )
            .build(),
    )
}

impl Check for Lib32 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each part that a variant draws with another symbol or pin map: the functions at each pad against those of the
    /// base symbol. The board is wired for the base symbol, so a function at another pad meets a wrong net. One finding
    /// per part and symbol.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.components()
            .flat_map(|part| {
                let apart = drawn_apart(cx, part);
                apart
                    .into_iter()
                    .filter_map(move |variants| finding(cx, part, &variants))
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib32));

#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(pins: &[(&str, &str)]) -> SymbolDef {
        let pin = |(number, name): &(&str, &str)| PinDef {
            number: (*number).to_owned(),
            name: (*name).to_owned(),
            unit: 1,
            body_style: 1,
            etype: EcadPinType::Passive,
            style: "line".to_owned(),
            hidden: false,
            alternates: Vec::new(),
        };
        SymbolDef {
            pins: pins.iter().map(pin).collect(),
            ..SymbolDef::default()
        }
    }

    /// Moved, missing and extra pads, with every pad but those named NC on a net of its own
    fn between(base: &[(&str, &str)], other: &[(&str, &str)]) -> [Vec<String>; 3] {
        between_on(base, other, |pad| {
            let wired = |(number, name): &&(&str, &str)| *number == pad && *name != "NC";
            base.iter().find(wired).map(|_| pad.to_owned())
        })
    }

    fn between_on(
        base: &[(&str, &str)],
        other: &[(&str, &str)],
        net_at: impl Fn(&str) -> Option<String>,
    ) -> [Vec<String>; 3] {
        let (one, two) = (symbol(base), symbol(other));
        let choice = PinMapChoice::default();
        let found =
            Differences::between(&pads(&one, "", &choice), &pads(&two, "", &choice), net_at);
        [found.moved, found.missing, found.extra]
    }

    fn none() -> [Vec<String>; 3] {
        Default::default()
    }

    const LDO: [(&str, &str); 5] = [
        ("1", "IN"),
        ("2", "GND"),
        ("3", "EN"),
        ("4", "NC"),
        ("5", "OUT"),
    ];

    #[test]
    fn exchanged_pins() {
        let other = [
            ("1", "EN"),
            ("2", "GND"),
            ("3", "IN"),
            ("4", "NC"),
            ("5", "OUT"),
        ];
        let [moved, missing, extra] = between(&LDO, &other);
        assert_eq!(moved, ["1", "3"]);
        assert!(missing.is_empty() && extra.is_empty());
    }

    /// The board ties EN to IN and the spare pad 4 to ground: the variant's part gets the right nets all the same
    #[test]
    fn a_function_moved_on_its_net() {
        let on_board = |pad: &str| {
            let net = match pad {
                "1" | "3" => "VIN",
                "2" | "4" => "GND",
                _ => "VOUT",
            };
            Some(net.to_owned())
        };
        let exchanged = [
            ("1", "EN"),
            ("2", "GND"),
            ("3", "IN"),
            ("4", "GND"),
            ("5", "OUT"),
        ];
        assert_eq!(between_on(&LDO, &exchanged, on_board), none());
        // Ground and output exchanged is wrong on the same board
        let wrong = [
            ("1", "IN"),
            ("2", "OUT"),
            ("3", "EN"),
            ("4", "NC"),
            ("5", "GND"),
        ];
        assert_eq!(between_on(&LDO, &wrong, on_board)[0], ["2", "5"]);
    }

    #[test]
    fn the_same_pins_by_other_names() {
        let other = [
            ("1", "VIN"),
            ("2", "VSS"),
            ("3", "~{SHDN}"),
            ("4", "BYP"),
            ("5", "VOUT"),
            // An exposed pad on the ground that pin 2 already has
            ("6", "GND"),
        ];
        assert_eq!(between(&LDO, &other), none());
        // The variant's part needs less of the board
        let less = [
            ("1", "IN"),
            ("2", "GND"),
            ("3", "NC"),
            ("4", "NC"),
            ("5", "OUT"),
        ];
        assert_eq!(between(&LDO, &less), none());
        // Names that are numbers say nothing
        assert_eq!(
            between(&[("1", "1"), ("2", "2")], &[("1", "2"), ("2", "1")]),
            none()
        );
    }

    #[test]
    fn a_function_on_an_open_pad() {
        let other = [
            ("1", "NC"),
            ("2", "GND"),
            ("3", "EN"),
            ("4", "IN"),
            ("5", "OUT"),
        ];
        assert_eq!(between(&LDO, &other)[0], ["4"]);
    }

    #[test]
    fn pins_on_one_side_only() {
        let other = [("1", "IN"), ("2", "GND"), ("5", "OUT"), ("6", "SENSE")];
        let [moved, missing, extra] = between(&LDO, &other);
        assert!(moved.is_empty());
        assert_eq!(missing, ["3"]);
        assert_eq!(extra, ["6"]);
    }

    /// U1's variant exchanges IN and EN, and U4's has no enable pin (a warning). U2's names the same pins otherwise,
    /// and U3 is not fitted in the variant.
    #[test]
    fn on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&Lib32, "lib-32_variant_pins"),
            [
                "LIB-32:part U1|pin U1.1|pin U1.3",
                "LIB-32:part U4|pin U4.3",
            ]
        );
    }
}
