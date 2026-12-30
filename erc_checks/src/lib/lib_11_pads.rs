//! The symbol of a transistor, a diode or a shunt reference against the pads of its package: those that the part data
//! names, and those of a KiCad footprint library with one order for all its parts. A part of `LIB-11`.

use super::lib_18::{Numbering, numbered_as_package};
use super::terminals::{Ends, Family, Terminal, alike, ends, number};
use crate::Ctx;
use erc_model::layout::FootprintId;
use erc_model::{PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The names of the package's pads that tell which pin is which (`_GDS`), so that pad 1 is not lead 1
fn states_pin_order(name: &str) -> bool {
    name.split(['_', '-']).any(|word| {
        let letters: BTreeSet<char> = word.chars().collect();
        let all_of = |set: &str| word.len() == 3 && letters == set.chars().collect();
        let diode = word.len() == 3
            && letters.is_subset(&BTreeSet::from(['A', 'K', 'N']))
            && letters.contains(&'A')
            && letters.contains(&'K');
        all_of("GDS") || all_of("BCE") || diode
    })
}

/// Whether the pads of a part's footprint are known to have the numbers of its package's leads
pub(super) fn has_the_numbers_of_its_package(cx: &Ctx, part: PartId) -> bool {
    let Some(lib_id) = cx.view().field(part, "Footprint") else {
        return false;
    };
    let ordered = |lib_id: &str| {
        let name = lib_id.rsplit(':').next().unwrap_or(lib_id);
        Numbering::of(lib_id).filter(|_| !states_pin_order(name))
    };
    let Some(layout) = cx.board().layout.as_ref() else {
        return ordered(lib_id).is_some();
    };
    let mut placed = layout
        .footprints
        .iter()
        .enumerate()
        .filter(|(_, f)| f.part == Some(part))
        .peekable();
    if placed.peek().is_none() {
        return ordered(lib_id).is_some();
    }
    placed.all(|(i, f)| {
        let local = layout.local_footprint(FootprintId::from_index(i));
        ordered(&f.lib_id).and_then(|n| numbered_as_package(n, &local.pads)) == Some(true)
    })
}

/// A pin of the symbol and what its name and the datasheet's name of the pad say
struct Compared<'c> {
    pin: PinId,
    drawn: Ends,
    real: Ends,
    real_name: &'c str,
}

/// What each pin is in the symbol and in the part data, where both names tell an end of the part
fn compared<'c>(
    cx: &'c Ctx,
    part: PartId,
    names: &'c BTreeMap<String, String>,
) -> Option<Vec<Compared<'c>>> {
    let b = cx.board();
    let reads_as = |family: Family, end: Terminal| {
        names
            .values()
            .filter_map(|n| ends(n, family))
            .any(|e| e.iter().any(|(t, _)| *t == end))
    };
    let referenced = reads_as(Family::Reference, Terminal::Reference)
        && reads_as(Family::Reference, Terminal::Cathode);
    let family = match Family::of(cx.classes().get(part))? {
        Family::Diode if referenced => Family::Reference,
        Family::Reference if !referenced => return None,
        other => other,
    };
    let pins = b.part(part).pins.iter().filter_map(|&pin| {
        let real_name = names.get(&b.pin(pin).number)?;
        Some(Compared {
            pin,
            drawn: ends(&b.pin(pin).name, family)?,
            real: ends(real_name, family)?,
            real_name,
        })
    });
    Some(pins.collect())
}

/// Whether the part is one whose ends `LIB-11` compares with these pad names
pub(super) fn is_compared(cx: &Ctx, part: PartId, names: &BTreeMap<String, String>) -> bool {
    compared(cx, part, names).is_some_and(|pins| !pins.is_empty())
}

/// Whether a pad is open inside the part and the symbol repeats on it the end of a pad that is drawn right
fn is_repeated(pins: &[Compared], c: &Compared) -> bool {
    let is_open = c.real.iter().all(|(t, _)| *t == Terminal::Open);
    is_open
        && pins
            .iter()
            .any(|o| alike(&o.drawn, &c.drawn) && alike(&o.drawn, &o.real))
}

/// The pins whose name tells another end than the datasheet does, `pad 1 is D in the symbol and G in the datasheet`
fn misplaced(cx: &Ctx, pins: &[Compared]) -> Vec<String> {
    pins.iter()
        .filter(|c| !alike(&c.drawn, &c.real) && !is_repeated(pins, c))
        .map(|c| {
            let pin = cx.board().pin(c.pin);
            format!(
                "pad {} is {} in the symbol and {} in the datasheet",
                pin.number, pin.name, c.real_name
            )
        })
        .collect()
}

/// The pins that the symbol draws as one transistor or diode of several and the datasheet gives to two, `pads 1, 2 and
/// 3`. The symbol tells them by the number in each name, else by its units.
fn crossed(cx: &Ctx, pins: &[Compared]) -> Vec<String> {
    let b = cx.board();
    let own: Vec<(&Compared, u32)> = pins
        .iter()
        .filter_map(|c| Some((c, number(&c.real)?)))
        .collect();
    let by_name: Option<Vec<u32>> = own.iter().map(|(c, _)| number(&c.drawn)).collect();
    let by_unit = || -> Option<Vec<u32>> {
        let units: Vec<u32> = own.iter().map(|(c, _)| b.pin(c.pin).unit).collect();
        let several = units.iter().collect::<BTreeSet<_>>().len() > 1;
        (several && !units.contains(&0)).then_some(units)
    };
    let Some(groups) = by_name.or_else(by_unit) else {
        return Vec::new();
    };
    let mut sets: BTreeMap<u32, Vec<(&Compared, u32)>> = BTreeMap::new();
    for (pin, group) in own.into_iter().zip(groups) {
        sets.entry(group).or_default().push(pin);
    }
    sets.values()
        .filter(|set| set.iter().any(|(_, real)| *real != set[0].1))
        .map(|set| {
            let pads: Vec<String> = set
                .iter()
                .map(|(c, _)| format!("{} ({})", b.pin(c.pin).number, c.real_name))
                .collect();
            format!(
                "the symbol draws pads {} as one part, and the datasheet gives them to two",
                crate::text::and_list(&pads)
            )
        })
        .collect()
}

/// Parts with one symbol and one package that differ in the same way
pub(super) struct Wrong {
    pub symbol: String,
    pub footprint: String,
    /// The entry of the part data
    pub entry: String,
    /// What is wrong, pad by pad
    pub what: Vec<String>,
}

/// The fitted parts whose symbol has other pins on the pads than the datasheet, by what is wrong
pub(super) fn against_the_datasheet(cx: &Ctx) -> Vec<(Wrong, Vec<PartId>)> {
    let b = cx.board();
    let mut found: BTreeMap<(String, String, String, Vec<String>), Vec<PartId>> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        let Some(entry) = cx.part_data().get(part) else {
            continue;
        };
        let Some(pads) = &entry.data.pads else {
            continue;
        };
        let Some(pins) = compared(cx, part, &pads.names) else {
            continue;
        };
        let mut what = misplaced(cx, &pins);
        if what.is_empty() {
            what = crossed(cx, &pins);
        }
        if what.is_empty() || !has_the_numbers_of_its_package(cx, part) {
            continue;
        }
        let footprint = cx.view().field(part, "Footprint").unwrap_or_default();
        let key = (
            b.part(part).lib_id.clone(),
            footprint.to_owned(),
            entry.entry.clone(),
            what,
        );
        found.entry(key).or_default().push(part);
    }
    found
        .into_iter()
        .map(|((symbol, footprint, entry, what), parts)| {
            let wrong = Wrong {
                symbol,
                footprint,
                entry,
                what,
            };
            (wrong, parts)
        })
        .collect()
}

/// What pad 1 is in a footprint of KiCad's own libraries whose parts all have two pads in one order
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FirstPad {
    Cathode,
    Positive,
}

/// The rule of KiCad's libraries for a footprint with two pads: a diode or an LED has its cathode on pad 1, a polarized
/// capacitor its positive end. `None` for another library, and for an LED or diode body with a layout of its own.
pub(super) fn first_pad(lib_id: &str) -> Option<FirstPad> {
    let (library, name) = lib_id.split_once(':')?;
    let digits_first = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
    match library {
        "Diode_SMD" => {
            let body = name.strip_prefix("D_")?;
            let known = ["SOD-", "MELF", "MiniMELF", "MicroMELF"];
            let square = ["SMA", "SMB", "SMC"]
                .iter()
                .any(|s| body == *s || body.strip_prefix(s) == Some("_Handsoldering"));
            (digits_first(body) || square || known.iter().any(|k| body.starts_with(k)))
                .then_some(FirstPad::Cathode)
        }
        "Diode_THT" => name.starts_with("D_").then_some(FirstPad::Cathode),
        "LED_SMD" => {
            let chip = name.strip_prefix("LED_")?;
            (digits_first(chip) && chip.contains("Metric")).then_some(FirstPad::Cathode)
        }
        "LED_THT" => {
            // `LED_D5.0mm`; `LED_D5.0mm-3` and `LED_D5.0mm-4_RGB` have more pads
            let round = name.strip_prefix("LED_D")?.split('_').next()?;
            (digits_first(round) && round.ends_with("mm")).then_some(FirstPad::Cathode)
        }
        "Capacitor_SMD" | "Capacitor_THT" | "Capacitor_Tantalum_SMD" => {
            name.starts_with("CP_").then_some(FirstPad::Positive)
        }
        _ => None,
    }
}

/// Whether the part has two pins that name its ends the other way round than `first` says: 1 for the anode or the
/// negative end, 2 for the other
pub(super) fn turned_round(cx: &Ctx, part: PartId, first: FirstPad) -> bool {
    let b = cx.board();
    let &[one, other] = b.part(part).pins.as_slice() else {
        return false;
    };
    let (mut one, mut other) = (b.pin(one), b.pin(other));
    if one.number == "2" {
        std::mem::swap(&mut one, &mut other);
    }
    if one.number != "1" || other.number != "2" {
        return false;
    }
    match first {
        FirstPad::Positive => {
            matches!(one.name.as_str(), "-" | "NEG") && matches!(other.name.as_str(), "+" | "POS")
        }
        FirstPad::Cathode => {
            let only = |name: &str, end| {
                ends(name, Family::Diode).is_some_and(|e| e.iter().all(|(t, _)| *t == end))
            };
            only(&one.name, Terminal::Anode) && only(&other.name, Terminal::Cathode)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_repeated_on_open_pads() {
        let of = |names: [(&str, &'static str); 3]| -> Vec<Compared<'static>> {
            names
                .into_iter()
                .enumerate()
                .map(|(i, (drawn, real))| Compared {
                    pin: PinId::from_index(i),
                    drawn: ends(drawn, Family::Diode).unwrap(),
                    real: ends(real, Family::Diode).unwrap(),
                    real_name: real,
                })
                .collect()
        };
        let twice = of([("A", "A"), ("A", "NC"), ("K", "K")]);
        assert!(is_repeated(&twice, &twice[1]));
        // The anode is on the open pad alone
        let moved = of([("K", "A"), ("A", "NC"), ("K", "K")]);
        assert!(!is_repeated(&moved, &moved[1]) && !is_repeated(&moved, &moved[0]));
    }

    #[test]
    fn names_with_a_pin_order() {
        for name in ["SOT-23_GDS", "TO-92_BEC", "SOT-23_ANK", "D_SOT-23_KAN"] {
            assert!(states_pin_order(name), "{name}");
        }
        for name in ["SOT-23", "SOT-323_SC-70", "SOT-23_Handsoldering", "D_SMA"] {
            assert!(!states_pin_order(name), "{name}");
        }
    }

    #[test]
    fn first_pads_of_the_kicad_libraries() {
        use FirstPad::*;
        for (name, wanted) in [
            ("Diode_SMD:D_SOD-323", Some(Cathode)),
            ("Diode_SMD:D_SMB", Some(Cathode)),
            ("Diode_SMD:D_SMB_Modified", None),
            ("Diode_SMD:D_Powermite_LargeAnode", None),
            ("Diode_THT:D_DO-41_SOD81_P10.16mm_Horizontal", Some(Cathode)),
            ("LED_SMD:LED_0603_1608Metric", Some(Cathode)),
            ("LED_SMD:LED_Yuji_5730", None),
            ("LED_SMD:LED_RGB_5050-6", None),
            ("LED_THT:LED_D5.0mm", Some(Cathode)),
            ("LED_THT:LED_D5.0mm-3", None),
            ("Capacitor_SMD:CP_Elec_10x10", Some(Positive)),
            ("Capacitor_SMD:C_0603_1608Metric", None),
            ("Private:D_SOD-323", None),
        ] {
            assert_eq!(first_pad(name), wanted, "{name}");
        }
    }
}
