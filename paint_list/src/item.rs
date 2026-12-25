//! What a layer holds: one thing to draw each, with its box.

use crate::picture::Picture;
use crate::text::TextBlock;
use kurbo::{Affine, BezPath, Rect, Shape};
use peniko::{Color, Fill};
use std::sync::Arc;

/// How a line is drawn
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// World units
    pub width: f64,
    /// Never thinner than this on the screen, so that a line does not fade when it is far away; pixels
    pub px_min: f64,
    /// Lengths of dashes and gaps in turn, in line widths; empty for a solid line
    pub dashes: Vec<f64>,
}

impl Stroke {
    /// A solid line that is at least one pixel wide
    pub fn new(width: f64) -> Stroke {
        Stroke {
            width,
            px_min: 1.0,
            dashes: Vec::new(),
        }
    }

    pub fn dashed(self, dashes: impl Into<Vec<f64>>) -> Stroke {
        Stroke {
            dashes: dashes.into(),
            ..self
        }
    }
}

/// One thing to draw
#[derive(Clone, Debug)]
pub enum Op {
    Fill {
        path: BezPath,
        rule: Fill,
        colour: Color,
    },
    Stroke {
        path: BezPath,
        stroke: Stroke,
        colour: Color,
    },
    /// A text, from its own space (1 for the font size, the first baseline at 0) to the item's
    Text {
        block: Arc<TextBlock>,
        transform: Affine,
        colour: Color,
    },
    /// A picture, from its own space (a pixel is 1 by 1, the top left corner at 0) to the item's
    Image { picture: Picture, transform: Affine },
    /// Items that show only inside of a path
    Clip { path: BezPath, items: Vec<Item> },
    /// A fragment at a place. `opacity` thins the colours of what is in it, 1 for as they are
    Place {
        fragment: Arc<Fragment>,
        transform: Affine,
        opacity: f32,
    },
}

/// One thing to draw and the box it stays in
#[derive(Clone, Debug)]
pub struct Item {
    op: Op,
    bounds: Rect,
}

impl Item {
    pub fn new(op: Op) -> Item {
        let bounds = match &op {
            Op::Fill { path, .. } | Op::Clip { path, .. } => path.bounding_box(),
            Op::Stroke { path, stroke, .. } => {
                let half = stroke.width / 2.0;
                path.bounding_box().inflate(half, half)
            }
            Op::Text {
                block, transform, ..
            } => transform.transform_rect_bbox(block.bounds()),
            Op::Image { picture, transform } => {
                let (width, height) = picture.size();
                let own = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
                transform.transform_rect_bbox(own)
            }
            Op::Place {
                fragment,
                transform,
                ..
            } => transform.transform_rect_bbox(fragment.bounds()),
        };
        Item { op, bounds }
    }

    pub fn fill(shape: impl Shape, colour: Color) -> Item {
        Item::new(Op::Fill {
            path: shape.into_path(TOLERANCE),
            rule: Fill::NonZero,
            colour,
        })
    }

    pub fn stroke(shape: impl Shape, stroke: Stroke, colour: Color) -> Item {
        Item::new(Op::Stroke {
            path: shape.into_path(TOLERANCE),
            stroke,
            colour,
        })
    }

    pub fn text(block: Arc<TextBlock>, transform: Affine, colour: Color) -> Item {
        Item::new(Op::Text {
            block,
            transform,
            colour,
        })
    }

    /// A picture that fills `into`, its pixels as wide as they have to be
    pub fn image(picture: Picture, into: Rect) -> Item {
        let (width, height) = picture.size();
        let scale = (
            into.width() / f64::from(width),
            into.height() / f64::from(height),
        );
        let transform = Affine::translate(into.origin().to_vec2())
            * Affine::scale_non_uniform(scale.0, scale.1);
        Item::new(Op::Image { picture, transform })
    }

    pub fn place(fragment: Arc<Fragment>, transform: Affine) -> Item {
        Item::new(Op::Place {
            fragment,
            transform,
            opacity: 1.0,
        })
    }

    pub fn op(&self) -> &Op {
        &self.op
    }

    /// The box in the space the item is in: world units in a layer. A line drawn wider than its own width to stay
    /// visible can leave it by a pixel.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
}

/// How far a circle's curve may be from the circle, in world units. Curves stay curves in the list, so this is about
/// the few pieces a circle is made of and not about the zoom.
const TOLERANCE: f64 = 0.1;

/// A version of a fragment, for when it is at least so large
#[derive(Clone, Debug)]
pub struct Level {
    /// The longer side of the fragment on the screen from which this version is used, pixels
    pub px_from: f64,
    pub items: Vec<Item>,
}

/// Items that are drawn once and placed many times
#[derive(Clone, Debug)]
pub struct Fragment {
    /// The most detailed first
    levels: Vec<Level>,
    bounds: Rect,
}

impl Fragment {
    /// A fragment with these versions; the smallest `px_from` is also used below it
    pub fn new(mut levels: Vec<Level>) -> Fragment {
        levels.sort_by(|a, b| b.px_from.total_cmp(&a.px_from));
        let items = levels.iter().flat_map(|l| &l.items);
        Fragment {
            bounds: union(items.map(Item::bounds)),
            levels,
        }
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// The items to draw when its longer side has `px` pixels
    pub fn at_size(&self, px: f64) -> &[Item] {
        let level = self.levels.iter().find(|l| l.px_from <= px);
        level
            .or(self.levels.last())
            .map_or(&[], |l| l.items.as_slice())
    }
}

/// The box around boxes; empty at the origin without any
pub(crate) fn union(boxes: impl Iterator<Item = Rect>) -> Rect {
    boxes.reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(size: f64) -> Item {
        Item::fill(Rect::new(0.0, 0.0, size, size), Color::BLACK)
    }

    #[test]
    fn a_fragment_gives_the_version_for_its_size() {
        let level = |px_from, size| Level {
            px_from,
            items: vec![square(size)],
        };
        let fragment = Fragment::new(vec![level(5.0, 2.0), level(40.0, 3.0)]);
        let shown = |px| fragment.at_size(px)[0].bounds().width();
        assert_eq!([100.0, 40.0, 39.0, 1.0].map(shown), [3.0, 3.0, 2.0, 2.0]);
        assert_eq!(fragment.bounds().width(), 3.0);
        assert!(Fragment::new(Vec::new()).at_size(9.0).is_empty());
    }

    #[test]
    fn a_placed_fragment_has_its_box_where_it_is_placed() {
        let fragment = Arc::new(Fragment::new(vec![Level {
            px_from: 0.0,
            items: vec![square(10.0)],
        }]));
        let turned = Affine::translate((100.0, 0.0)) * Affine::rotate(std::f64::consts::FRAC_PI_2);
        let bounds = Item::place(fragment, turned).bounds();
        assert!(
            (bounds.x0 - 90.0).abs() < 1e-9 && (bounds.y1 - 10.0).abs() < 1e-9,
            "{bounds:?}"
        );
    }
}
