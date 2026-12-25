use crate::{CHIPS, EVERYTHING, library};
use circuit_model::text::write;
use circuit_tape::{create, open};

#[test]
fn text_to_file_to_text_is_unchanged() {
    for text in [CHIPS, EVERYTHING] {
        let before = library(text);
        let file = create(&before).unwrap();
        let after = open(&file).unwrap();
        assert_eq!(
            (after.losses.len(), after.notes.len(), after.edit),
            (0, 0, 0),
            "{after:?}"
        );
        assert!(after.library == before, "the objects differ");
        assert!(write(&after.library) == text, "the text differs");
    }
}

#[test]
fn the_same_library_gives_the_same_bytes() {
    let l = library(CHIPS);
    assert!(create(&l).unwrap() == create(&l).unwrap());
}

#[test]
fn an_empty_library_is_no_file() {
    assert!(create(&circuit_model::Library::default()).is_err());
}
