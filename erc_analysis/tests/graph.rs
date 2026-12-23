//! Which pins count on a net of a board that joins several (NET-13)

use erc_analysis::graph::{net_degree, net_parts, net_pins, net_pins_with_mated};
use erc_model::{Board, DirFiles, ImportOptions, PinId};
use std::path::Path;

fn board(file: &str) -> Board {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let imported =
        erc_kicad::project::read(&DirFiles(dir), file, &ImportOptions::default()).unwrap();
    imported.design.boards.into_iter().next().unwrap()
}

#[test]
fn a_mated_contact_is_a_wire() {
    let mut b = board("io-8_switched_pull.kicad_sch");
    let net = b.net_by_name("/DRDY_A").unwrap();
    let all: Vec<PinId> = net_pins(&b, net).collect();
    let r1 = b.part_by_designator("R1").unwrap();
    let contact = all.iter().copied().find(|p| b.pin(*p).part == r1);
    let contact = contact.expect("R1 is on /DRDY_A");
    b.mated.insert(contact);

    let others: Vec<PinId> = all.iter().copied().filter(|p| *p != contact).collect();
    assert_eq!(net_pins(&b, net).collect::<Vec<_>>(), others);
    assert_eq!(net_degree(&b, net), all.len() - 1);
    assert!(!net_parts(&b, &[net]).contains(&r1));
    assert_eq!(net_pins_with_mated(&b, net).collect::<Vec<_>>(), all);
}
