//! The colours of a sheet's things, from the theme.

use better_erc::checks::Severity;
use better_erc::model::LabelKind;
use better_erc::model::geometry::Colour;
use egui::{Color32, Ui};
use paint_list::Color;
use ve_theme::contrast::{AA_TEXT, ensure_contrast};
use ve_theme::{Tokens, Tone};

/// How much of a file's own fill colour shows on a dark ground: it was chosen for white paper
const FILL_ON_DARK: f32 = 0.25;

/// The colours a sheet is drawn in. A sheet drawn in others is another picture, so they are part of what is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Inks {
    /// Around the paper
    pub(super) ground: Color32,
    pub(super) paper: Color32,
    pub(super) frame: Color32,
    pub(super) text: Color32,
    /// Pin names, and free texts
    pub(super) quiet: Color32,
    pub(super) body: Color32,
    pub(super) body_fill: Color32,
    pub(super) wire: Color32,
    pub(super) bus: Color32,
    pub(super) sheet: Color32,
    global: Color32,
    hierarchical: Color32,
    /// By severity, the worst first
    severities: [Color32; 4],
    /// What is selected, and what the pointer is on
    pub(super) selected: Color32,
    pub(super) hovered: Color32,
    /// What is new, changed or gone since the older revision
    pub(super) added: Color32,
    pub(super) changed: Color32,
    pub(super) gone: Color32,
    is_dark: bool,
}

impl Inks {
    pub(super) fn of(ui: &Ui) -> Inks {
        Inks::from_tokens(&Tokens::of_ui(ui), ui.visuals().dark_mode)
    }

    pub(super) fn from_tokens(t: &Tokens, is_dark: bool) -> Inks {
        let c = &t.colors;
        let on_paper = |colour| t.legible(colour, c.surface);
        let [violet, teal, blue, ..] = c.cat;
        Inks {
            ground: c.bg,
            paper: c.surface,
            frame: c.line_strong,
            text: c.text,
            quiet: c.text_muted,
            body: c.text_muted,
            body_fill: c.surface_raised,
            wire: on_paper(c.status.ok.solid),
            bus: on_paper(blue),
            sheet: on_paper(blue),
            global: on_paper(violet),
            hierarchical: on_paper(teal),
            severities: [Tone::Crit, Tone::Warn, Tone::Accent, Tone::Neutral]
                .map(|tone| on_paper(tone.ink(t))),
            selected: on_paper(c.accent),
            hovered: c.focus,
            added: on_paper(Tone::Good.ink(t)),
            changed: on_paper(Tone::Warn.ink(t)),
            gone: on_paper(Tone::Crit.ink(t)),
            is_dark,
        }
    }

    pub(super) fn label(&self, kind: LabelKind) -> Color32 {
        match kind {
            LabelKind::Global => self.global,
            LabelKind::Hierarchical | LabelKind::SheetPin => self.hierarchical,
            LabelKind::Local | LabelKind::Power | LabelKind::LocalPower | LabelKind::Directive => {
                self.text
            }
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

    /// A file's own colour for a line or a text, made legible on the paper, or the theme's
    pub(super) fn own(&self, colour: Option<Colour>, theme: Color32) -> Color32 {
        colour.map_or(theme, |c| {
            ensure_contrast(of_file(c), self.paper, self.text, AA_TEXT)
        })
    }

    /// A file's own colour for a ground
    pub(super) fn fill(&self, own: Colour) -> Color32 {
        match self.is_dark {
            true => of_file(own).gamma_multiply(FILL_ON_DARK),
            false => of_file(own),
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
