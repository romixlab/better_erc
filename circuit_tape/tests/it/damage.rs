//! A damaged file gives an error or names what is lost.

use crate::{CHIPS, library};
use circuit_tape::{Error, create, open, update};

/// The smallest generator that is the same everywhere.
fn random(state: &mut u64) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 16) as usize
}

/// Either an error, or all the circuits, or a named loss.
fn honest(bytes: &[u8], whole: &circuit_model::Library, what: &str) {
    if let Ok(o) = open(bytes) {
        assert!(
            o.library == *whole || !o.losses.is_empty(),
            "{what}: a loss without a word"
        );
        // What is left can still be shown
        let _ = circuit_model::text::write(&o.library);
        if !o.losses.is_empty() {
            assert!(
                matches!(update(bytes, whole), Err(Error::Damaged(_))),
                "{what}: a damaged file was changed"
            );
        }
    }
}

#[test]
fn a_cut_file_is_an_error_or_a_named_loss() {
    let l = library(CHIPS);
    let file = create(&l).unwrap();
    for len in (0..file.len()).step_by(97) {
        honest(&file[..len], &l, &format!("cut at {len}"));
    }
}

#[test]
fn changed_bytes_are_an_error_or_a_named_loss() {
    let l = library(CHIPS);
    let file = create(&l).unwrap();
    let mut s = 0x9e37_79b9_7f4a_7c15;
    for round in 0..1500 {
        let mut bad = file.clone();
        for _ in 0..1 + random(&mut s) % 3 {
            let at = random(&mut s) % bad.len();
            match random(&mut s) % 3 {
                0 => bad[at] ^= 1 << (random(&mut s) % 8),
                1 => bad[at] = random(&mut s) as u8,
                _ => {
                    let end = (at + random(&mut s) % 600).min(bad.len());
                    bad[at..end].fill(0);
                }
            }
        }
        honest(&bad, &l, &format!("round {round}"));
    }
}

#[test]
fn something_else_is_no_circuit_file() {
    for bytes in [&b""[..], b"[[part]]\nname = \"X\"\n", &[0; 5000]] {
        assert!(open(bytes).is_err());
    }
}
