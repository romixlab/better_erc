//! A file of a newer version than this one. `newer.circuit` was written once by a changed copy of this crate, as version
//! 9.0.0: its resistors have a field `noise` more, and one object is of a kind `Memristor` that is not here.

use circuit_model::{Body, text};
use circuit_tape::{Error, create, open, update};

const FILE: &[u8] = include_bytes!("../data/newer.circuit");

#[test]
fn it_opens_and_names_what_is_unknown() {
    let o = open(FILE).unwrap();
    assert_eq!(o.losses, Vec::<String>::new());
    let c = &o.library.circuits[0];
    let r1 = c.objects.iter().find(|o| o.name == "R1").unwrap();
    assert!(
        matches!(&r1.body, Body::Resistor(r) if r.ohms.as_ref().unwrap().limits.typ == Some(1000.0))
    );
    assert!(
        r1.unread.as_ref().unwrap().shown.contains("noise"),
        "{r1:?}"
    );
    let x1 = c
        .objects
        .iter()
        .find(|o| matches!(o.body, Body::Unknown { .. }))
        .unwrap();
    assert_eq!(x1.body.word(), "Memristor");
    assert!(
        x1.unread.as_ref().unwrap().shown.contains("charge"),
        "{x1:?}"
    );
    // A resistor that does not use the new field is whole
    assert!(
        c.objects
            .iter()
            .find(|o| o.name == "R2")
            .unwrap()
            .unread
            .is_none()
    );

    let shown = text::write(&o.library);
    assert!(
        shown.contains("noise") && shown.contains("Memristor"),
        "{shown}"
    );
    assert!(
        text::read(&shown).is_err(),
        "text with unread fields would lose them in a file"
    );
}

#[test]
fn everything_else_can_be_edited_and_the_unknown_stays() {
    let mut l = open(FILE).unwrap().library;
    assert!(
        update(FILE, &l).unwrap() == FILE,
        "no change, but other bytes"
    );
    let r2 = l.circuits[0]
        .objects
        .iter_mut()
        .find(|o| o.name == "R2")
        .unwrap();
    r2.doc = "p. 3".into();
    let file = update(FILE, &l).unwrap();
    let o = open(&file).unwrap();
    assert_eq!((o.edit, o.losses.len()), (1, 0));
    assert!(
        o.library == l,
        "the unread objects came through as they were"
    );
}

#[test]
fn an_unread_object_can_go_but_not_change() {
    let before = open(FILE).unwrap().library;
    for name in ["R1", "X1"] {
        let mut l = before.clone();
        l.circuits[0]
            .objects
            .iter_mut()
            .find(|o| o.name == name)
            .unwrap()
            .doc = "p. 3".into();
        assert!(
            matches!(update(FILE, &l), Err(Error::Newer { .. })),
            "{name} was changed"
        );
        l.circuits[0].objects.retain(|o| o.name != name);
        assert!(
            open(&update(FILE, &l).unwrap()).unwrap().library == l,
            "{name} was not deleted"
        );
    }
    assert!(
        matches!(create(&before), Err(Error::Newer { .. })),
        "a new file would describe the types of this version"
    );
}
