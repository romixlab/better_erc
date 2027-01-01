//! `DRAW-30` Several power symbols of one rail on one pin group

use super::{location, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::scene::{PinRef, Scene};
use erc_model::geometry::{Dir, DrawnSymbol};
use std::collections::BTreeSet;

pub struct Draw30;

const MAX_PER_GROUP: Param = Param {
    name: "max_symbols_per_rail",
    default: 1.0,
    unit: "",
    doc: "power or ground symbols a pin group may have",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-30",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[MAX_PER_GROUP],
};

/// The rail a pin reaches by a tie that touches no other part, and that tie's power symbols
fn rail_of<'s>(scene: &Scene<'s>, pin: PinRef) -> Option<(&'s str, Vec<usize>)> {
    let g = scene.geometry;
    let tie = scene.ties.iter().find(|t| t.pins.contains(&pin))?;
    // A PWR_FLAG says where the rail's power comes in; it is no symbol of the rail
    let power = |s: &&PinRef| {
        let symbol = &g.symbols[s.symbol];
        symbol.power && symbol.value != "PWR_FLAG"
    };
    let symbols: Vec<usize> = tie.pins.iter().filter(power).map(|p| p.symbol).collect();
    let others = tie
        .pins
        .iter()
        .any(|p| !g.symbols[p.symbol].power && p.symbol != pin.symbol);
    let first = *symbols.first()?;
    (!others).then(|| (g.symbols[first].value.as_str(), symbols))
}

/// The visible pins of one side, in order along it
fn side_pins(s: &DrawnSymbol, side: Dir) -> Vec<usize> {
    let mut pins: Vec<usize> = (0..s.pins.len())
        .filter(|p| !s.pins[*p].hidden && s.pins[*p].outward == side)
        .collect();
    pins.sort_by_key(|p| {
        let at = s.pins[*p].at;
        if side.is_horizontal() { at.y } else { at.x }
    });
    pins
}

fn names(s: &DrawnSymbol, pins: &[usize]) -> String {
    let n: Vec<&str> = pins.iter().map(|p| s.pins[*p].number.as_str()).collect();
    n.join(", ")
}

/// The finding on a run of pins of one symbol
fn finding(
    cx: &Ctx,
    scene: &Scene,
    symbol: usize,
    pins: &[usize],
    rail: &str,
    power: &BTreeSet<usize>,
) -> Option<Finding> {
    let g = scene.geometry;
    let s = &g.symbols[symbol];
    let sheet = sheet_subject(cx, scene);
    let p = s.pins[pins[0]].at;
    let item = scene.pin_item(PinRef {
        symbol,
        pin: pins[0],
    })?;
    let list = names(s, pins);
    let mut f = cx
        .finding(&META)
        .subject(sheet)
        .item(sheet, format!("{} pins {list}", s.reference))
        .location(location(scene, item, p));
    for n in power {
        if let Some(i) = scene.items.iter().find(|i| i.owner == Some(*n)) {
            f = f.location(location(scene, i, g.symbols[*n].at));
        }
    }
    Some(
        f.message(format!(
            "{} pins {list} have {} {rail} symbols, from {}",
            s.reference,
            power.len(),
            cx.units().xy(p.x, p.y)
        ))
        .fix("wire the pins together to one symbol")
        .build(),
    )
}

/// The runs of next-door pins on one rail along a side: where each starts and ends, the rail, its symbols
fn runs<'s>(
    rails: &[Option<(&'s str, Vec<usize>)>],
) -> Vec<(usize, usize, &'s str, BTreeSet<usize>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < rails.len() {
        let Some((rail, _)) = &rails[i] else {
            i += 1;
            continue;
        };
        let same = |r: &&Option<(&str, Vec<usize>)>| r.as_ref().is_some_and(|(n, _)| n == rail);
        let end = i + rails[i..].iter().take_while(same).count();
        out.push((i, end, *rail, symbols_of(&rails[i..end])));
        i = end;
    }
    out
}

/// The power symbols these pins reach
fn symbols_of(rails: &[Option<(&str, Vec<usize>)>]) -> BTreeSet<usize> {
    let reached = rails.iter().flatten();
    reached.flat_map(|(_, s)| s.iter().copied()).collect()
}

/// Whether each pin is a shell or shield pin of the part
fn shells(cx: &Ctx, s: &DrawnSymbol, pins: &[usize]) -> Vec<bool> {
    let board = cx.board();
    let part = board.part_by_designator(&s.reference);
    let of_part = || part.iter().flat_map(|p| &board.part(*p).pins);
    let shell = |p: &usize| {
        let number = &s.pins[*p].number;
        let mut same = of_part().map(|q| board.pin(*q));
        same.any(|q| q.number == *number && is_shell_pin(q))
    };
    pins.iter().map(shell).collect()
}

impl Check for Draw30 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Runs of next-door pins of one side on one rail, each pin reaching it by a tie of this part alone. Parts of
    /// two pins are left out: a decoupling capacitor keeps its own symbols. A connector's shell and its ground
    /// contacts are two groups: a symbol each keeps their connection visible apart.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let max = cx.param(&META, MAX_PER_GROUP.name) as usize;
        let mut out = Vec::new();
        for scene in cx.scenes() {
            for (symbol, s) in scene.geometry.symbols.iter().enumerate() {
                if s.power || s.pins.iter().filter(|p| !p.hidden).count() <= 2 {
                    continue;
                }
                for side in [Dir::Left, Dir::Right, Dir::Up, Dir::Down] {
                    let pins = side_pins(s, side);
                    let rail = |p: &usize| rail_of(scene, PinRef { symbol, pin: *p });
                    let rails: Vec<_> = pins.iter().map(rail).collect();
                    for (start, end, rail, power) in runs(&rails) {
                        if power.len() <= max {
                            continue;
                        }
                        let mut at = start;
                        for same in shells(cx, s, &pins[start..end]).chunk_by(|a, b| a == b) {
                            let group = at..at + same.len();
                            at = group.end;
                            let power = symbols_of(&rails[group.clone()]);
                            if power.len() > max {
                                out.extend(finding(cx, scene, symbol, &pins[group], rail, &power));
                            }
                        }
                    }
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw30));

#[cfg(test)]
mod tests {
    /// A connector with these pins, number and name each, down its left side, every one but VBUS on a ground symbol of its own
    fn grounded(pins: &[(&str, &str)]) -> String {
        with_flags(pins, &[])
    }

    /// [`grounded`], with a `PWR_FLAG` also on the pins at these places
    fn with_flags(pins: &[(&str, &str)], flags: &[usize]) -> String {
        let font = "(effects (font (size 1.27 1.27)))";
        let property = |name: &str, value: &str| {
            format!("(property \"{name}\" \"{value}\" (at 0 0 0) {font})")
        };
        let fields = |reference: &str, value: &str| {
            property("Reference", reference) + &property("Value", value)
        };
        let row = |i: usize| 2.54 * i as f64;
        let drawn: String = (0..pins.len())
            .map(|i| {
                let (number, name) = pins[i];
                let y = -row(i);
                format!(
                    "(pin passive line (at -7.62 {y} 0) (length 2.54) (name \"{name}\" {font}) (number \"{number}\" {font}))"
                )
            })
            .collect();
        let placed = |lib: &str, reference: &str, x: f64, y: f64, n: usize| {
            format!(
                "(symbol (lib_id \"Test:{lib}\") (at {x} {y} 0) (unit 1) (in_bom yes) (on_board yes) \
                 (uuid \"eb000000-0000-4000-8000-0000000001{n:02}\") {} (instances (project \"t\" \
                 (path \"/eb000000-0000-4000-8000-000000000000\" (reference \"{reference}\") (unit 1)))))",
                fields(reference, lib)
            )
        };
        let grounds: String = (0..pins.len())
            .filter(|i| pins[*i].1 != "VBUS")
            .map(|i| placed("GND", &format!("#PWR0{i}"), 43.18, 50.8 + row(i), i + 1))
            .collect();
        let flags: String = flags
            .iter()
            .map(|i| {
                placed(
                    "PWR_FLAG",
                    &format!("#FLG0{i}"),
                    43.18,
                    50.8 + row(*i),
                    i + 50,
                )
            })
            .collect();
        format!(
            "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") \
             (uuid \"eb000000-0000-4000-8000-000000000000\") (paper \"A4\") (lib_symbols \
             (symbol \"Test:Conn\" {} (symbol \"Conn_1_1\" (rectangle (start -5.08 2.54) (end 5.08 -12.7) \
             (stroke (width 0.254) (type default)) (fill (type none))) {drawn})) \
             (symbol \"Test:GND\" (power) (pin_names (offset 0)) {} (symbol \"GND_1_1\" \
             (pin power_in line (at 0 0 270) (length 0) (name \"GND\" {font}) (number \"1\" {font})))) \
             (symbol \"Test:PWR_FLAG\" (power) (pin_names (offset 0)) {} (symbol \"PWR_FLAG_1_1\" \
             (pin power_out line (at 0 0 90) (length 0) (name \"pwr\" {font}) (number \"1\" {font}))))) \
             {} {grounds} {flags} (sheet_instances (path \"/\" (page \"1\"))))",
            fields("J", "Conn"),
            fields("#PWR", "GND"),
            fields("#FLG", "PWR_FLAG"),
            placed("Conn", "J1", 50.8, 50.8, 0),
        )
    }

    #[test]
    fn a_shell_pin_keeps_its_own_ground_symbol() {
        let found = |pins: &[(&str, &str)]| {
            crate::testing::fingerprints_of(&super::Draw30, &grounded(pins))
        };
        let apart = [("SH", "SHIELD"), ("A1", "GND"), ("A4", "VBUS")];
        assert_eq!(found(&apart), Vec::<String>::new());
        // Two contacts, and two shell pins, still share one
        let contacts = [("SH", "SHIELD"), ("A1", "GND"), ("A12", "GND")];
        assert_eq!(found(&contacts), ["DRAW-30:item J1 pins A1, A12|sheet /"]);
        let shells = [("S1", "SHIELD"), ("S2", "SHIELD"), ("A1", "GND")];
        assert_eq!(found(&shells), ["DRAW-30:item J1 pins S1, S2|sheet /"]);
    }

    #[test]
    fn a_power_flag_is_no_symbol_of_the_rail() {
        let found = |pins: &[(&str, &str)], flags: &[usize]| {
            crate::testing::fingerprints_of(&super::Draw30, &with_flags(pins, flags))
        };
        let one = [("1", "GND"), ("2", "VBUS")];
        assert_eq!(found(&one, &[0]), Vec::<String>::new());
        // A flag alone on a pin is no rail either
        assert_eq!(found(&one, &[0, 1]), Vec::<String>::new());
        let two = [("1", "GND"), ("2", "GND"), ("3", "VBUS")];
        assert_eq!(found(&two, &[0]), ["DRAW-30:item J1 pins 1, 2|sheet /"]);
    }

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw30, "draw-30_symbols_per_pin_group"),
            ["DRAW-30:item U1 pins 1, 2, 3|sheet /"]
        );
    }
}
