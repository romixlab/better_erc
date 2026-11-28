//! `DRAW-32` Free-standing text, or a note that is of no kind (TODO, Information, Caution, Debug, Critical, Layout,
//! Cost) by its box's stroke colour or its text's prefix

use super::block::is_cost;
use super::{COLOUR_SLACK, HEADING_SIZE, is_directive, near_colour, nm, one};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::geometry::{DrawnTextBox, Text};

pub struct Draw32;

const GROUP_HEADING_SIZE: Param = Param {
    name: "drawing.group_heading_size",
    default: 1.905,
    unit: "mm",
    doc: "height of a group heading inside a section",
    choices: &[],
};

/// A colour setting of a note kind
const fn colour(name: &'static str, doc: &'static str) -> Param {
    Param {
        name,
        default: 0.0,
        unit: COLOUR,
        doc,
        choices: &[],
    }
}

const TODO: Param = colour(
    "drawing.note.colour.todo",
    "stroke colour of a TODO note box; unset: a legend box's, else rgb(0, 131, 143)",
);
const INFORMATION: Param = colour(
    "drawing.note.colour.information",
    "stroke colour of an Information note box; unset: a legend box's, else rgb(110, 110, 110)",
);
const CAUTION: Param = colour(
    "drawing.note.colour.caution",
    "stroke colour of a Caution note box; unset: a legend box's, else rgb(167, 118, 1)",
);
const DEBUG: Param = colour(
    "drawing.note.colour.debug",
    "stroke colour of a Debug note box; unset: a legend box's, else rgb(232, 113, 10)",
);
const CRITICAL: Param = colour(
    "drawing.note.colour.critical",
    "stroke colour of a Critical note box; unset: a legend box's, else rgb(210, 40, 70)",
);
const LAYOUT: Param = colour(
    "drawing.note.colour.layout",
    "stroke colour of a Layout note box; unset: a legend box's, else rgb(21, 101, 192)",
);
const COST: Param = colour(
    "drawing.note.colour.cost",
    "stroke colour of a Cost note box; unset: a legend box's, else none",
);

static META: CheckMeta = CheckMeta {
    id: "DRAW-32",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[
        HEADING_SIZE,
        GROUP_HEADING_SIZE,
        COLOUR_SLACK,
        TODO,
        INFORMATION,
        CAUTION,
        DEBUG,
        CRITICAL,
        LAYOUT,
        COST,
    ],
};

/// A note kind of the drawing guide
struct Kind {
    name: &'static str,
    /// The other name a prefix or a legend may give it
    alias: Option<&'static str>,
    /// The setting of its stroke colour
    setting: Param,
    /// Its stroke colour when neither the setting nor a legend box gives one
    default: Option<(u8, u8, u8)>,
}

/// The note kinds. Information and the parameter box share a grey by default; the first is dashed, the second solid.
const KINDS: [Kind; 7] = [
    Kind {
        name: "TODO",
        alias: None,
        setting: TODO,
        default: Some((0, 131, 143)),
    },
    Kind {
        name: "Information",
        alias: Some("Info"),
        setting: INFORMATION,
        default: Some((110, 110, 110)),
    },
    Kind {
        name: "Caution",
        alias: None,
        setting: CAUTION,
        default: Some((167, 118, 1)),
    },
    Kind {
        name: "Debug",
        alias: None,
        setting: DEBUG,
        default: Some((232, 113, 10)),
    },
    Kind {
        name: "Critical",
        alias: None,
        setting: CRITICAL,
        default: Some((210, 40, 70)),
    },
    Kind {
        name: "Layout",
        alias: None,
        setting: LAYOUT,
        default: Some((21, 101, 192)),
    },
    Kind {
        name: "Cost",
        alias: None,
        setting: COST,
        default: None,
    },
];

/// The index of the Cost kind in [`KINDS`]
const COST_KIND: usize = 6;

/// The grey of a parameter box's solid stroke
const PARAMETER_BOX: (u8, u8, u8) = (110, 110, 110);

/// The kind a word names, case ignored
fn kind_named(word: &str) -> Option<usize> {
    let word = word.trim();
    KINDS.iter().position(|k| {
        word.eq_ignore_ascii_case(k.name) || k.alias.is_some_and(|a| word.eq_ignore_ascii_case(a))
    })
}

/// The kind a text's prefix names: its first word, ended by a colon (`TODO: fit R5`, `info:`)
fn prefix_kind(text: &str) -> Option<usize> {
    let (head, _) = text.trim_start().split_once(':')?;
    if head.contains(char::is_whitespace) {
        return None;
    }
    kind_named(head)
}

/// The kind a legend box defines: its whole text is the kind's name, a colon after it or not (`Caution`, `TODO:`)
fn legend_kind(text: &str) -> Option<usize> {
    let t = text.trim();
    kind_named(t.strip_suffix(':').unwrap_or(t))
}

/// The kind a note box heading names: its first word, a colon after it or not (`Caution`, `Caution: back-feed`)
fn heading_kind(text: &str) -> Option<usize> {
    let word = text
        .trim_start()
        .split([':', ' ', '\n'])
        .next()
        .unwrap_or("");
    kind_named(word)
}

/// A kind's stroke colour, if it has one
type KindColours = [Option<(u8, u8, u8)>; KINDS.len()];

/// The stroke colour of each kind: its setting, else the first legend box of the board, else its default
fn kind_colours(cx: &Ctx) -> KindColours {
    let mut legend: KindColours = [None; KINDS.len()];
    let boxes = cx.scenes().iter().flat_map(|s| &s.geometry.text_boxes);
    for b in boxes {
        if let (Some(k), Some(c)) = (legend_kind(&b.text.text), b.stroke.colour) {
            legend[k].get_or_insert((c.r, c.g, c.b));
        }
    }
    std::array::from_fn(|i| {
        let k = &KINDS[i];
        let set = cx.colour(&META, k.setting.name).map(|c| (c.r, c.g, c.b));
        set.or(legend[i]).or(k.default)
    })
}

/// What is wrong with a free text item, if anything
fn free_text(
    cx: &Ctx,
    scene: &Scene,
    item: &Item,
    t: &Text,
    heading: (i64, i64),
) -> Option<String> {
    if t.text.trim_start().starts_with('.') {
        return (!is_directive(t.text.trim_start())).then(|| {
            format!(
                "{} starts with a dot and is no simulator directive",
                item.name
            )
        });
    }
    let in_box = scene
        .items
        .iter()
        .any(|o| o.kind == K::TextBox && scene.grouped(item, o));
    let mut sheets = scene.items.iter().filter(|o| o.kind == K::Sheet);
    let caption = sheets.any(|o| o.rect.contains(t.bbox.min) && o.rect.contains(t.bbox.max));
    let is_heading = t.size.0 >= heading.0.min(heading.1);
    let box_heading = in_box && (t.bold || heading_kind(&t.text).is_some());
    let tagged = is_cost(&t.text) || prefix_kind(&t.text).is_some();
    if caption || is_heading || box_heading || tagged {
        return None;
    }
    Some(format!(
        "{} stands free at {}: no heading, no cost line, no kind prefix",
        item.name,
        cx.units().len(t.size.0)
    ))
}

/// What is wrong with a text box, if anything
fn note_box(
    scene: &Scene,
    item: &Item,
    b: &DrawnTextBox,
    colours: &KindColours,
    slack: f64,
) -> Option<String> {
    let stroke = b.stroke.colour;
    let near =
        |k: Option<(u8, u8, u8)>| k.zip(stroke).is_some_and(|(k, c)| near_colour(c, k, slack));
    if b.stroke.style == "solid" && near(Some(PARAMETER_BOX)) {
        return None;
    }
    let by_colour: Vec<usize> = (0..KINDS.len()).filter(|i| near(colours[*i])).collect();
    let heading = || {
        let texts = scene.items.iter().filter(|i| i.kind == K::Text);
        texts
            .zip(&scene.geometry.texts)
            .filter(|(t, _)| scene.grouped(item, t))
            .find_map(|(_, t)| heading_kind(&t.text.text))
    };
    let text = &b.text.text;
    let by_word = prefix_kind(text)
        .or_else(|| legend_kind(text))
        .or_else(|| is_cost(text).then_some(COST_KIND))
        .or_else(heading);
    match (by_colour.first(), by_word) {
        (None, None) => Some(format!(
            "{} is of no note kind: its stroke is no kind's colour and its text has no kind prefix",
            item.name
        )),
        (Some(c), Some(w)) if !by_colour.contains(&w) => Some(format!(
            "{} has a {} stroke but reads as {}",
            item.name, KINDS[*c].name, KINDS[w].name
        )),
        _ => None,
    }
}

/// How to fix a finding: the prefixes, and the colours of the kinds that have one
fn fix(colours: &KindColours) -> String {
    let prefixes: Vec<String> = KINDS.iter().map(|k| format!("{}:", k.name)).collect();
    let strokes: Vec<String> = KINDS
        .iter()
        .zip(colours)
        .filter_map(|(k, c)| c.map(|(r, g, b)| format!("{} rgb({r}, {g}, {b})", k.name)))
        .collect();
    format!(
        "start the text with a kind ({}), or put it in a box of a kind's stroke ({}); a heading is {} or larger",
        prefixes.join(", "),
        strokes.join(", "),
        GROUP_HEADING_SIZE.name
    )
}

impl Check for Draw32 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Free text that is neither a section or group heading, nor a note heading in a group with its box, nor a
    /// sheet box's caption, nor a simulator directive, nor a cost line, nor of a kind by its prefix; text boxes of no
    /// kind by stroke colour or prefix, or whose colour and prefix name different kinds.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let heading = (
            nm(cx, &META, &HEADING_SIZE),
            nm(cx, &META, &GROUP_HEADING_SIZE),
        );
        let slack = cx.param(&META, COLOUR_SLACK.name);
        let colours = kind_colours(cx);
        let fix = fix(&colours);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let g = scene.geometry;
            let texts = scene.items.iter().filter(|i| i.kind == K::Text);
            for (item, t) in texts.zip(&g.texts) {
                if let Some(m) = free_text(cx, scene, item, &t.text, heading) {
                    let f = one(cx, &META, scene, item, t.text.at);
                    out.push(f.message(m).fix(fix.clone()).build());
                }
            }
            let boxes = scene.items.iter().filter(|i| i.kind == K::TextBox);
            for (item, b) in boxes.zip(&g.text_boxes) {
                if let Some(m) = note_box(scene, item, b, &colours, slack) {
                    let f = one(cx, &META, scene, item, b.rect.min);
                    out.push(f.message(m).fix(fix.clone()).build());
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw32));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints_of, fingerprints_of_with};

    /// A sheet with these items
    fn sheet(items: &[String]) -> String {
        format!(
            "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") \
             (uuid \"e3200000-0000-4000-8000-000000000000\") (paper \"A4\") (lib_symbols) \
             {} (sheet_instances (path \"/\" (page \"1\"))))",
            items.concat()
        )
    }

    /// A free text at row `n`, of this size, not bold
    fn text(n: u32, s: &str, size: f64) -> String {
        format!(
            "(text \"{s}\" (exclude_from_sim yes) (at 30.48 {} 0) \
             (effects (font (size {size} {size})) (justify left bottom)) \
             (uuid \"e3200000-0000-4000-8000-0000000001{n:02}\"))",
            10 * n
        )
    }

    /// A dashed text box at row `n` with this stroke colour
    fn text_box(n: u32, s: &str, (r, g, b): (u8, u8, u8)) -> String {
        format!(
            "(text_box \"{s}\" (exclude_from_sim yes) (at 120 {} 0) (size 38.1 7.62) \
             (stroke (width 0.1524) (type dash) (color {r} {g} {b} 1)) (fill (type none)) \
             (effects (font (size 1.27 1.27)) (justify left top)) \
             (uuid \"e3200000-0000-4000-8000-0000000002{n:02}\"))",
            10 * n
        )
    }

    /// The options of a run with the Information colour set
    fn information(colour: &str) -> crate::RunOptions {
        let mut opts = crate::RunOptions::default();
        opts.config.set_text(INFORMATION.name, colour).unwrap();
        opts
    }

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&Draw32, "draw-32_free_text"),
            [
                "DRAW-32:item text \".notes for later\"|sheet /",
                "DRAW-32:item text \"A loose remark\"|sheet /",
                "DRAW-32:item text box \"Keep this short\"|sheet /",
                "DRAW-32:item text box \"No kind at all\"|sheet /"
            ]
        );
    }

    #[test]
    fn prefixes() {
        assert_eq!(prefix_kind("TODO: fit R5"), Some(0));
        assert_eq!(prefix_kind("info:keep"), Some(1));
        assert_eq!(prefix_kind("CAUTION : no"), None);
        assert_eq!(prefix_kind("Cost: $1 each"), Some(COST_KIND));
        assert_eq!(prefix_kind("TODO fit R5"), None);
        assert_eq!(prefix_kind("I2C: 0x48"), None);
        assert_eq!(legend_kind("Layout:"), Some(5));
        assert_eq!(legend_kind("Layout: short"), None);
    }

    #[test]
    fn prefixed_text_and_boxes_are_notes() {
        let items = [
            text(1, "Debug: J3 shorts the boot pin", 1.27),
            text(2, "A loose remark", 1.27),
            text_box(1, "TODO: pick the TVS", (1, 2, 3)),
            text_box(2, "No kind at all", (1, 2, 3)),
            text_box(3, "Critical: 5 V max", (167, 118, 1)),
        ];
        assert_eq!(
            fingerprints_of(&Draw32, &sheet(&items)),
            [
                "DRAW-32:item text \"A loose remark\"|sheet /",
                "DRAW-32:item text box \"Critical: 5 V max\"|sheet /",
                "DRAW-32:item text box \"No kind at all\"|sheet /"
            ]
        );
    }

    #[test]
    fn cost_lines_and_unbolded_headings_pass() {
        let items = [
            text(1, "$0.030 @25 · $0.014 @1k", 1.27),
            text(2, "Sheet: $1.29 @25", 1.27),
            text(3, "MCU STM32G0", 2.54),
            text(4, "Port 1 - MCU", 1.905),
            text(5, "Vsense RCPT", 1.27),
            text_box(1, "$0.706 @25 · $0.303 @1k", (1, 2, 3)),
        ];
        assert_eq!(
            fingerprints_of(&Draw32, &sheet(&items)),
            ["DRAW-32:item text \"Vsense RCPT\"|sheet /"]
        );
    }

    #[test]
    fn colour_from_the_setting() {
        let schematic = sheet(&[text_box(1, "Gain = 0.1394", (72, 72, 72))]);
        assert_eq!(
            fingerprints_of(&Draw32, &schematic),
            ["DRAW-32:item text box \"Gain = 0.1394\"|sheet /"]
        );
        let opts = information("rgb(72, 72, 72)");
        assert_eq!(
            fingerprints_of_with(&Draw32, &schematic, &opts),
            Vec::<String>::new()
        );
        let mut opts = crate::RunOptions::default();
        assert!(opts.config.set_text(INFORMATION.name, "#484848").is_err());
    }

    #[test]
    fn colour_from_a_legend_box() {
        let note = text_box(1, "See N4", (230, 0, 160));
        let legend = text_box(2, "Info:", (230, 0, 160));
        assert_eq!(
            fingerprints_of(&Draw32, &sheet(std::slice::from_ref(&note))),
            ["DRAW-32:item text box \"See N4\"|sheet /"]
        );
        let both = sheet(&[note, legend]);
        assert_eq!(fingerprints_of(&Draw32, &both), Vec::<String>::new());
        assert_eq!(
            fingerprints_of_with(&Draw32, &both, &information("rgb(72, 72, 72)")),
            ["DRAW-32:item text box \"See N4\"|sheet /"],
            "the setting wins over the legend"
        );
    }
}
