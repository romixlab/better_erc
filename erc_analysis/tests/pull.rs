//! Switched pull-ups on their test schematics: pull-ups fed from a controller's pin (`io-8_switched_pull`) and from
//! a P-MOSFET's drain (`io-8_fet_switched_pull`), and the look-alikes that are not pulls: a
//! low-side switch, and one pin driving two gates through series resistors. Then the permanent internal pulls that the
//! built-in part files give, a test for each kind of pin.

use erc_analysis::feed::Feeds;
use erc_analysis::pins::Pins;
use erc_analysis::pull::{Pulls, pulls};
use erc_analysis::{PartClasses, Power, Values};
use erc_model::part_data::{McuPins, PullSide};
use erc_model::{Board, DirFiles, ImportOptions};
use erc_parts::db::{BoardParts, ProjectParts};
use std::fmt::Write as _;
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

/// The pull inside a part at a pin: its side, and the lowest and highest resistance where the datasheet states them
type Inside = Option<(PullSide, Option<f64>, Option<f64>)>;

/// The internal pull of each of `pins` on U1, whose symbol is named `symbol` and whose Value is `value`
fn inside(symbol: &str, value: &str, pins: &[&str]) -> Vec<Inside> {
    let (mut own, mut nets) = (String::new(), String::new());
    for (i, pin) in pins.iter().enumerate() {
        let n = i + 1;
        write!(own, r#"(pin (num "{n}") (name "{pin}") (type "passive"))"#).unwrap();
        write!(
            nets,
            r#"(net (code "{n}") (name "/N{n}") (node (ref "U1") (pin "{n}") (pintype "passive")))"#
        )
        .unwrap();
    }
    let text = format!(
        r#"(export (version "E") (design (source "t.kicad_sch") (tool "Eeschema 8.0.9"))
        (components (comp (ref "U1") (value "{value}") (libsource (lib "T") (part "{symbol}") (description ""))
        (sheetpath (names "/") (tstamps "/")) (tstamps "1")))
        (libparts (libpart (lib "T") (part "{symbol}") (description "") (pins {own}))) (nets {nets}))"#
    );
    let board = erc_kicad::netlist::read(&text, "t.net").unwrap().0;
    let view = board.view(None);
    let classes = PartClasses::of(&board);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let data = BoardParts::of(view, &ProjectParts::new()).entries;
    let model = Pins::of(view, &classes, &power, &data, &McuPins::default());
    let part = board.part_by_designator("U1").unwrap();
    let own = board.part(part).pins.iter();
    own.map(|pin| {
        let pull = &model.get(*pin)?.pull.as_ref()?.value;
        let ohms = pull.ohms.as_ref();
        Some((
            pull.side,
            ohms.and_then(|o| o.min),
            ohms.and_then(|o| o.max),
        ))
    })
    .collect()
}

/// The sides alone
fn sides(part: &str, pins: &[&str]) -> Vec<Option<PullSide>> {
    let found = inside(part, part, pins);
    found
        .into_iter()
        .map(|p| p.map(|(side, ..)| side))
        .collect()
}

const UP: Option<PullSide> = Some(PullSide::Up);
const DOWN: Option<PullSide> = Some(PullSide::Down);

#[test]
fn nrst_of_the_stm32g0_is_pulled_up() {
    // DS13560 table 60 and DS13564 table 60: 25 to 55 kΩ
    let pull = Some((PullSide::Up, Some(25e3), Some(55e3)));
    for part in ["STM32G0B1CETx", "STM32G0C1CETx"] {
        assert_eq!(
            inside(part, part, &["PF2-NRST", "NRST", "PA0"]),
            [pull, pull, None],
            "{part}"
        );
    }
    let by_symbol = inside("STM32G0C1CETx", "MCU", &["PF2-NRST"]);
    assert_eq!(by_symbol, [pull], "a Value that is no part number");
}

#[test]
fn nrst_of_the_stm32h7_is_pulled_up() {
    for part in [
        "STM32H742VITx",
        "STM32H743VITx",
        "STM32H753VITx",
        "STM32H723VGTx",
        "STM32H725RGVx",
        "STM32H730VBTx",
        "STM32H733VGTx",
        "STM32H735RGVx",
    ] {
        assert_eq!(sides(part, &["NRST", "PA0"]), [UP, None], "{part}");
    }
}

#[test]
fn the_port_power_pins_of_the_usb2514_are_pulled_down() {
    let pins = [
        "PRTPWR1/BC_EN1",
        "PRTPWR2/BC_EN2",
        "PRTPWR3/BC_EN3",
        "PRTPWR4/BC_EN4",
        "PRTPWR1",
        "RBIAS",
    ];
    for part in ["USB2514", "USB2514B_Bi", "USB2514B-I/M2"] {
        assert_eq!(
            sides(part, &pins),
            [DOWN, DOWN, DOWN, DOWN, DOWN, None],
            "{part}"
        );
    }
}

#[test]
fn the_over_current_pins_of_the_usb251x_are_pulled_up() {
    let pins = ["OCS_N1", "OCS_N2", "RBIAS"];
    for part in [
        "USB2512", "USB2512B", "USB2513", "USB2513B", "USB2514", "USB2514B",
    ] {
        assert_eq!(sides(part, &pins), [UP, UP, None], "{part}");
    }
    for part in ["USB2513", "USB2513B", "USB2514", "USB2514B"] {
        assert_eq!(sides(part, &["OCS_N3"]), [UP], "{part}");
    }
    for part in ["USB2514", "USB2514B"] {
        assert_eq!(sides(part, &["OCS_N4"]), [UP], "{part}");
    }
}

#[test]
fn id_of_the_usb3315_is_pulled_up() {
    let found = sides("USB3315C-CP-TR", &["ID", "VDD3.3", "DIR"]);
    assert_eq!(found, [UP, None, None]);
}

#[test]
fn global_en_of_the_compute_module_4_is_pulled_up() {
    for part in ["Raspberry_Pi_CM4", "CM4104032"] {
        assert_eq!(sides(part, &["GLOBAL_EN", "GPIO2"]), [UP, None], "{part}");
    }
}

#[test]
fn eeprom_nwp_of_the_compute_module_4_is_pulled_up() {
    for part in ["Raspberry_Pi_CM4", "CM4104032"] {
        assert_eq!(sides(part, &["EEPROM_nWP", "GPIO2"]), [UP, None], "{part}");
    }
}

#[test]
fn the_ddc_lines_of_the_tpd12s016_are_pulled_up() {
    let pins = [
        "SCL_A", "SCL_B", "SDA_A", "SDA_B", "CT_HPD", "VCCA", "5V_OUT",
    ];
    assert_eq!(
        sides("TPD12S016PW", &pins),
        [UP, UP, UP, UP, None, None, None]
    );
}

#[test]
fn hpd_b_of_the_tpd12s016_is_pulled_down() {
    assert_eq!(
        sides("TPD12S016PW", &["HPD_B", "HPD_A", "GND"]),
        [DOWN, None, None]
    );
}

#[test]
fn the_debug_pins_of_the_rp2350_are_pulled_up() {
    for part in ["RP2350A", "RP2350B"] {
        assert_eq!(
            sides(part, &["SWCLK", "SWDIO", "SWD", "GPIO0"]),
            [UP, UP, UP, None],
            "{part}"
        );
    }
}
