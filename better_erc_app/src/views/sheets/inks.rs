//! The colours of a sheet's things: one for each kind, from the app's tokens or from a KiCad theme (`VIEW-59`).

use better_erc::checks::Severity;
use better_erc::model::LabelKind;
use better_erc::model::geometry::{Colour, Theme, ThemeKey};
use egui::Color32;
use paint_list::Color;
use ve_theme::contrast::{AA_TEXT, contrast, ensure_contrast};
use ve_theme::{Tokens, Tone};

/// How much of a file's own fill colour shows on a dark ground: it was chosen for white paper
const FILL_ON_DARK: f32 = 0.25;

/// What happens to a colour that a file gives an item
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FileColours {
    /// It is moved until it reads on the app's paper
    Legible { is_dark: bool },
    /// It shows as it is, as in KiCad
    AsTheyAre,
    /// The theme's shows in its place: KiCad's `override_item_colors`
    Overridden,
}

/// The colours a sheet is drawn in. A sheet drawn in others is another picture, so they are part of what is asked.
///
/// A thing that a KiCad theme does not show has a transparent colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Inks {
    /// Around the paper
    pub(super) ground: Color32,
    pub(super) paper: Color32,
    /// The edge of the paper
    pub(super) page_limit: Color32,
    /// The drawing sheet: the frame and the title block
    pub(super) worksheet: Color32,
    /// A text that belongs to no kind below, black or white on a KiCad theme
    pub(super) text: Color32,
    /// The same, less strong
    pub(super) quiet: Color32,

    /// The outline of a symbol, and its ground
    pub(super) body: Color32,
    pub(super) body_fill: Color32,
    pub(super) pin: Color32,
    pub(super) pin_name: Color32,
    pub(super) pin_number: Color32,
    pub(super) reference: Color32,
    pub(super) value: Color32,
    /// The other fields of a symbol
    pub(super) field: Color32,
    /// The cross over a part that is not fitted
    pub(super) not_fitted: Color32,

    pub(super) wire: Color32,
    pub(super) bus: Color32,
    pub(super) junction: Color32,
    /// A junction on a bus
    pub(super) bus_junction: Color32,
    pub(super) no_connect: Color32,

    /// The outline of a sheet symbol, and its ground
    pub(super) sheet: Color32,
    pub(super) sheet_fill: Color32,
    pub(super) sheet_name: Color32,
    pub(super) sheet_file: Color32,
    /// The other fields of a sheet symbol
    pub(super) sheet_field: Color32,

    /// Free texts, shapes, text boxes and tables
    pub(super) note: Color32,
    pub(super) rule_area: Color32,

    local: Color32,
    global: Color32,
    hierarchical: Color32,
    sheet_pin: Color32,
    directive: Color32,

    /// By severity, the worst first
    severities: [Color32; 4],
    /// What is selected, and what the pointer is on
    pub(super) selected: Color32,
    pub(super) hovered: Color32,
    /// What is new, changed or gone since the older revision
    pub(super) added: Color32,
    pub(super) changed: Color32,
    pub(super) gone: Color32,
    file_colours: FileColours,
}

/// The app's marks over a sheet
struct Marks {
    severities: [Color32; 4],
    selected: Color32,
    added: Color32,
    changed: Color32,
    gone: Color32,
}

impl Marks {
    /// The marks, each made `legible` on the paper
    fn of(t: &Tokens, legible: impl Fn(Color32) -> Color32) -> Marks {
        Marks {
            severities: [Tone::Crit, Tone::Warn, Tone::Accent, Tone::Neutral]
                .map(|tone| legible(tone.ink(t))),
            selected: legible(t.colors.accent),
            added: legible(Tone::Good.ink(t)),
            changed: legible(Tone::Warn.ink(t)),
            gone: legible(Tone::Crit.ink(t)),
        }
    }
}

impl Inks {
    /// The app's own colours
    pub(super) fn from_tokens(t: &Tokens, is_dark: bool) -> Inks {
        let c = &t.colors;
        let on_paper = |colour| t.legible(colour, c.surface);
        let [violet, teal, blue, ..] = c.cat;
        let marks = Marks::of(t, on_paper);
        let (wire, blue) = (on_paper(c.status.ok.solid), on_paper(blue));
        Inks {
            ground: c.bg,
            paper: c.surface,
            page_limit: c.line_strong,
            worksheet: c.text_muted,
            text: c.text,
            quiet: c.text_muted,
            body: c.text_muted,
            body_fill: c.surface_raised,
            pin: c.text_muted,
            pin_name: c.text_muted,
            pin_number: c.text_muted,
            reference: c.text,
            value: c.text,
            field: c.text,
            not_fitted: marks.gone,
            wire,
            bus: blue,
            junction: wire,
            bus_junction: blue,
            no_connect: c.text_muted,
            sheet: blue,
            sheet_fill: c.surface_raised,
            sheet_name: blue,
            sheet_file: blue,
            sheet_field: blue,
            note: c.text_muted,
            rule_area: marks.gone,
            local: c.text,
            global: on_paper(violet),
            hierarchical: on_paper(teal),
            sheet_pin: on_paper(teal),
            directive: c.text,
            severities: marks.severities,
            selected: marks.selected,
            hovered: c.focus,
            added: marks.added,
            changed: marks.changed,
            gone: marks.gone,
            file_colours: FileColours::Legible { is_dark },
        }
    }

    /// The colours of a KiCad theme, which has every key ([`Theme::over`] KiCad's default). The app's marks keep their
    /// hues and are moved until they read on the theme's paper.
    pub(super) fn from_theme(theme: &Theme, t: &Tokens) -> Inks {
        let of = |key| theme.colour(key).map_or(Color32::TRANSPARENT, of_file);
        let paper = theme.colour(ThemeKey::Background);
        // KiCad has nothing behind its ground that could show
        let paper = paper.map_or(Color32::WHITE, |c| of_file(Colour { a: 1.0, ..c }));
        let text = [Color32::BLACK, Color32::WHITE];
        let text = match contrast(text[0], paper) >= contrast(text[1], paper) {
            true => text[0],
            false => text[1],
        };
        let on_paper = |colour| ensure_contrast(colour, paper, text, AA_TEXT);
        let marks = Marks::of(t, on_paper);
        let label = |kind| of(Theme::label_key(kind));
        Inks {
            ground: paper,
            paper,
            page_limit: of(ThemeKey::PageLimits),
            worksheet: of(ThemeKey::Worksheet),
            text,
            quiet: on_paper(t.colors.text_muted),
            body: of(ThemeKey::ComponentOutline),
            body_fill: of(ThemeKey::ComponentBody),
            pin: of(ThemeKey::Pin),
            pin_name: of(ThemeKey::PinName),
            pin_number: of(ThemeKey::PinNumber),
            reference: of(ThemeKey::Reference),
            value: of(ThemeKey::Value),
            field: of(ThemeKey::Fields),
            not_fitted: of(ThemeKey::DnpMarker),
            wire: of(ThemeKey::Wire),
            bus: of(ThemeKey::Bus),
            junction: of(ThemeKey::Junction),
            bus_junction: of(ThemeKey::BusJunction),
            no_connect: of(ThemeKey::NoConnect),
            sheet: of(ThemeKey::Sheet),
            sheet_fill: of(ThemeKey::SheetBackground),
            sheet_name: of(ThemeKey::SheetName),
            sheet_file: of(ThemeKey::SheetFilename),
            sheet_field: of(ThemeKey::SheetFields),
            note: of(ThemeKey::Note),
            rule_area: of(ThemeKey::RuleArea),
            local: label(LabelKind::Local),
            global: label(LabelKind::Global),
            hierarchical: label(LabelKind::Hierarchical),
            sheet_pin: label(LabelKind::SheetPin),
            directive: label(LabelKind::Directive),
            severities: marks.severities,
            selected: marks.selected,
            hovered: on_paper(t.colors.focus),
            added: marks.added,
            changed: marks.changed,
            gone: marks.gone,
            file_colours: match theme.overrides_items {
                true => FileColours::Overridden,
                false => FileColours::AsTheyAre,
            },
        }
    }

    pub(super) fn label(&self, kind: LabelKind) -> Color32 {
        match kind {
            LabelKind::Global => self.global,
            LabelKind::Hierarchical => self.hierarchical,
            LabelKind::SheetPin => self.sheet_pin,
            LabelKind::Directive => self.directive,
            LabelKind::Local | LabelKind::Power | LabelKind::LocalPower => self.local,
        }
    }

    /// The colour of a symbol's field, by its name
    pub(super) fn symbol_field(&self, name: &str) -> Color32 {
        match name {
            "Reference" => self.reference,
            "Value" => self.value,
            _ => self.field,
        }
    }

    /// The colour of a sheet symbol's field, by its name; KiCad 6 and older have a space in it
    pub(super) fn sheet_symbol_field(&self, name: &str) -> Color32 {
        match name {
            "Sheetname" | "Sheet name" => self.sheet_name,
            "Sheetfile" | "Sheet file" => self.sheet_file,
            _ => self.sheet_field,
        }
    }

    /// The colour of a finding's mark
    pub(super) fn severity(&self, severity: Severity) -> Color32 {
        let [error, warning, suggestion, info] = self.severities;
        match severity {
            Severity::Error => error,
            Severity::Warning => warning,
            Severity::Suggestion => suggestion,
            Severity::Info => info,
        }
    }

    /// The colour of a line or a text: the one the file gives it, else that of its kind
    pub(super) fn own(&self, colour: Option<Colour>, kind: Color32) -> Color32 {
        match (colour, self.file_colours) {
            (Some(c), FileColours::Legible { .. }) => {
                ensure_contrast(of_file(c), self.paper, self.text, AA_TEXT)
            }
            (Some(c), FileColours::AsTheyAre) => of_file(c),
            (_, FileColours::Overridden) | (None, _) => kind,
        }
    }

    /// The colour of a ground that a file fills with its own. It stays when the theme overrides the colours of items,
    /// as in what `kicad-cli` 10 draws.
    pub(super) fn fill(&self, own: Colour) -> Color32 {
        match self.file_colours {
            FileColours::Legible { is_dark: true } => of_file(own).gamma_multiply(FILL_ON_DARK),
            _ => of_file(own),
        }
    }
}

fn of_file(c: Colour) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, (c.a * 255.0) as u8)
}

/// The colour as the display list takes it
pub(super) fn paint(c: Color32) -> Color {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    Color::from_rgba8(r, g, b, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::kicad::theme::kicad_default;

    fn colour(r: u8, g: u8, b: u8) -> Colour {
        Colour { r, g, b, a: 1.0 }
    }

    fn tokens() -> [Tokens; 2] {
        [egui::Theme::Dark, egui::Theme::Light].map(Tokens::for_theme)
    }

    /// The marks and their names
    fn marks(inks: &Inks) -> Vec<(&'static str, Color32)> {
        let mut marks = vec![
            ("selected", inks.selected),
            ("hovered", inks.hovered),
            ("added", inks.added),
            ("changed", inks.changed),
            ("gone", inks.gone),
            ("quiet", inks.quiet),
        ];
        marks.extend(inks.severities.map(|c| ("severity", c)));
        marks
    }

    #[test]
    fn marks_read_on_the_paper_of_any_theme() {
        let papers = [
            colour(245, 244, 239),
            colour(0, 0, 0),
            colour(40, 44, 52),
            colour(128, 128, 128),
            colour(0, 60, 130),
        ];
        for t in &tokens() {
            for paper in papers {
                let mut theme = kicad_default();
                theme.colours.insert(ThemeKey::Background, paper);
                let inks = Inks::from_theme(&theme, t);
                for (name, mark) in marks(&inks) {
                    let ratio = contrast(mark, inks.paper);
                    assert!(ratio >= AA_TEXT, "{name} on {paper:?}: {ratio}");
                }
            }
        }
    }

    #[test]
    fn a_file_colour_shows_as_in_kicad_unless_the_theme_overrides_it() {
        let [dark, _] = tokens();
        let mut theme = kicad_default();
        let (own, wire) = (colour(250, 240, 10), theme.colour(ThemeKey::Wire));
        let inks = Inks::from_theme(&theme, &dark);
        assert_eq!(inks.own(Some(own), inks.wire), of_file(own));
        assert_eq!(inks.own(None, inks.wire), of_file(wire.unwrap()));

        theme.overrides_items = true;
        let inks = Inks::from_theme(&theme, &dark);
        assert_eq!(inks.own(Some(own), inks.wire), inks.wire);

        let inks = Inks::from_tokens(&dark, true);
        let dim = inks.own(Some(colour(10, 10, 10)), inks.wire);
        assert!(contrast(dim, inks.paper) >= AA_TEXT);
    }

    #[test]
    fn what_a_theme_does_not_show_is_transparent() {
        let [_, light] = tokens();
        let inks = Inks::from_theme(&kicad_default(), &light);
        assert_eq!(inks.sheet_fill, Color32::TRANSPARENT);
    }
}
