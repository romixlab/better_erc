//! The drawing sheet template of a schematic (`VIEW-58`): the frame, the title block and the pictures around a sheet.
//!
//! A [`DrawingSheet`] is what a `.kicad_wks` file says. Its places are distances from a corner of the frame inside the
//! margins, so one template fits any paper. A [`LaidSheet`] is that template on one page: its items in nanometres
//! from the top left corner of the paper, repeats written out and variables filled in. [`SheetTemplate`] is what a
//! [`crate::geometry::SheetGeometry`] names: the template with where it came from.

use crate::geometry::{Colour, HAlign, Rect, Text, VAlign};
use crate::layout::Pt;
use std::sync::Arc;

/// Where a template was found
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TemplateOrigin {
    /// KiCad's own default sheet
    #[default]
    BuiltIn,
    /// A file, by the path the project names
    File(String),
    /// A file embedded in the root schematic, by its name
    Embedded(String),
}

/// The template a sheet is drawn with
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetTemplate {
    pub origin: TemplateOrigin,
    pub sheet: DrawingSheet,
    /// Why the template the project names was not read; `sheet` is then KiCad's default sheet
    pub problem: Option<String>,
    /// The font of a text that names none; `None` for KiCad's stroke font
    pub default_font: Option<String>,
}

/// A drawing sheet as its file has it
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawingSheet {
    pub setup: Setup,
    /// From the back to the front
    pub items: Vec<TemplateItem>,
}

/// What holds for the items that do not say it themselves, nanometres
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    /// Height and width of a character
    pub text_size: (i64, i64),
    pub line_width: i64,
    /// The pen of a text
    pub text_line_width: i64,
    pub left_margin: i64,
    pub right_margin: i64,
    pub top_margin: i64,
    pub bottom_margin: i64,
}

impl Default for Setup {
    /// The values KiCad takes for what a file leaves out
    fn default() -> Setup {
        Setup {
            text_size: (1_500_000, 1_500_000),
            line_width: 150_000,
            text_line_width: 150_000,
            left_margin: 10_000_000,
            right_margin: 10_000_000,
            top_margin: 10_000_000,
            bottom_margin: 10_000_000,
        }
    }
}

/// A corner of the frame inside the margins
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corner {
    /// `ltcorner`
    LeftTop,
    /// `rtcorner`
    RightTop,
    /// `lbcorner`
    LeftBottom,
    /// `rbcorner`, which a file may leave out
    #[default]
    RightBottom,
}

/// A place by its distance from a corner, positive towards the middle of the sheet, nanometres
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Anchored {
    pub x: i64,
    pub y: i64,
    pub corner: Corner,
}

impl Anchored {
    /// The place on a paper whose frame inside the margins is `frame`
    pub fn on(self, frame: Rect) -> Pt {
        let (x, y) = (self.x, self.y);
        let right = frame.max.x.saturating_sub(x);
        let left = frame.min.x.saturating_add(x);
        let bottom = frame.max.y.saturating_sub(y);
        let top = frame.min.y.saturating_add(y);
        match self.corner {
            Corner::LeftTop => Pt::new(left, top),
            Corner::RightTop => Pt::new(right, top),
            Corner::LeftBottom => Pt::new(left, bottom),
            Corner::RightBottom => Pt::new(right, bottom),
        }
    }

    /// The place `times` steps further
    pub fn stepped(self, step: (i64, i64), times: u32) -> Anchored {
        let far = |from: i64, by: i64| from.saturating_add(by.saturating_mul(i64::from(times)));
        Anchored {
            x: far(self.x, step.0),
            y: far(self.y, step.1),
            corner: self.corner,
        }
    }
}

/// The pages an item is on
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnPages {
    #[default]
    All,
    /// `page1only`
    First,
    /// `notonpage1`
    NotFirst,
}

/// How often an item is drawn, each time a step further from its corner
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Repeat {
    /// 1 for an item drawn once
    pub count: u32,
    /// `incrx` and `incry`, nanometres
    pub step: (i64, i64),
    /// `inclabel`: how much the number or the letter at the end of a text grows with each step
    pub label_step: i32,
}

impl Default for Repeat {
    fn default() -> Repeat {
        Repeat {
            count: 1,
            step: (0, 0),
            label_step: 1,
        }
    }
}

/// One item of a template
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateItem {
    pub on: OnPages,
    pub repeat: Repeat,
    pub shape: TemplateShape,
}

/// What an item draws. A width of 0 is the default of [`Setup`].
#[derive(Clone, Debug, PartialEq)]
pub enum TemplateShape {
    Line {
        start: Anchored,
        end: Anchored,
        width: i64,
    },
    Rect {
        start: Anchored,
        end: Anchored,
        width: i64,
    },
    /// Filled outlines, their points relative to `at` before the turn
    Polygon {
        at: Anchored,
        /// Degrees, counter-clockwise
        turn: f64,
        width: i64,
        outlines: Vec<Vec<Pt>>,
    },
    Text(TemplateText),
    /// A picture around its middle
    Bitmap {
        at: Anchored,
        /// 1 for a pixel of 1/300 inch, unless the picture names its own resolution
        scale: f64,
        /// The PNG file, not decoded: it is not to be trusted
        png: Arc<[u8]>,
    },
}

/// A text of a template
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateText {
    /// With its variables (`${TITLE}`)
    pub text: String,
    pub at: Anchored,
    /// Degrees, counter-clockwise
    pub turn: f64,
    /// The font family; `None` for KiCad's stroke font
    pub face: Option<String>,
    /// Height and width of a character; 0 for the default
    pub size: (i64, i64),
    /// 0 for the default
    pub line_width: i64,
    pub is_bold: bool,
    pub is_italic: bool,
    /// `None` for the theme's
    pub colour: Option<Colour>,
    pub halign: HAlign,
    pub valign: VAlign,
    /// `maxlen`: a longer text is drawn narrower; 0 for no limit
    pub width_max: i64,
    /// `maxheight`: a higher text is drawn lower; 0 for no limit
    pub height_max: i64,
}

impl Default for TemplateText {
    fn default() -> TemplateText {
        TemplateText {
            text: String::new(),
            at: Anchored::default(),
            turn: 0.0,
            face: None,
            size: (0, 0),
            line_width: 0,
            is_bold: false,
            is_italic: false,
            colour: None,
            // Not the defaults of the types: KiCad writes only what differs from these
            halign: HAlign::Left,
            valign: VAlign::Center,
            width_max: 0,
            height_max: 0,
        }
    }
}

/// A template on one page
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaidSheet {
    /// From the back to the front
    pub items: Vec<LaidItem>,
    /// What is not as the project wants it, in a sentence for the page: a template that was not read, items beyond a
    /// limit
    pub problem: Option<String>,
}

/// An item of a page, nanometres from the top left corner of the paper
#[derive(Clone, Debug, PartialEq)]
pub enum LaidItem {
    Line {
        a: Pt,
        b: Pt,
        width: i64,
    },
    Rect {
        rect: Rect,
        width: i64,
    },
    /// A filled outline
    Polygon {
        points: Vec<Pt>,
        width: i64,
    },
    Text {
        text: Text,
        /// `None` for the theme's
        colour: Option<Colour>,
        /// Degrees, counter-clockwise around `text.at`, to turn it by; 0 for one that reads to the right or upwards
        turn: f64,
    },
    Bitmap {
        /// The middle of the picture
        at: Pt,
        scale: f64,
        /// The PNG file, not decoded: it is not to be trusted
        png: Arc<[u8]>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_measured_from_its_corner_inwards() {
        let frame = Rect::of(Pt::new(10, 10), Pt::new(110, 60));
        let place = |corner| Anchored { x: 3, y: 2, corner }.on(frame);
        assert_eq!(place(Corner::LeftTop), Pt::new(13, 12));
        assert_eq!(place(Corner::RightTop), Pt::new(107, 12));
        assert_eq!(place(Corner::LeftBottom), Pt::new(13, 58));
        assert_eq!(place(Corner::RightBottom), Pt::new(107, 58));
        let far = Anchored::default().stepped((i64::MAX, 1), 7);
        assert_eq!((far.x, far.y), (i64::MAX, 7));
    }
}
