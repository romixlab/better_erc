//! Which colours the sheets are drawn in: those of KiCad's theme, or the app's own (`VIEW-59`).

use super::inks::Inks;
use crate::session::Session;
use egui::{Context, Id, Ui};
use serde::{Deserialize, Serialize};
use ve_theme::Tokens;
use ve_theme::props::Segmented;
use ve_theme::settings::{Setting, SettingsUi};

/// Where the setting is kept, and its key in the Settings window
const SETTING: &str = "sheets.colours";

/// Whose colours the sheets have
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum SheetColours {
    /// The theme chosen in KiCad's schematic editor
    #[default]
    Kicad,
    /// The app's light or dark theme
    App,
}

impl SheetColours {
    /// What the person chose
    pub(super) fn of(ctx: &Context) -> SheetColours {
        let kept = ctx.data_mut(|d| d.get_persisted(Id::unique(SETTING)));
        kept.unwrap_or_default()
    }

    /// The colours to draw a sheet in
    pub(super) fn inks(self, ui: &Ui, session: &Session) -> Inks {
        let (tokens, is_dark) = (Tokens::of_ui(ui), ui.visuals().dark_mode);
        match self {
            SheetColours::Kicad => Inks::from_theme(&session.sheet_theme().theme, &tokens),
            SheetColours::App => Inks::from_tokens(&tokens, is_dark),
        }
    }

    /// Why the colours are not the ones that were asked for, a whole line
    pub(super) fn problem(self, session: &Session) -> Option<String> {
        match self {
            SheetColours::Kicad => session.sheet_theme().problem.clone(),
            SheetColours::App => None,
        }
    }
}

/// The page of the Settings window with the colours
pub(super) fn settings(s: &mut SettingsUi<'_>, ctx: &Context) {
    let about = "How the Sheets page looks";
    s.category("sheet-colours", "Sheet colours", about, |s| {
        let setting = Setting::new(SETTING, "Sheet colours")
            .description(
                "KiCad's are those of the theme chosen in its schematic editor, and follow it.",
            )
            .keywords(&[
                "theme", "colour", "color", "kicad", "dark", "light", "paper",
            ])
            .default_text("KiCad's theme");
        let was = SheetColours::of(ctx);
        let mut chosen = was;
        s.value(setting, &mut chosen, &SheetColours::default(), |ui, v| {
            Segmented::new(v)
                .item(
                    SheetColours::Kicad,
                    "KiCad's theme",
                    "The theme chosen in KiCad's schematic editor",
                )
                .item(
                    SheetColours::App,
                    "App colours",
                    "The colours of this app, light or dark as the rest of it",
                )
                .show(ui)
        });
        if chosen != was {
            ctx.data_mut(|d| d.insert_persisted(Id::unique(SETTING), chosen));
        }
    });
}
