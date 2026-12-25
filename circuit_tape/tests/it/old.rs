//! A file written before a field was added. `everything_0_1_0.circuit` was written by version 0.1.0 of the records from
//! `everything_0_1_0.toml`, before `series_ohms` was added to capacitors and inductors.

use crate::library;
use circuit_model::{Body, Limits};
use circuit_tape::{open, update};

const FILE: &[u8] = include_bytes!("../data/everything_0_1_0.circuit");
const TEXT: &str = include_str!("../data/everything_0_1_0.toml");

#[test]
fn a_file_from_before_a_field_was_added_opens_whole() {
    let o = open(FILE).unwrap();
    assert_eq!((o.losses.len(), o.notes.len()), (0, 0), "{o:?}");
    assert!(o.library == library(TEXT));
}

#[test]
fn it_takes_the_new_field_with_the_next_edit() {
    let mut l = open(FILE).unwrap().library;
    let c = l.circuits[1]
        .objects
        .iter_mut()
        .find_map(|o| match &mut o.body {
            Body::Capacitor(c) => Some(c),
            _ => None,
        });
    let c = c.unwrap();
    assert_eq!(c.series_ohms, None);
    c.series_ohms = Some(
        Limits {
            max: Some(0.01),
            ..Limits::default()
        }
        .into(),
    );
    let file = update(FILE, &l).unwrap();
    let o = open(&file).unwrap();
    assert_eq!((o.losses.len(), o.notes.len(), o.edit), (0, 0, 1));
    assert!(o.library == l);
}
