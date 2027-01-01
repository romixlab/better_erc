//! The `.Z` files of the Unix tool `compress`, which ODB++ allows for its larger files: LZW with codes of 9 to 16 bits.
//! No crate of the workspace reads them, and the format is small.
//!
//! The codes are packed from the lowest bit up, in groups of eight. When the codes get longer, and after the table was
//! cleared, the rest of the group is left out.

use std::fmt;

/// The first two bytes of a file
const MAGIC: [u8; 2] = [0x1f, 0x9d];
/// The magic and the flags
const HEADER_BYTES: usize = 3;
/// The bits of the flags that say how long a code may get
const LONGEST: u8 = 0x1f;
/// The flag of a table that may be cleared
const CLEARABLE: u8 = 0x80;
/// The code that clears the table
const CLEAR: usize = 256;
/// The bits of the first codes, and the most a code may have
const BITS_MIN: u32 = 9;
const BITS_MAX: u32 = 16;
/// The codes of a group
const GROUP_CODES: usize = 8;

/// Why a `.Z` file is not read
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LzwError {
    /// Its first bytes are not those of `compress`
    NotCompressed,
    /// Codes of this many bits
    Bits(u32),
    /// A code that stands for nothing yet
    Code(usize),
    /// Larger than this many bytes once unpacked
    TooLarge(usize),
}

impl fmt::Display for LzwError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LzwError::NotCompressed => write!(f, "no file of `compress`"),
            LzwError::Bits(bits) => write!(f, "codes of {bits} bits, which `compress` never has"),
            LzwError::Code(code) => write!(f, "code {code} stands for nothing yet"),
            LzwError::TooLarge(max) => write!(f, "it unpacks to more than {} MB", max >> 20),
        }
    }
}

impl std::error::Error for LzwError {}

/// The codes of a file, one after another
struct Codes<'b> {
    bytes: &'b [u8],
    /// The bits read since the codes got their length
    bit: usize,
    /// The length of a code
    bits: u32,
}

impl Codes<'_> {
    /// The next code; `None` at the end
    fn next(&mut self) -> Option<usize> {
        let first = self.bit / 8;
        let end = (self.bit + self.bits as usize).div_ceil(8);
        let of = self.bytes.get(first..end)?;
        let joined = of
            .iter()
            .rev()
            .fold(0_u32, |all, byte| (all << 8) | u32::from(*byte));
        let code = (joined >> (self.bit % 8)) & ((1 << self.bits) - 1);
        self.bit += self.bits as usize;
        Some(code as usize)
    }

    /// Goes on with codes of `bits` bits after the group
    fn resize(&mut self, bits: u32) {
        let group = self.bits as usize;
        let read = self.bit.div_ceil(group * GROUP_CODES) * group;
        self.bytes = self.bytes.get(read..).unwrap_or_default();
        self.bit = 0;
        self.bits = bits;
    }
}

/// The file unpacked, when that is no larger than `bytes_max`
pub(super) fn unpack(file: &[u8], bytes_max: usize) -> Result<Vec<u8>, LzwError> {
    if !file.starts_with(&MAGIC) || file.len() < HEADER_BYTES {
        return Err(LzwError::NotCompressed);
    }
    let flags = file[2];
    let longest = u32::from(flags & LONGEST);
    if !(BITS_MIN..=BITS_MAX).contains(&longest) {
        return Err(LzwError::Bits(longest));
    }
    let is_clearable = flags & CLEARABLE != 0;
    let first_free = if is_clearable { CLEAR + 1 } else { CLEAR };
    let codes_max = 1_usize << longest;
    let mut codes = Codes {
        bytes: &file[HEADER_BYTES..],
        bit: 0,
        bits: BITS_MIN,
    };
    // Each code from 256 up: the code it goes on from, and the byte it adds
    let mut table: Vec<(u16, u8)> = vec![(0, 0); codes_max];
    let mut free = first_free;
    let mut last: Option<(usize, u8)> = None;
    let mut out = Vec::new();
    loop {
        if free >= 1 << codes.bits && codes.bits < longest {
            codes.resize(codes.bits + 1);
        }
        let Some(code) = codes.next() else {
            return Ok(out);
        };
        let Some((before, before_first)) = last else {
            let byte = u8::try_from(code).ok().ok_or(LzwError::Code(code))?;
            push(&mut out, byte, bytes_max)?;
            last = Some((code, byte));
            continue;
        };
        if code == CLEAR && is_clearable {
            // The next code fills this place, which nothing may refer to
            free = CLEAR;
            codes.resize(BITS_MIN);
            continue;
        }
        if code > free || (code == free && free >= codes_max) {
            return Err(LzwError::Code(code));
        }
        let start = out.len();
        let mut at = code;
        if code == free {
            push(&mut out, before_first, bytes_max)?;
            at = before;
        }
        while at >= CLEAR {
            let (to, byte) = table[at];
            push(&mut out, byte, bytes_max)?;
            at = usize::from(to);
        }
        // Below 256 a code is the byte itself
        let first = at as u8;
        push(&mut out, first, bytes_max)?;
        out[start..].reverse();
        if free < codes_max {
            table[free] = (before as u16, first);
            free += 1;
        }
        last = Some((code, first));
    }
}

fn push(out: &mut Vec<u8>, byte: u8, bytes_max: usize) -> Result<(), LzwError> {
    if out.len() >= bytes_max {
        return Err(LzwError::TooLarge(bytes_max));
    }
    out.push(byte);
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A file as `compress` writes it with codes of `longest` bits at most; the table is never cleared
    pub(in crate::odb) fn pack(text: &[u8], longest: u32) -> Vec<u8> {
        let mut out = vec![MAGIC[0], MAGIC[1], CLEARABLE | longest as u8];
        let mut run: Vec<usize> = Vec::new();
        let mut bits = BITS_MIN;
        let flush = |run: &mut Vec<usize>, bits: u32, whole: bool, out: &mut Vec<u8>| {
            let mut bytes = vec![0_u8; bits as usize];
            for group in run.chunks(GROUP_CODES) {
                bytes.fill(0);
                for (i, code) in group.iter().enumerate() {
                    for b in 0..bits as usize {
                        let at = i * bits as usize + b;
                        bytes[at / 8] |= (((code >> b) & 1) as u8) << (at % 8);
                    }
                }
                let used = match whole {
                    true => bits as usize,
                    false => (group.len() * bits as usize).div_ceil(8),
                };
                out.extend(&bytes[..used]);
            }
            run.clear();
        };
        let mut table: BTreeMap<(usize, u8), usize> = BTreeMap::new();
        let mut free = CLEAR + 1;
        let mut code = usize::from(text[0]);
        for byte in &text[1..] {
            if let Some(longer) = table.get(&(code, *byte)) {
                code = *longer;
                continue;
            }
            run.push(code);
            if free > (1 << bits) - 1 && bits < longest {
                flush(&mut run, bits, true, &mut out);
                bits += 1;
            }
            if free < 1 << longest {
                table.insert((code, *byte), free);
                free += 1;
            }
            code = usize::from(*byte);
        }
        run.push(code);
        flush(&mut run, bits, false, &mut out);
        out
    }

    fn sample(len: usize) -> Vec<u8> {
        (0..len)
            .map(|i| b"L 1.5 -2.25 0 P\n"[(i * i / 7 + i) % 16])
            .collect()
    }

    /// `gzip -d` unpacks these bytes the same
    #[test]
    fn a_known_file() {
        let file = [0x1f, 0x9d, 0x90, 0x61, 0xc4, 0x04, 0x1c, 0x28, 0x50, 0x0c];
        assert_eq!(unpack(&file, 100).unwrap(), b"ababababab");
    }

    #[test]
    fn files_of_every_length_of_code() {
        for longest in [10, 12, 16] {
            for len in [1, 2, 300, 5_000, 200_000] {
                let text = sample(len);
                let file = pack(&text, longest);
                assert_eq!(
                    unpack(&file, len).as_deref(),
                    Ok(&text[..]),
                    "{longest} {len}"
                );
            }
        }
    }

    // A few hundred bytes can stand for hundreds of MB
    #[test]
    fn the_limit_counts_what_comes_out() {
        let file = pack(&[b'0'; 100_000], 16);
        assert!(file.len() < 1_000);
        assert_eq!(unpack(&file, 99_999), Err(LzwError::TooLarge(99_999)));
    }

    #[test]
    fn broken_files() {
        assert_eq!(unpack(b"", 10), Err(LzwError::NotCompressed));
        assert_eq!(unpack(&[0x1f, 0x9d], 10), Err(LzwError::NotCompressed));
        assert_eq!(unpack(&[0x1f, 0x9d, 0x88], 10), Err(LzwError::Bits(8)));
        assert_eq!(
            unpack(&[0x1f, 0x9d, 0x90, 0xff, 0xff], 10),
            Err(LzwError::Code(511))
        );
        let file = pack(&sample(4_000), 12);
        for i in 3..file.len() {
            let mut broken = file.clone();
            broken[i] ^= 0x55;
            let _ = unpack(&broken, 100_000);
            let _ = unpack(&file[..i], 100_000);
        }
    }
}
