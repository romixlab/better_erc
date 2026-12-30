//! The colour of a board (VIEW-68): a mark beside its name, and the text `board/` before the items of a linked board.
//!
//! Which board has which place in the palette is [`Session::board_colours`]. The name of the board is always beside its
//! colour, since more boards than colours repeat them, and nobody has to tell colours apart.

use crate::session::{BoardColours, Session};
use better_erc::workspace::{ItemRef, ProjectName};
use egui::text::LayoutJob;
use egui::{
    Color32, Context, FontSelection, Id, Painter, Pos2, Rect, Response, RichText, Sense, Ui, Vec2,
    WidgetInfo, WidgetType, vec2,
};
use std::sync::Arc;
use ve_theme::contrast::{AA_TEXT, ensure_contrast};
use ve_theme::{Tokens, UiExt};

/// How many boards have a colour of their own
const COLOURS: usize = 8;

/// What the theme's own colours for labels lack on a dark ground: cobalt, fuchsia, yellow
const MORE_DARK: [Color32; 3] = [
    Color32::from_rgb(0x4a, 0x7d, 0xff),
    Color32::from_rgb(0xd4, 0x5b, 0xe0),
    Color32::from_rgb(0xf5, 0xe6, 0x6b),
];
/// The same on a light ground: navy, fuchsia, petrol
const MORE_LIGHT: [Color32; 3] = [
    Color32::from_rgb(0x1d, 0x2a, 0x7d),
    Color32::from_rgb(0xc0, 0x26, 0xc4),
    Color32::from_rgb(0x00, 0x47, 0x4f),
];

/// The side of a mark, points
pub(crate) const MARK: f32 = 8.0;

/// The colours of the marks, in the order the boards take them
fn palette(tokens: &Tokens, is_dark: bool) -> [Color32; COLOURS] {
    let [a, b, c, d, e] = tokens.colors.cat;
    let [f, g, h] = match is_dark {
        true => MORE_DARK,
        false => MORE_LIGHT,
    };
    [a, b, c, d, e, f, g, h]
}

/// `color` as a text that reads on every ground of a list. A row under the pointer is the hardest one but for the
/// selection, which [`BoardInks::on`] is for.
fn text_color(tokens: &Tokens, color: Color32) -> Color32 {
    tokens.legible(color, tokens.colors.hover)
}

/// The colours of the boards in the theme of now. A picture that is kept between frames has them in its key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoardInks {
    colours: Arc<BoardColours>,
    marks: [Color32; COLOURS],
    texts: [Color32; COLOURS],
}

impl BoardInks {
    /// Those of this frame
    pub fn of(ui: &Ui) -> BoardInks {
        let tokens = Tokens::of_ui(ui);
        let marks = palette(&tokens, ui.visuals().dark_mode);
        BoardInks {
            colours: colours(ui.ctx()),
            marks,
            texts: marks.map(|c| text_color(&tokens, c)),
        }
    }

    /// The colour of the mark of the board that `item` is on; `None` where no board needs one
    pub fn mark(&self, item: &ItemRef) -> Option<Color32> {
        let place = self.colours.place(item)?;
        Some(self.marks[place % COLOURS])
    }

    /// The colour of the mark of a board by its name
    pub fn mark_named(&self, project: &ProjectName, board: &str) -> Option<Color32> {
        let place = self.colours.place_named(project, board)?;
        Some(self.marks[place % COLOURS])
    }

    /// The colour of the first board of a project
    pub fn project(&self, project: &ProjectName) -> Option<Color32> {
        let place = self.colours.of_project(project)?;
        Some(self.marks[place % COLOURS])
    }

    /// The colour of a text about the board that `item` is on, such as the title of its frame
    pub fn text(&self, item: &ItemRef) -> Option<Color32> {
        let place = self.colours.place(item)?;
        Some(self.texts[place % COLOURS])
    }

    /// The same for a board by its name
    pub fn text_named(&self, project: &ProjectName, board: &str) -> Option<Color32> {
        let place = self.colours.place_named(project, board)?;
        Some(self.texts[place % COLOURS])
    }

    /// [`BoardInks::text`] of a place in the palette, on the ground `ground` when that is not a list's
    fn on(&self, place: usize, ground: Option<(Color32, Color32)>) -> Color32 {
        let place = place % COLOURS;
        match ground {
            Some((ground, ink)) => ensure_contrast(self.marks[place], ground, ink, AA_TEXT),
            None => self.texts[place],
        }
    }
}

/// Where the context keeps the colours of a frame
fn storage() -> Id {
    Id::new("board colours")
}

/// Hands the colours of the boards to everything that draws in this frame
pub(crate) fn share_board_colours(ctx: &Context, session: &Session) {
    let colours = session.board_colours();
    ctx.data_mut(|d| d.insert_temp(storage(), colours));
}

fn colours(ctx: &Context) -> Arc<BoardColours> {
    ctx.data(|d| d.get_temp(storage())).unwrap_or_default()
}

/// The mark of the board that `item` is on, a small filled square whose tooltip names the board; nothing where no
/// board needs one. The name goes beside it.
pub fn board_mark(ui: &mut Ui, item: &ItemRef) -> Option<Response> {
    let color = BoardInks::of(ui).mark(item)?;
    Some(mark(ui, color, &item.board.name))
}

/// [`board_mark`] of a board by its name, for a text that has no more
pub fn board_mark_named(ui: &mut Ui, project: &ProjectName, board: &str) -> Option<Response> {
    let color = BoardInks::of(ui).mark_named(project, board)?;
    Some(mark(ui, color, board))
}

fn mark(ui: &mut Ui, color: Color32, board: &str) -> Response {
    let height = ui.text_style_height(&egui::TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(vec2(MARK, height), Sense::hover());
    let name = format!("Colour of board {board}");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, &name));
    if ui.is_rect_visible(rect) {
        paint_mark(ui.painter(), rect.center(), color);
    }
    response.on_hover_text(format!("Board {board}"))
}

/// Paints a mark around `at`
pub(crate) fn paint_mark(painter: &Painter, at: Pos2, color: Color32) {
    painter.rect_filled(Rect::from_center_size(at, Vec2::splat(MARK)), 1.5, color);
}

/// The mark of the board that `item` is on and `text`, which names the board, in a quiet line
pub fn on_board(ui: &mut Ui, item: &ItemRef, text: impl Into<RichText>) -> Response {
    board_mark(ui, item);
    ui.muted_label(text)
}

/// `text`, the name of something of `project`, where each `board/` of a linked board has the colour of that board and
/// the rest is as `style` makes it. `None` when it names no linked board: the text is as good as it is.
///
/// `ground` is the fill behind it and the ink the text has there, when that is another ground than a list's.
pub fn board_text(
    ui: &Ui,
    project: &ProjectName,
    text: &str,
    ground: Option<(Color32, Color32)>,
    style: impl Fn(RichText) -> RichText,
) -> Option<LayoutJob> {
    let colours = colours(ui.ctx());
    let prefixes = colours.prefixes(project, text);
    if prefixes.is_empty() {
        return None;
    }
    let inks = BoardInks::of(ui);
    let mut job = LayoutJob::default();
    let mut add = |text: RichText| {
        text.append_to(
            &mut job,
            ui.style(),
            FontSelection::Default,
            ui.text_valign(),
        );
    };
    let mut at = 0;
    for (range, place) in prefixes {
        if at < range.start {
            add(style(RichText::new(&text[at..range.start])));
        }
        at = range.end;
        // The colour last: it goes before the one of the style
        add(style(RichText::new(&text[range])).color(inks.on(place, ground)));
    }
    if at < text.len() {
        add(style(RichText::new(&text[at..])));
    }
    Some(job)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ve_theme::contrast::contrast;
    use ve_theme::hue;

    /// The themes with the grounds a mark or a text can be on
    fn themes() -> [(&'static str, Tokens, bool); 2] {
        [
            ("dark", Tokens::dark(), true),
            ("light", Tokens::light(), false),
        ]
    }

    #[test]
    fn no_colour_reads_as_an_alert_and_all_are_apart() {
        for (theme, tokens, is_dark) in themes() {
            let marks = palette(&tokens, is_dark);
            for (at, mark) in marks.iter().enumerate() {
                assert!(!hue::is_alert_hue(*mark), "{theme} {at}");
                for (other, color) in marks.iter().enumerate().skip(at + 1) {
                    let apart = hue::delta_e(*mark, *color);
                    assert!(apart > 0.1, "{theme} {at} and {other}: {apart}");
                }
            }
        }
    }

    #[test]
    fn marks_and_texts_read_on_every_ground() {
        for (theme, tokens, is_dark) in themes() {
            let c = &tokens.colors;
            let grounds = [c.bg, c.surface, c.surface_raised, c.hover];
            for (at, mark) in palette(&tokens, is_dark).into_iter().enumerate() {
                let text = text_color(&tokens, mark);
                assert!(!hue::is_alert_hue(text), "{theme} {at}");
                for ground in grounds {
                    let name = format!("{theme} {at} on {ground:?}");
                    assert!(contrast(mark, ground) >= 3.0, "the mark, {name}");
                    assert!(contrast(text, ground) >= AA_TEXT, "the text, {name}");
                }
                assert!(contrast(mark, c.selection) >= 3.0, "{theme} {at}, selected");
                let selected = ensure_contrast(mark, c.selection, c.text, AA_TEXT);
                assert!(contrast(selected, c.selection) >= AA_TEXT, "{theme} {at}");
            }
        }
    }

    #[test]
    fn the_colours_of_the_theme_come_first() {
        for (_, tokens, is_dark) in themes() {
            assert_eq!(palette(&tokens, is_dark)[..5], tokens.colors.cat);
        }
    }
}
