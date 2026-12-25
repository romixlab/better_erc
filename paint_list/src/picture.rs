//! Pictures made of pixels, for [`crate::Op::Image`].

use peniko::Blob;
use std::fmt;
use std::sync::Arc;

/// The longest side of a picture, pixels: what every GPU takes as a texture
pub const PICTURE_SIDE_MAX: u16 = 8_192;

/// A picture with smaller copies of itself, each half as large as the one before, so that it is smooth when it is far
/// away. Cloning it copies no pixels.
#[derive(Clone)]
pub struct Picture {
    /// The full size first; never empty
    levels: Arc<[PictureLevel]>,
}

/// A picture at one size
#[derive(Clone)]
pub struct PictureLevel {
    width: u16,
    height: u16,
    rgba: Blob<u8>,
}

impl PictureLevel {
    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    /// Rows from the top, four bytes a pixel (red, green, blue, alpha), premultiplied. Its id stands for the contents.
    pub fn rgba(&self) -> &Blob<u8> {
        &self.rgba
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (width, height) = self.size();
        write!(f, "Picture({width}x{height})")
    }
}

impl Picture {
    /// A picture from rows from the top, four bytes a pixel (red, green, blue, alpha), not premultiplied. `None` when
    /// the bytes do not fit the size, and for a side of 0 or above [`PICTURE_SIDE_MAX`].
    pub fn new((width, height): (u16, u16), mut rgba: Vec<u8>) -> Option<Picture> {
        let is_side = |side: u16| (1..=PICTURE_SIDE_MAX).contains(&side);
        let bytes = usize::from(width) * usize::from(height) * 4;
        if !is_side(width) || !is_side(height) || rgba.len() != bytes {
            return None;
        }
        for [r, g, b, a] in rgba.as_chunks_mut().0 {
            let alpha = u16::from(*a);
            let part = |c: u8| ((u16::from(c) * alpha + 127) / 255) as u8;
            [*r, *g, *b] = [part(*r), part(*g), part(*b)];
        }
        let mut levels = Vec::new();
        let (mut size, mut pixels) = ((width, height), rgba);
        while size != (1, 1) {
            let (half, smaller) = halved(size, &pixels);
            levels.push(level(size, pixels));
            (size, pixels) = (half, smaller);
        }
        levels.push(level(size, pixels));
        Some(Picture {
            levels: levels.into(),
        })
    }

    /// Width and height in pixels
    pub fn size(&self) -> (u16, u16) {
        (self.levels[0].width, self.levels[0].height)
    }

    /// The copy to draw when a pixel of the full picture takes `px` pixels on the screen
    pub fn at_scale(&self, px: f64) -> &PictureLevel {
        let halvings = (1.0 / px.max(f64::MIN_POSITIVE)).log2().round().max(0.0);
        let last = self.levels.len() - 1;
        &self.levels[(halvings as usize).min(last)]
    }
}

fn level((width, height): (u16, u16), rgba: Vec<u8>) -> PictureLevel {
    PictureLevel {
        width,
        height,
        rgba: Blob::from(rgba),
    }
}

/// The picture half as large: each pixel is the mean of the up to four it stands for
fn halved((width, height): (u16, u16), rgba: &[u8]) -> ((u16, u16), Vec<u8>) {
    let half = (width.div_ceil(2), height.div_ceil(2));
    let [w, h, half_w, half_h] = [width, height, half.0, half.1].map(usize::from);
    let mut out = Vec::with_capacity(half_w * half_h * 4);
    for y in 0..half_h {
        // The last row and column of an odd side stand for themselves
        let rows = [2 * y, (2 * y + 1).min(h - 1)];
        for x in 0..half_w {
            let columns = [2 * x, (2 * x + 1).min(w - 1)];
            let pixels = rows.map(|row| columns.map(|column| (row * w + column) * 4));
            for part in 0..4 {
                let sum: u16 = pixels
                    .iter()
                    .flatten()
                    .map(|p| u16::from(rgba[p + part]))
                    .sum();
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    (half, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_has_half_sizes_down_to_one_pixel() {
        let white_and_clear = [[255, 255, 255, 255], [255, 255, 255, 0]].concat();
        let picture = Picture::new((2, 3), white_and_clear.repeat(3)).unwrap();
        let sizes: Vec<_> = picture.levels.iter().map(|l| (l.width, l.height)).collect();
        assert_eq!(sizes, [(2, 3), (1, 2), (1, 1)]);
        // What does not show gives the mean no colour
        assert_eq!(picture.levels[1].rgba.data()[..4], [128; 4]);
        let width = |px| picture.at_scale(px).width();
        assert_eq!([4.0, 1.0, 0.8, 0.5, 0.0].map(width), [2, 2, 2, 1, 1]);
    }

    #[test]
    fn bytes_that_do_not_fit_are_no_picture() {
        assert!(Picture::new((2, 2), vec![0; 15]).is_none());
        assert!(Picture::new((0, 2), Vec::new()).is_none());
        let long = usize::from(PICTURE_SIDE_MAX) + 1;
        assert!(Picture::new((PICTURE_SIDE_MAX + 1, 1), vec![0; long * 4]).is_none());
    }
}
