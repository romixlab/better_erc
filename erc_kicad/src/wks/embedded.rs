//! A drawing sheet embedded in a schematic: base64 of a zstd frame, with a checksum of what it decodes to.

use super::SHEET_BYTES_MAX;
use crate::sexpr::Sexp;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ruzstd::decoding::StreamingDecoder;
use std::io::Read;

/// The seed KiCad hashes embedded files with
const SEED: u64 = 0xABBA_2345;
/// The digits of the checksum KiCad 9 and 10 write
const CHECKSUM_DIGITS: usize = 32;

/// A worksheet among the `embedded_files` of a schematic, not decoded yet
#[derive(Clone, Debug, Default)]
pub(crate) struct EmbeddedSheet {
    pub name: String,
    /// Base64, its line breaks left out
    data: String,
    checksum: String,
}

impl EmbeddedSheet {
    /// The worksheets of an `(embedded_files ...)`
    pub fn all(files: &Sexp) -> Vec<EmbeddedSheet> {
        let sheets = files.children("file");
        let sheets = sheets.filter(|f| f.value("type") == Some("worksheet"));
        sheets
            .map(|file| EmbeddedSheet {
                name: file.value("name").unwrap_or_default().to_owned(),
                data: file.child("data").map(base64_text).unwrap_or_default(),
                checksum: file.value("checksum").unwrap_or_default().to_owned(),
            })
            .collect()
    }

    /// The file itself, or why it cannot be had
    pub fn decode(&self) -> Result<Vec<u8>, String> {
        // More base64 than the largest file could need even without compression
        if self.data.len() / 4 * 3 > SHEET_BYTES_MAX {
            return Err(too_large());
        }
        let packed = STANDARD
            .decode(&self.data)
            .map_err(|e| format!("its base64 is damaged: {e}"))?;
        let damaged = |e: &dyn std::fmt::Display| format!("its compressed data is damaged: {e}");
        let window_max = SHEET_BYTES_MAX as u64;
        let frame = StreamingDecoder::new_with_max_window_size(packed.as_slice(), window_max)
            .map_err(|e| damaged(&e))?;
        let mut file = Vec::new();
        frame
            .take(SHEET_BYTES_MAX as u64 + 1)
            .read_to_end(&mut file)
            .map_err(|e| damaged(&e))?;
        if file.len() > SHEET_BYTES_MAX {
            return Err(too_large());
        }
        // Another number of digits is the hash of another KiCad, which is not known here
        let is_known = self.checksum.len() == CHECKSUM_DIGITS;
        if is_known && !self.checksum.eq_ignore_ascii_case(&checksum(&file)) {
            return Err("its checksum does not match its contents".to_owned());
        }
        Ok(file)
    }
}

fn too_large() -> String {
    format!("it is larger than {} MB", SHEET_BYTES_MAX >> 20)
}

/// The text of a `(data |...|)` without its bars and line breaks
pub(super) fn base64_text(data: &Sexp) -> String {
    let pieces = data.args().iter().filter_map(Sexp::text);
    let chars = pieces.flat_map(str::chars);
    chars
        .filter(|c| *c != '|' && !c.is_ascii_whitespace())
        .collect()
}

/// KiCad's checksum of an embedded file: MurmurHash3 (128 bits, for x64). KiCad adds the end of a file padded to four
/// bytes and counts the padding; an end that fills a whole block that way it counts, but does not hash.
fn checksum(file: &[u8]) -> String {
    let (blocks, rest) = file.as_chunks::<16>();
    let mut hash = Murmur::default();
    for block in blocks {
        hash.block(block);
    }
    let mut end = [0; 16];
    end[..rest.len()].copy_from_slice(rest);
    let padded = rest.len().next_multiple_of(4);
    if (1..16).contains(&padded) {
        hash.end(&end);
    }
    let (high, low) = hash.finish(file.len().next_multiple_of(4) as u64);
    format!("{high:016X}{low:016X}")
}

/// MurmurHash3_x64_128
struct Murmur(u64, u64);

impl Default for Murmur {
    fn default() -> Murmur {
        Murmur(SEED, SEED)
    }
}

const C1: u64 = 0x87C3_7B91_1142_53D5;
const C2: u64 = 0x4CF5_AD43_2745_937F;

fn halves(block: &[u8; 16]) -> (u64, u64) {
    let all = u128::from_le_bytes(*block);
    (all as u64, (all >> 64) as u64)
}

impl Murmur {
    fn end(&mut self, block: &[u8; 16]) {
        let (first, second) = halves(block);
        self.1 ^= second.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        self.0 ^= first.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    }

    fn block(&mut self, block: &[u8; 16]) {
        let (first, second) = halves(block);
        self.0 ^= first.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
        let mixed = self.0.rotate_left(27).wrapping_add(self.1);
        self.0 = mixed.wrapping_mul(5).wrapping_add(0x52DC_E729);
        self.1 ^= second.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        let mixed = self.1.rotate_left(31).wrapping_add(self.0);
        self.1 = mixed.wrapping_mul(5).wrapping_add(0x3849_5AB5);
    }

    fn finish(self, bytes: u64) -> (u64, u64) {
        let mix = |mut k: u64| {
            k = (k ^ (k >> 33)).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
            k = (k ^ (k >> 33)).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
            k ^ (k >> 33)
        };
        let (a, b) = (self.0 ^ bytes, self.1 ^ bytes);
        let a = a.wrapping_add(b);
        let b = b.wrapping_add(a);
        let (a, b) = (mix(a), mix(b));
        let a = a.wrapping_add(b);
        (a, b.wrapping_add(a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sexpr;
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};

    fn embedded(file: &[u8], checksum: &str) -> EmbeddedSheet {
        let packed = compress_to_vec(file, CompressionLevel::Fastest);
        let data = STANDARD.encode(packed);
        let (a, b) = data.split_at(data.len() / 2);
        let text = format!(
            "(embedded_files (file (name \"a.kicad_wks\") (type worksheet) (data |{a}\n{b}|) (checksum \"{checksum}\"))
              (file (name \"a.ttf\") (type font) (data |x|)))"
        );
        let parsed = sexpr::parse(&text).unwrap();
        let mut all = EmbeddedSheet::all(&parsed[0]);
        assert_eq!(all.len(), 1, "a font is no worksheet");
        all.remove(0)
    }

    #[test]
    fn an_embedded_sheet_is_decoded_and_checked() {
        let file = b"(kicad_wks (version 20231118))";
        let sheet = embedded(file, &checksum(file));
        assert_eq!(sheet.name, "a.kicad_wks");
        assert_eq!(sheet.decode().unwrap(), file);
        let wrong = embedded(file, &"0".repeat(32)).decode().unwrap_err();
        assert!(wrong.contains("checksum"), "{wrong}");
        let mut cut = embedded(file, "");
        cut.data.truncate(12);
        assert!(cut.decode().is_err());
    }

    #[test]
    fn a_small_text_that_decodes_to_a_huge_one_is_refused() {
        let bomb = vec![b' '; SHEET_BYTES_MAX + 1];
        let why = embedded(&bomb, "").decode().unwrap_err();
        assert!(why.contains("larger than 16 MB"), "{why}");
    }
}
