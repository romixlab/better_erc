//! Switched pull-ups on their test schematics: pull-ups fed from a controller's pin (`io-8_switched_pull`) and from
//! a P-MOSFET's drain (`io-8_fet_switched_pull`), and the look-alikes that are not pulls: a
//! low-side switch, and one pin driving two gates through series resistors.

use erc_analysis::feed::Feeds;
use erc_analysis::pull::{Pulls, pulls};
use erc_analysis::{PartClasses, Power, Values};
use erc_model::{Board, DirFiles, ImportOptions};
use std::path::Path;

fn board(file: &str) -> Board {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let imported =
        erc_kicad::project::read(&DirFiles(dir), file, &ImportOptions::default()).unwrap();
    imported.design.boards.into_iter().next().unwrap()
}

/// The pulls of each named net, as (rail pull-ups, switched pull-ups) designators
fn of(b: &Board, nets: &[&str]) -> Vec<(Vec<String>, Vec<String>)> {
    let classes = PartClasses::of(b);
    let view = b.view(None);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let feeds = Feeds::of(view, &classes, &values, &power);
    let names = |p: &[erc_analysis::pull::Pull]| {
        p.iter()
            .map(|p| b.part(p.part).designator.clone())
            .collect::<Vec<_>>()
    };
    nets.iter()
        .map(|n| {
            let net = b.net_by_name(n).unwrap();
            let p: Pulls = pulls(view, &classes, &values, &power, &feeds, net);
            (names(&p.up), names(&p.switched))
        })
        .collect()
}

#[test]
fn controller_switched() {
    let b = board("io-8_switched_pull.kicad_sch");
    let none = (vec![], vec![]);
    assert_eq!(
        of(&b, &["/DRDY_A", "/DRDY_B", "/DRDY_C", "/PU_EN", "/ONE_EN"]),
        [
            (vec![], vec!["R1".to_owned()]),
            (vec![], vec!["R2".to_owned()]),
            none.clone(),
            none.clone(),
            none,
        ],
        "PU_EN feeds two lines and switches their pull-ups; ONE_EN feeds one resistor, a series part, and nothing \
         pulls the feeding pin itself"
    );
}

#[test]
fn transistor_switched() {
    let b = board("io-8_fet_switched_pull.kicad_sch");
    assert_eq!(
        of(&b, &["/DRDY_A", "/DRDY_B", "/GATE_S", "/GATE_T"]),
        [
            (vec![], vec!["R1".to_owned()]),
            (vec![], vec![]),
            (vec![], vec![]),
            (vec![], vec![]),
        ],
        "Q1 switches R1 onto +3V3; Q2 switches R2 only to a ground; R3 and R4 drive gates from one pin, no pulls"
    );
}
