//! What a renderer made of the pictures it has drawn, kept while the picture is in use.

use paint_list::{PictureLevel, WeakBlob};
use std::collections::HashMap;

/// By the id of a picture's pixels, with a weak hold on them: an entry goes when nothing else has the pixels
pub(crate) struct Pictures<T>(HashMap<u64, (WeakBlob<u8>, T)>);

impl<T> Default for Pictures<T> {
    fn default() -> Pictures<T> {
        Pictures(HashMap::new())
    }
}

impl<T> std::fmt::Debug for Pictures<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pictures({})", self.0.len())
    }
}

impl<T> Pictures<T> {
    /// What was made of a picture, made now when it is new
    pub(crate) fn get(&mut self, of: &PictureLevel, make: impl FnOnce() -> T) -> &T {
        let (_, made) =
            (self.0.entry(of.rgba().id())).or_insert_with(|| (of.rgba().downgrade(), make()));
        made
    }

    /// Lets go of what was made of pictures that are gone
    pub(crate) fn tidy(&mut self) {
        self.0.retain(|_, (pixels, _)| pixels.upgrade().is_some());
    }

    #[cfg(feature = "gpu")]
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u64, &T)> {
        self.0.iter().map(|(id, (_, made))| (*id, made))
    }
}

#[cfg(all(test, feature = "cpu"))]
mod tests {
    use super::*;
    use paint_list::Picture;

    #[test]
    fn what_was_made_goes_with_its_picture() {
        let mut made = Pictures::default();
        let picture = Picture::new((1, 1), vec![255; 4]).unwrap();
        assert_eq!(*made.get(picture.at_scale(1.0), || 1), 1);
        made.tidy();
        assert_eq!(*made.get(picture.at_scale(1.0), || 2), 1);
        drop(picture);
        made.tidy();
        assert!(made.0.is_empty());
    }
}
