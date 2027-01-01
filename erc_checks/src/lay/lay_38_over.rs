//! Parts that are made to stand over other parts: light pipes, shield cans, heat sinks, modules on headers

use crate::Ctx;
use crate::libraries::ModelFile;
use erc_model::PartId;
use erc_model::layout::{Footprint, LayerKind, Layout};

/// What a part may have under its body
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Over {
    /// A light pipe or a holder: the LED it belongs to
    Leds,
    /// A shield can, a heat sink, a module on headers: any part
    Any,
}

/// Names of what stands over an LED, without spaces
const LED_COVERS: &[&str] = &[
    "lightpipe",
    "lightguide",
    "ledholder",
    "ledspacer",
    "ledstandoff",
    "ledmount",
];

/// Names of a can over a part of the board, without spaces; `shielded` alone says how an inductor or a socket is made
const CANS: &[&str] = &[
    "shieldcan",
    "shieldingcan",
    "shieldcover",
    "shieldframe",
    "shieldfence",
    "shieldingcabinet",
    "shieldcabinet",
    "rfshielding",
    "emishield",
    "rfshield",
];

const HEAT_SINKS: &[&str] = &["heatsink"];

/// Names of what comes on headers, without spaces
const MODULES: &[&str] = &[
    "module",
    "display",
    "oled",
    "lcd",
    "breakout",
    "daughterboard",
    "devkit",
    "devboard",
];

/// Names of modules that stand flat on the board on their pins
const FLAT_MODULES: &[&str] = &[
    "dcdc",
    "acdc",
    "converter",
    "powermodule",
    "powersupply",
    "relaymodule",
    "segment",
    "dotmatrix",
    "ledmatrix",
];

/// A name in lower case, with letters and digits alone: `Light Pipe`, `light-pipe` and `LightPipe` are one
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// What a part with these texts may stand over. The name of a library counts for shields and heat sinks alone. An IC
/// or a transistor may be described with its heat sink or shield and is still a body on the board; a module stands off
/// the board only where all its pads are holes.
fn by_texts(texts: &[&str], libraries: &[&str], is_chip: bool, pads: Pads) -> Option<Over> {
    // One by one: two texts side by side must not make a word
    let plain_all = |texts: &[&str]| texts.iter().map(|t| plain(t)).collect::<Vec<String>>();
    let (texts, libraries) = (plain_all(texts), plain_all(libraries));
    let says = |texts: &[String], words: &[&str]| {
        texts.iter().any(|t| words.iter().any(|w| t.contains(w)))
    };
    let has = |words: &[&str]| says(&texts, words);
    let covers = |words: &[&str]| has(words) || says(&libraries, words);
    if has(LED_COVERS) {
        return Some(Over::Leds);
    }
    let is_cover = !is_chip && (covers(CANS) || covers(HEAT_SINKS));
    let on_headers = pads == Pads::Holes && has(MODULES) && !has(FLAT_MODULES);
    (is_cover || on_headers).then_some(Over::Any)
}

/// The name of a symbol or footprint without its library
fn name_of(lib_id: &str) -> &str {
    lib_id.split_once(':').map_or(lib_id, |(_, name)| name)
}

fn library_of(lib_id: &str) -> &str {
    lib_id.split_once(':').map_or("", |(library, _)| library)
}

/// How a part is soldered
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pads {
    /// Through the board with every pad
    Holes,
    Other,
}

/// What a part is made to stand over, by its description, its value and the names of its symbol and footprint
pub(super) fn stands_over(cx: &Ctx, layout: &Layout, part: PartId, f: &Footprint) -> Option<Over> {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    let class = cx.classes().get(part);
    let mut copper = layout.pads_of(f).filter(|p| p.is_copper()).peekable();
    let pads = if copper.peek().is_some() && copper.all(|p| p.kind == "thru_hole") {
        Pads::Holes
    } else {
        Pads::Other
    };
    let texts = [
        symbol.map_or("", |s| s.description.as_str()),
        p.field("Description").unwrap_or(""),
        p.field("Value").unwrap_or(""),
        name_of(&p.lib_id),
        name_of(&f.lib_id),
    ];
    let libraries = [p.lib_id.as_str(), f.lib_id.as_str()].map(library_of);
    by_texts(
        &texts,
        &libraries,
        class.is_ic() || class.is_transistor(),
        pads,
    )
}

/// Whether a part is an LED: by its class, or as its description has the word
fn is_led(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| b.symbols[s.index()].description.as_str());
    let texts = [symbol.unwrap_or(""), p.field("Description").unwrap_or("")];
    let is_word = |w: &str| w.eq_ignore_ascii_case("led") || w.eq_ignore_ascii_case("leds");
    cx.classes().get(part).is_led()
        || texts
            .iter()
            .flat_map(|t| t.split(|c: char| !c.is_alphanumeric()))
            .any(is_word)
}

/// Whether a part lies under another that is made for it
pub(super) fn is_meant(cx: &Ctx, over: Option<Over>, under: PartId) -> bool {
    match over {
        Some(Over::Any) => true,
        Some(Over::Leds) => is_led(cx, under),
        None => false,
    }
}

/// From where to where the 3D models of a footprint reach above the board, mm; `None` without a model that was read
pub(super) fn heights(cx: &Ctx, index: usize) -> Option<(f64, f64)> {
    let models = &cx.footprint_models().get(index)?.models;
    let mut reach: Option<(f64, f64)> = None;
    for model in models {
        // One model that is not known may be the one in the way
        let ModelFile::Placed {
            extents: Some(extents),
            ..
        } = &model.file
        else {
            return None;
        };
        let (from, to) = (extents.min[2], extents.max[2]);
        reach = Some(reach.map_or((from, to), |(a, b)| (a.min(from), b.max(to))));
    }
    reach
}

/// Whether one of two parts ends below where the other begins
pub(super) fn is_clear_above(a: Option<(f64, f64)>, b: Option<(f64, f64)>) -> bool {
    a.zip(b).is_some_and(|(a, b)| a.1 <= b.0 || b.1 <= a.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_what_stands_over() {
        let by_name = |text: &str| by_texts(&[text], &[], false, Pads::Other);
        for text in [
            "Light Pipe, 3 mm, right angle, Press Fit",
            "Vendor:LED_Holder_5mm",
        ] {
            assert_eq!(by_name(text), Some(Over::Leds), "{text}");
        }
        for text in ["RF_Shielding:Generic_Shield-Can", "Heatsink 20x20 mm"] {
            assert_eq!(by_name(text), Some(Over::Any), "{text}");
        }
        for text in ["Inductor, shielded", "USB-C socket, shield tabs", "Red LED"] {
            assert_eq!(by_name(text), None, "{text}");
        }
        let mosfet = by_texts(&["MOSFET with heatsink tab"], &[], true, Pads::Holes);
        assert_eq!(mosfet, None);
    }

    #[test]
    fn modules_only_on_headers() {
        let on_holes = |texts: &[&str]| by_texts(texts, &[], false, Pads::Holes);
        assert_eq!(on_holes(&["OLED display 0.96 in"]), Some(Over::Any));
        assert_eq!(on_holes(&["DC/DC converter", "Module_12W"]), None);
        let flat = by_texts(&["WiFi module"], &[], false, Pads::Other);
        assert_eq!(flat, None, "soldered flat");
        assert_eq!(on_holes(&["4 digit 7-Segment LED display"]), None);
    }

    // A library may hold flat displays and such on headers; one of shields or heat sinks holds nothing else
    #[test]
    fn libraries() {
        let of = |lib_id: &str| {
            let libraries = [library_of(lib_id)];
            by_texts(&[name_of(lib_id)], &libraries, false, Pads::Holes)
        };
        assert_eq!(of("Display_7Segment:CA56-12"), None);
        assert_eq!(of("RF_Shielding:Vendor_16x16mm"), Some(Over::Any));
    }

    #[test]
    fn by_height() {
        assert!(is_clear_above(Some((-3.0, 1.0)), Some((8.5, 12.0))));
        assert!(!is_clear_above(Some((-3.0, 9.0)), Some((8.5, 12.0))));
        assert!(!is_clear_above(None, Some((8.5, 12.0))));
    }
}
