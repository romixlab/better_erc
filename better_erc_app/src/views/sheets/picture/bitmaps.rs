//! The pictures of a drawing sheet: PNG files that are not to be trusted, decoded within limits (`VIEW-58`).

use paint_list::{PICTURE_SIDE_MAX, Picture};
use png::{ColorType, Decoder, Limits, Transformations, Unit};
use std::io::Cursor;

/// The most pixels of a picture that are decoded: 4096 by 4096
const PIXELS_MAX: u64 = 1 << 24;
/// What the decoder may take beside the pixels, bytes
const DECODER_BYTES_MAX: usize = 16 << 20;
/// The resolution KiCad takes for a file that says none, pixels per inch
const PPI: f64 = 300.0;
const NM_PER_INCH: f64 = 25_400_000.0;
const NM_PER_METRE: f64 = 1e9;

/// A picture with the size it has at scale 1
#[derive(Clone, Debug)]
pub(super) struct Bitmap {
    pub(super) picture: Picture,
    /// Width and height, nanometres
    pub(super) size: (f64, f64),
}

/// Decodes a PNG file of at most `pixels_max` pixels, and never more than [`PIXELS_MAX`]; else why it does not show
pub(super) fn decode(file: &[u8], pixels_max: u64) -> Result<Bitmap, String> {
    let limits = Limits {
        bytes: DECODER_BYTES_MAX,
    };
    let mut decoder = Decoder::new_with_limits(Cursor::new(file), limits);
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    let (width, height) = info.size();
    let side = |side: u32| u16::try_from(side).ok().filter(|s| *s <= PICTURE_SIDE_MAX);
    let is_small = u64::from(width) * u64::from(height) <= pixels_max.min(PIXELS_MAX);
    let (Some(w), Some(h), true) = (side(width), side(height), is_small) else {
        return Err(format!("{width} by {height} pixels are too many"));
    };
    let metres = info.pixel_dims.filter(|d| d.unit == Unit::Meter);
    let pitch = |per_metre: Option<u32>| match per_metre {
        Some(n) if n > 0 => NM_PER_METRE / f64::from(n),
        _ => NM_PER_INCH / PPI,
    };
    let size = (
        f64::from(width) * pitch(metres.map(|d| d.xppu)),
        f64::from(height) * pitch(metres.map(|d| d.yppu)),
    );

    let bytes = reader.output_buffer_size().ok_or("it is too large")?;
    let mut pixels = vec![0; bytes];
    let frame = reader.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    pixels.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        ColorType::Rgba => pixels,
        ColorType::GrayscaleAlpha => {
            let grey = pixels.as_chunks().0.iter();
            grey.flat_map(|[grey, alpha]| [*grey, *grey, *grey, *alpha])
                .collect()
        }
        other => return Err(format!("its pixels are of the kind {other:?}")),
    };
    let picture = Picture::new((w, h), rgba).ok_or("its pixels do not fit its size")?;
    Ok(Bitmap { picture, size })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use png::{BitDepth, Encoder, PixelDimensions};

    /// A PNG file of one colour
    pub(in crate::views::sheets) fn png(
        (width, height): (u32, u32),
        colour: ColorType,
        pixel: &[u8],
        per_metre: Option<u32>,
    ) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = Encoder::new(&mut file, width, height);
        encoder.set_color(colour);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_pixel_dims(per_metre.map(|n| PixelDimensions {
            xppu: n,
            yppu: n,
            unit: Unit::Meter,
        }));
        let mut writer = encoder.write_header().unwrap();
        let pixels = pixel.repeat((width * height) as usize);
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        file
    }

    #[test]
    fn every_kind_of_png_becomes_colours_at_its_own_resolution() {
        let kinds: [(ColorType, &[u8]); 4] = [
            (ColorType::Rgba, &[90, 90, 90, 255]),
            (ColorType::Rgb, &[90, 90, 90]),
            (ColorType::Grayscale, &[90]),
            (ColorType::GrayscaleAlpha, &[90, 255]),
        ];
        for (kind, pixel) in kinds {
            let bitmap = decode(&png((3, 2), kind, pixel, Some(1000)), PIXELS_MAX).unwrap();
            assert_eq!(bitmap.size, (3e6, 2e6));
            let rgba = bitmap.picture.at_scale(1.0).rgba();
            assert_eq!(rgba.data()[..4], [90, 90, 90, 255], "{kind:?}");
        }
        let without = decode(
            &png((300, 150), ColorType::Grayscale, &[0], None),
            PIXELS_MAX,
        )
        .unwrap();
        assert!((without.size.0 - 25.4e6).abs() < 1.0, "{:?}", without.size);
    }

    #[test]
    fn a_picture_that_is_too_large_or_broken_says_why() {
        let long = png(
            (u32::from(PICTURE_SIDE_MAX) + 1, 1),
            ColorType::Grayscale,
            &[0],
            None,
        );
        assert_eq!(
            decode(&long, PIXELS_MAX).unwrap_err(),
            "8193 by 1 pixels are too many"
        );
        let small = png((3, 2), ColorType::Grayscale, &[0], None);
        assert!(decode(&small, 5).is_err());
        let mut file = png((8000, 1), ColorType::Grayscale, &[0], None);
        file.truncate(file.len() / 2);
        assert!(decode(&file, PIXELS_MAX).is_err());
        assert!(decode(b"no picture", PIXELS_MAX).is_err());
    }
}
