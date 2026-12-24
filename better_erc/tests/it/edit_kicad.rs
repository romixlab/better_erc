//! The operations on a KiCad sheet file, on a copy.

use better_erc::edit::{Document, KicadSheet, Operation, Refusal};

#[test]
fn an_operation_that_is_not_supported_is_refused_with_its_name() {
    let mut sheet = KicadSheet::new("a.kicad_sch");
    let refused = sheet.apply(&Operation::Remove(Vec::new()));
    assert!(matches!(
        refused,
        Err(Refusal::Unsupported("deleting items"))
    ));
}
