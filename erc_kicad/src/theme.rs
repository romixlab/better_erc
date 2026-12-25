//! KiCad's colour themes: the schematic colours of a theme file (`colors/*.json`), and of the two themes KiCad has
//! built in. [`crate::settings::theme`] finds the one that is chosen.

use erc_model::geometry::{Colour, Theme, ThemeKey};
use serde_json::Value;

/// KiCad's name for its default theme in `eeschema.json`
pub const BUILT_IN_DEFAULT: &str = "_builtin_default";
/// KiCad's name for the colours of its early versions
pub const BUILT_IN_CLASSIC: &str = "_builtin_classic";

/// Reads a theme file's text; it has no colour for the keys the file leaves out
pub fn read(text: &str) -> Result<Theme, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let schematic = root
        .get("schematic")
        .ok_or("not a KiCad colour theme: no `schematic` colours")?;
    let colour = |key: &ThemeKey| {
        let text = schematic.get(key.key()).and_then(Value::as_str)?;
        Some((*key, Colour::read(text)?))
    };
    let name = root.pointer("/meta/name").and_then(Value::as_str);
    let overrides = schematic.get("override_item_colors");
    Ok(Theme {
        name: name.unwrap_or("unnamed theme").to_string(),
        colours: ThemeKey::ALL.iter().filter_map(colour).collect(),
        overrides_items: overrides.and_then(Value::as_bool).unwrap_or_default(),
    })
}

/// The built-in theme KiCad calls `name`; `None` for the name of a file
pub fn built_in(name: &str) -> Option<Theme> {
    match name {
        BUILT_IN_DEFAULT => Some(of(("KiCad Default", DEFAULT), &[])),
        BUILT_IN_CLASSIC => Some(of(("KiCad Classic", DEFAULT), CLASSIC)),
        _ => None,
    }
}

/// The theme KiCad starts with
pub fn kicad_default() -> Theme {
    of(("KiCad Default", DEFAULT), &[])
}

/// A key with its colour: red, green, blue, and how much of it covers, in percent
type Entry = (ThemeKey, [u8; 4]);

fn of((name, base): (&str, &[Entry]), instead: &[Entry]) -> Theme {
    let colour = |&(key, [r, g, b, percent]): &Entry| {
        let a = f32::from(percent) / 100.0;
        (key, Colour { r, g, b, a })
    };
    Theme {
        name: name.to_owned(),
        colours: base.iter().chain(instead).map(colour).collect(),
        overrides_items: false,
    }
}

const RED: [u8; 4] = [132, 0, 0, 100];
const NAVY: [u8; 4] = [0, 0, 132, 100];
const PURPLE: [u8; 4] = [132, 0, 132, 100];
const NONE: [u8; 4] = [0, 0, 0, 0];

/// KiCad's default theme
const DEFAULT: &[Entry] = &[
    (ThemeKey::Anchor, [0, 0, 255, 100]),
    (ThemeKey::AuxItems, [0, 0, 0, 100]),
    (ThemeKey::Background, [245, 244, 239, 100]),
    (ThemeKey::Brightened, [255, 0, 255, 100]),
    (ThemeKey::Bus, NAVY),
    (ThemeKey::BusJunction, NAVY),
    (ThemeKey::ComponentBody, [255, 255, 194, 100]),
    (ThemeKey::ComponentOutline, RED),
    (ThemeKey::Cursor, [15, 15, 15, 100]),
    (ThemeKey::DnpMarker, [220, 9, 13, 70]),
    (ThemeKey::ErcError, [230, 9, 13, 80]),
    (ThemeKey::ErcExclusion, [94, 194, 194, 80]),
    (ThemeKey::ErcWarning, [209, 146, 0, 80]),
    (ThemeKey::ExcludedFromSim, [194, 194, 194, 100]),
    (ThemeKey::Fields, PURPLE),
    (ThemeKey::Grid, [181, 181, 181, 100]),
    (ThemeKey::GridAxes, NAVY),
    (ThemeKey::Hidden, [94, 194, 194, 100]),
    (ThemeKey::HierarchyCollapsed, [255, 0, 0, 50]),
    (ThemeKey::Hovered, [0, 0, 255, 100]),
    (ThemeKey::Junction, [0, 150, 0, 100]),
    (ThemeKey::LabelGlobal, RED),
    (ThemeKey::LabelHier, [114, 86, 0, 100]),
    (ThemeKey::LabelLocal, [15, 15, 15, 100]),
    (ThemeKey::NetclassFlag, [72, 72, 72, 100]),
    (ThemeKey::NoConnect, NAVY),
    (ThemeKey::Note, [0, 0, 194, 100]),
    (ThemeKey::NoteBackground, NONE),
    (ThemeKey::OpCurrents, [224, 0, 12, 100]),
    (ThemeKey::OpVoltages, PURPLE),
    (ThemeKey::PageLimits, [181, 181, 181, 100]),
    (ThemeKey::Pin, RED),
    (ThemeKey::PinName, [0, 100, 100, 100]),
    (ThemeKey::PinNumber, [169, 0, 0, 100]),
    (ThemeKey::PrivateNote, [72, 72, 255, 100]),
    (ThemeKey::Reference, [0, 100, 100, 100]),
    (ThemeKey::RuleArea, [255, 0, 0, 100]),
    (ThemeKey::Shadow, [199, 235, 255, 80]),
    (ThemeKey::Sheet, RED),
    (ThemeKey::SheetBackground, NONE),
    (ThemeKey::SheetFields, PURPLE),
    (ThemeKey::SheetFilename, [114, 86, 0, 100]),
    (ThemeKey::SheetLabel, [0, 100, 100, 100]),
    (ThemeKey::SheetName, [0, 100, 100, 100]),
    (ThemeKey::Value, [0, 100, 100, 100]),
    (ThemeKey::Wire, [0, 150, 0, 100]),
    (ThemeKey::Worksheet, RED),
];

/// What the classic theme has otherwise
const CLASSIC: &[Entry] = &[
    (ThemeKey::Background, [255, 255, 255, 100]),
    (ThemeKey::Grid, [132, 132, 132, 100]),
    (ThemeKey::Hidden, [194, 194, 194, 100]),
    (ThemeKey::Junction, [0, 132, 0, 100]),
    (ThemeKey::LabelHier, [132, 132, 0, 100]),
    (ThemeKey::LabelLocal, [0, 0, 0, 100]),
    (ThemeKey::PinName, [0, 132, 132, 100]),
    (ThemeKey::PinNumber, RED),
    (ThemeKey::Reference, [0, 132, 132, 100]),
    (ThemeKey::Sheet, PURPLE),
    (ThemeKey::SheetFilename, [132, 132, 0, 100]),
    (ThemeKey::SheetLabel, [0, 132, 132, 100]),
    (ThemeKey::SheetName, [0, 132, 132, 100]),
    (ThemeKey::Value, [0, 132, 132, 100]),
    (ThemeKey::Wire, [0, 132, 0, 100]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_schematic_colours() {
        let t = read(
            r#"{"meta": {"name": "T", "version": 5}, "schematic":
                {"wire": "rgb(74, 74, 74)", "pin": "rgba(150, 108, 0, 0.500)", "label_hier": "rgba(0, 0, 0, 0.000)",
                 "sheet_filename": "rgb(1, 2, 3)", "override_item_colors": true}}"#,
        )
        .unwrap();
        assert_eq!(t.name, "T");
        assert!(t.overrides_items);
        let colour = |key| t.colour(key).map(|c| (c.r, c.g, c.b, c.a));
        assert_eq!(colour(ThemeKey::Wire), Some((74, 74, 74, 1.0)));
        assert_eq!(colour(ThemeKey::Pin), Some((150, 108, 0, 0.5)));
        assert_eq!(colour(ThemeKey::SheetFilename), Some((1, 2, 3, 1.0)));
        assert_eq!(colour(ThemeKey::LabelHier), None);
        assert_eq!(colour(ThemeKey::LabelLocal), None);
        // What the file makes invisible stays so over KiCad's default
        let over = t.over(&kicad_default());
        assert_eq!(over.colour(ThemeKey::LabelHier), None);
        assert!(over.colour(ThemeKey::LabelLocal).is_some());
    }

    #[test]
    fn refuses_another_file() {
        assert!(read("{}").is_err());
        assert!(read("not json").is_err());
    }

    #[test]
    fn the_built_in_themes_have_every_colour() {
        for name in [BUILT_IN_DEFAULT, BUILT_IN_CLASSIC] {
            let theme = built_in(name).unwrap();
            for key in ThemeKey::ALL {
                assert!(theme.colours.contains_key(key), "{name}: {}", key.key());
            }
        }
        assert_eq!(built_in("vhrd"), None);
        let ground = kicad_default().colour(ThemeKey::Background).unwrap();
        assert_eq!((ground.r, ground.g, ground.b), (245, 244, 239));
    }
}
