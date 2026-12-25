//! The colours of a KiCad colour theme for the schematic editor (`VIEW-59`), by the keys its file has.

use crate::design::LabelKind;
use crate::geometry::Colour;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! theme_keys {
    ($($(#[$doc:meta])* $name:ident => $key:literal,)*) => {
        /// A thing with a colour of its own in the `schematic` part of a theme file
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum ThemeKey {
            $($(#[$doc])* $name,)*
        }

        impl ThemeKey {
            /// Every key
            pub const ALL: &'static [ThemeKey] = &[$(ThemeKey::$name,)*];

            /// The key as the file writes it
            pub fn key(self) -> &'static str {
                match self {
                    $(ThemeKey::$name => $key,)*
                }
            }
        }
    };
}

theme_keys! {
    Anchor => "anchor",
    AuxItems => "aux_items",
    /// The paper, and what is around it
    Background => "background",
    Brightened => "brightened",
    Bus => "bus",
    BusJunction => "bus_junction",
    /// The ground of a symbol whose graphics say `background`
    ComponentBody => "component_body",
    ComponentOutline => "component_outline",
    Cursor => "cursor",
    /// The cross over a part that is not fitted
    DnpMarker => "dnp_marker",
    ErcError => "erc_error",
    ErcExclusion => "erc_exclusion",
    ErcWarning => "erc_warning",
    ExcludedFromSim => "excluded_from_sim",
    /// The fields of a symbol other than its reference and value
    Fields => "fields",
    Grid => "grid",
    GridAxes => "grid_axes",
    Hidden => "hidden",
    HierarchyCollapsed => "hierarchy_collapsed",
    Hovered => "hovered",
    Junction => "junction",
    LabelGlobal => "label_global",
    LabelHier => "label_hier",
    LabelLocal => "label_local",
    /// A directive label
    NetclassFlag => "netclass_flag",
    NoConnect => "no_connect",
    /// Texts and graphics of the sheet
    Note => "note",
    NoteBackground => "note_background",
    OpCurrents => "op_currents",
    OpVoltages => "op_voltages",
    PageLimits => "page_limits",
    Pin => "pin",
    PinName => "pin_name",
    PinNumber => "pin_number",
    PrivateNote => "private_note",
    Reference => "reference",
    RuleArea => "rule_area",
    /// What is selected
    Shadow => "shadow",
    /// The border of a sheet symbol
    Sheet => "sheet",
    SheetBackground => "sheet_background",
    SheetFields => "sheet_fields",
    SheetFilename => "sheet_filename",
    /// A pin of a sheet symbol
    SheetLabel => "sheet_label",
    SheetName => "sheet_name",
    Value => "value",
    Wire => "wire",
    /// The drawing sheet: the frame and the title block
    Worksheet => "worksheet",
}

/// A KiCad colour theme: the schematic colours a sheet's items take when they set none
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    /// As the file has them, those with alpha 0 included; a key it leaves out has none
    pub colours: BTreeMap<ThemeKey, Colour>,
    /// Whether the theme's colours go before those an item sets itself
    #[serde(default)]
    pub overrides_items: bool,
}

impl Theme {
    /// The colour of a thing; `None` for a key the file leaves out and for one that shows nothing (alpha 0)
    pub fn colour(&self, key: ThemeKey) -> Option<Colour> {
        self.colours.get(&key).copied().filter(|c| c.a > 0.0)
    }

    /// This theme with the colours of `base` for the keys it leaves out, as KiCad fills them from its default
    #[must_use]
    pub fn over(mut self, base: &Theme) -> Theme {
        for (key, colour) in &base.colours {
            self.colours.entry(*key).or_insert(*colour);
        }
        self
    }

    /// The key of a label
    pub fn label_key(kind: LabelKind) -> ThemeKey {
        match kind {
            LabelKind::Local | LabelKind::Power | LabelKind::LocalPower => ThemeKey::LabelLocal,
            LabelKind::Global => ThemeKey::LabelGlobal,
            LabelKind::Hierarchical => ThemeKey::LabelHier,
            LabelKind::SheetPin => ThemeKey::SheetLabel,
            LabelKind::Directive => ThemeKey::NetclassFlag,
        }
    }

    /// The colour of the name of a label that a wire can touch; a directive label has no text to tell apart
    pub fn label(&self, kind: LabelKind) -> Option<Colour> {
        match kind {
            LabelKind::Local | LabelKind::Global | LabelKind::Hierarchical => {
                self.colour(Theme::label_key(kind))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_keeps_what_it_makes_invisible_over_another() {
        let colour = |a| Colour {
            r: 1,
            g: 2,
            b: 3,
            a,
        };
        let with = |list: &[(ThemeKey, f32)]| Theme {
            colours: list.iter().map(|(k, a)| (*k, colour(*a))).collect(),
            ..Theme::default()
        };
        let base = with(&[(ThemeKey::SheetBackground, 1.0), (ThemeKey::Wire, 1.0)]);
        let theme = with(&[(ThemeKey::SheetBackground, 0.0)]).over(&base);
        assert_eq!(theme.colour(ThemeKey::SheetBackground), None);
        assert_eq!(theme.colour(ThemeKey::Wire), Some(colour(1.0)));
        assert_eq!(theme.colour(ThemeKey::Bus), None);
    }
}
