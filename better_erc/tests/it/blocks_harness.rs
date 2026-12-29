//! The harnesses of the block diagram (VIEW-61): one name on both sides of a part that passes a signal on, pairs,
//! control signals, directions, levels and board links.

use crate::drawn::*;
use crate::workspace::{HOST, fixture, loaded, sources, unwatched};
use better_erc::analysis::buses::InterfaceKind;
use better_erc::blocks::Blocks;
use better_erc::workspace::query::{
    BlockDiagram, BlockOptions, Harness, HarnessFlow, HarnessKind, HarnessLine, Level,
};
use better_erc::workspace::{OpenSpec, Scope};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const UART: HarnessKind = HarnessKind::Interface(InterfaceKind::Uart);
const SPI: HarnessKind = HarnessKind::Interface(InterfaceKind::Spi);
const USB: HarnessKind = HarnessKind::Interface(InterfaceKind::Usb);

fn at(level: Level) -> BlockOptions {
    BlockOptions {
        level,
        ..BlockOptions::default()
    }
}

/// The diagram of a test schematic that is one file, with a block for each part
fn by_parts(name: &str) -> BlockDiagram {
    diagram(&sources().join(format!("{name}.kicad_sch")), Level::Parts)
}

fn diagram(path: &Path, level: Level) -> BlockDiagram {
    let blocks = Blocks::open(path, None).unwrap();
    blocks.report(&at(level)).diagram
}

/// The reference of a block's main part
fn main<'a>(diagram: &'a BlockDiagram, harness: &'a Harness) -> [&'a str; 2] {
    [&harness.a, &harness.b].map(|id| {
        let block = diagram.block(id).unwrap();
        block.main.as_ref().map_or("", |main| main.name.as_str())
    })
}

/// The harness between two parts that has the net with this label, with its line; the first part is at `a`
fn line<'a>(
    diagram: &'a BlockDiagram,
    [from, to]: [&str; 2],
    label: &str,
) -> (&'a Harness, &'a HarnessLine, HarnessFlow) {
    for harness in &diagram.harnesses {
        let ends = main(diagram, harness);
        let is_turned = ends == [to, from];
        if !is_turned && ends != [from, to] {
            continue;
        }
        let mut lines = harness.lines.iter();
        let Some(line) = lines.find(|l| l.net.name.rsplit('/').next() == Some(label)) else {
            continue;
        };
        let flow = match (is_turned, line.flow) {
            (true, HarnessFlow::AToB) => HarnessFlow::BToA,
            (true, HarnessFlow::BToA) => HarnessFlow::AToB,
            (_, flow) => flow,
        };
        return (harness, line, flow);
    }
    panic!("{from} and {to} have no harness with {label}");
}

fn names(diagram: &BlockDiagram, kind: HarnessKind) -> BTreeSet<&str> {
    let of_kind = diagram.harnesses.iter().filter(|h| h.kind == kind);
    of_kind.map(|h| h.name.as_str()).collect()
}

#[test]
fn an_interface_keeps_its_name_and_direction_through_a_series_resistor() {
    let diagram = by_parts("dbg-11_uart_spi_resistors");
    assert_eq!(names(&diagram, SPI).len(), 1);
    assert_eq!(names(&diagram, UART).len(), 1);
    let runs = [
        (["U1", "R2"], "MOSI", SPI, "MOSI"),
        (["R2", "U3"], "MOSI_F", SPI, "MOSI"),
        (["U1", "U3"], "SCK", SPI, "SCK"),
        (["U3", "U1"], "MISO", SPI, "MISO"),
        // Both ends of this one are passive or both ways: the controller tells the direction
        (["U1", "R1"], "GPS_RX_R", UART, "TX"),
        (["R1", "U2"], "GPS_RX", UART, "TX"),
        (["U2", "U1"], "GPS_TX", UART, "RX"),
    ];
    for (ends, label, kind, signal) in runs {
        let (harness, line, flow) = line(&diagram, ends, label);
        assert_eq!(harness.kind, kind, "{label}");
        assert_eq!(line.signal.as_deref(), Some(signal), "{label}");
        assert_eq!(flow, HarnessFlow::AToB, "{label}");
        assert!(!harness.is_minor, "{label}");
    }
}

#[test]
fn a_bus_is_one_behind_an_isolator_and_a_level_shifter() {
    let diagram = by_parts("i2c-18_isolated_segment");
    assert_eq!(names(&diagram, HarnessKind::I2c).len(), 1);
    for (ends, label) in [
        (["U1", "U2"], "SCL_MCU"),
        (["U2", "U3"], "SCL_ISO"),
        (["U4", "U5"], "SCL_1V8"),
    ] {
        let (_, line, flow) = line(&diagram, ends, label);
        assert_eq!(line.signal.as_deref(), Some("SCL"), "{label}");
        assert_eq!(flow, HarnessFlow::AToB, "{label}");
    }
}

#[test]
fn a_bus_is_one_behind_transistors_and_ferrites() {
    let diagram = by_parts("i2c-18_discrete_translator");
    assert_eq!(names(&diagram, HarnessKind::I2c).len(), 1);
    for (ends, label) in [(["Q3", "U3"], "SCL_1V8"), (["FB1", "J1"], "SCL_CONN")] {
        let (_, line, _) = line(&diagram, ends, label);
        assert_eq!(line.signal.as_deref(), Some("SCL"), "{label}");
    }
}

#[test]
fn a_uart_is_one_behind_a_level_shifter() {
    let diagram = by_parts("lvl-5_one_way_signals");
    let (near, at_controller, _) = line(&diagram, ["U1", "U3"], "USART2_TX");
    let (far, at_device, flow) = line(&diagram, ["U3", "U12"], "GNSS2_RX");
    assert_eq!([near.kind, far.kind], [UART, UART]);
    assert_eq!(near.name, far.name);
    assert_eq!(at_controller.signal, at_device.signal);
    assert_eq!(flow, HarnessFlow::AToB);
}

#[test]
fn a_pair_counts_once_and_keeps_its_name_through_a_choke() {
    let diagram = by_parts("hs-9_choke_on_lanes");
    let (near, line_near, _) = line(&diagram, ["U1", "L2"], "USB_DP_HUB");
    let (far, line_far, _) = line(&diagram, ["L2", "J1"], "USB_DP");
    for harness in [near, far] {
        assert_eq!(harness.kind, USB);
        assert_eq!((harness.lines.len(), harness.count()), (2, 1));
    }
    assert_eq!(near.name, far.name);
    assert_eq!(line_near.signal, line_far.signal);
    assert!(line_near.pair.is_some());
}

#[test]
fn a_pair_of_lvds_is_named_once() {
    let diagram = by_parts("ser-4_lvds_termination");
    let (harness, line, _) = line(&diagram, ["U1", "J1"], "LV1_P");
    assert_eq!((harness.lines.len(), harness.count()), (2, 1));
    assert!(line.pair.is_some());
    assert!(harness.name.contains("LV1"), "{}", harness.name);
    assert!(!harness.name.contains("LV1_P"), "{}", harness.name);
}

#[test]
fn a_control_signal_says_what_it_is_also_through_a_resistor() {
    let diagram = by_parts("io-3_enable_pulls");
    for (ends, label) in [
        (["U1", "U2"], "EN_NO_PULL"),
        (["U1", "R1"], "EN_SERIES_DRV"),
        (["R1", "U3"], "EN_SERIES"),
    ] {
        let (harness, line, flow) = line(&diagram, ends, label);
        assert_eq!(harness.kind, HarnessKind::Signals, "{label}");
        assert_eq!(line.signal.as_deref(), Some("EN"), "{label}");
        assert_eq!(flow, HarnessFlow::AToB, "{label}");
        assert!(!harness.is_minor, "{label}");
    }
}

/// A copy of a test schematic that is one file, with a project file of its own
fn copy(test: &str, name: &str, table: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("blocks-harness-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join(format!("{name}.kicad_sch"));
    std::fs::copy(sources().join(format!("{name}.kicad_sch")), &main).unwrap();
    std::fs::write(main.with_extension("berc.toml"), table).unwrap();
    main
}

#[test]
fn the_control_signals_of_a_block_are_one_harness() {
    let parts = ["U2", "U3", "U4"].map(|p| format!("[blocks.Switches.parts.{p}]\n"));
    let main = copy("control", "io-3_enable_pulls", &parts.concat());
    let diagram = diagram(&main, Level::Functions);
    let switches = diagram.blocks.iter().find(|b| b.title == "Switches");
    let id = &switches.unwrap().id;
    let mut harnesses = diagram.harnesses.iter();
    let control = harnesses.find(|h| (h.a == *id || h.b == *id) && h.kind == HarnessKind::Signals);
    assert_eq!(control.unwrap().name, "3 x EN");
}

#[test]
fn only_a_plain_signal_alone_is_minor() {
    let diagram = by_parts("lvl-5_one_way_signals");
    let minor: Vec<&Harness> = diagram.harnesses.iter().filter(|h| h.is_minor).collect();
    assert!(!minor.is_empty());
    for harness in minor {
        assert_eq!(harness.kind, HarnessKind::Signals);
        assert_eq!(harness.lines.len(), 1);
        assert_eq!(harness.lines[0].signal, None);
    }
}

#[test]
fn both_ends_of_a_line_say_their_level() {
    let diagram = by_parts("i2c-18_isolated_segment");
    let (_, line, _) = line(&diagram, ["U4", "U5"], "SDA_1V8");
    let levels = [&line.a_volts, &line.b_volts];
    assert!(levels.iter().any(|volts| **volts == [1.8]), "{levels:?}");
}

#[test]
fn a_board_link_names_what_runs_over_it() {
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(fixture(HOST)));
    loaded(&workspace, &name);
    let diagrams = workspace
        .select(&Scope::Workspace)
        .blocks(&at(Level::Functions));
    let [diagram] = diagrams.as_slice() else {
        panic!("one project, one diagram");
    };
    let mut harnesses = diagram.harnesses.iter();
    let link = harnesses.find(|h| h.kind == HarnessKind::Link).unwrap();
    let (connectors, interfaces) = link.name.split_once(": ").expect("the link names a bus");
    assert!(connectors.contains(" to "), "{connectors}");
    assert!(interfaces.contains("I2C"), "{interfaces}");
    // An id stays when another interface comes to run over the link
    assert!(!link.id.as_str().contains(interfaces));

    let of_clock = |l: &&HarnessLine| l.signal.as_ref().is_some_and(|s| s.ends_with(" SCL"));
    let clock = link.lines.iter().find(of_clock).unwrap();
    let blocks = diagram.blocks.iter();
    let mut controllers = blocks.filter(|b| b.main.as_ref().is_some_and(|m| m.name == "U1"));
    let host = controllers
        .find(|b| b.board.board.name.contains(HOST))
        .unwrap();
    let is_from_a = diagram.block(&link.a).unwrap().board == host.board;
    let from_host = if is_from_a {
        HarnessFlow::AToB
    } else {
        HarnessFlow::BToA
    };
    assert_eq!(clock.flow, from_host);
}

/// The diagram of a design drawn part by part, beside this project file
fn drawn(test: &str, parts: &[Drawn], table: &str) -> BlockDiagram {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("blocks-harness-{test}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{test}.kicad_sch"));
    std::fs::write(&path, sheet(parts)).unwrap();
    std::fs::write(path.with_extension("berc.toml"), table).unwrap();
    diagram(&path, Level::Functions)
}

#[test]
fn a_rail_from_another_board_runs_from_the_connector() {
    let diagram = diagram(&fixture(HOST), Level::Functions);
    let mut supplies = diagram.harnesses.iter().filter(|h| {
        let block = diagram.block(&h.a).unwrap();
        h.kind == HarnessKind::Supply && block.board.board.name != HOST
    });
    let supply = supplies.next().expect("two blocks of the board take +3V3");
    let from = match supply.flow {
        HarnessFlow::AToB => &supply.a,
        HarnessFlow::BToA => &supply.b,
        other => panic!("{other:?}"),
    };
    let from = diagram.block(from).unwrap();
    assert_eq!(from.main.as_ref().unwrap().name, "J1");
}

#[test]
fn a_rail_from_nowhere_has_no_direction() {
    let parts = [flash("U2", "W25Q", 50.8), flash("U3", "AT25", 152.4)];
    let diagram = drawn("nowhere", &parts, "");
    let mut supplies = diagram.harnesses.iter();
    let supply = supplies.find(|h| h.kind == HarnessKind::Supply).unwrap();
    assert_eq!(supply.flow, HarnessFlow::Unknown);
}

#[test]
fn a_bus_of_two_controllers_does_not_run_from_a_header() {
    const NETS: [&str; 4] = ["SPI1_SCK", "SPI1_MOSI", "SPI1_MISO", "SPI1_CS"];
    let ports = NETS.map(str::to_owned);
    let mut parts = supply();
    parts.push(mcu((50.8, 50.8), &ports));
    parts.push(Drawn {
        reference: "U2".to_owned(),
        ..mcu((152.4, 50.8), &ports)
    });
    let pins = [
        ("VCC", "power_in", "+3V3"),
        ("GND", "power_in", "GND"),
        ("CLK", "input", NETS[0]),
        ("DI", "input", NETS[1]),
        ("DO", "output", NETS[2]),
        ("CS", "input", NETS[3]),
    ];
    parts.push(part("U3", FLASH, (254.0, 50.8), &pins));
    let pins = NETS.map(|net| ("Pin", "passive", net));
    parts.push(part("J1", HEADER, (304.8, 50.8), &pins));
    let diagram = drawn("shared", &parts, "");
    let spi = diagram.harnesses.iter().filter(|h| h.kind == SPI);
    let spi: Vec<&Harness> = spi.collect();
    assert!(!spi.is_empty());
    let mut from_header = 0;
    for harness in &spi {
        let [a, b] = main(&diagram, harness);
        for line in &harness.lines {
            let from = match line.flow {
                HarnessFlow::AToB => a,
                HarnessFlow::BToA => b,
                _ => continue,
            };
            from_header += usize::from(from == "J1");
        }
    }
    assert_eq!(from_header, 0);
    assert!(spi.iter().any(|h| !main(&diagram, h).contains(&"J1")));
}

#[test]
fn a_controller_does_not_read_the_enable_behind_its_own_resistor() {
    let mut parts = supply();
    parts.push(mcu((50.8, 50.8), &["EN_DRV".to_owned()]));
    parts.push(two("R1", R, (152.4, 50.8), ["EN_DRV", "EN_LDO"]));
    let pins = [
        ("VI", "power_in", "+5V"),
        ("GND", "power_in", "GND"),
        ("EN", "input", "EN_LDO"),
        ("VO", "power_out", "+1V8"),
    ];
    parts.push(part("U2", LDO, (203.2, 50.8), &pins));
    let pins = [("Pin_1", "passive", "EN_DRV"), ("Pin_2", "passive", "GND")];
    parts.push(part("J1", HEADER, (254.0, 50.8), &pins));
    let table = "[blocks.Brain.parts.U1]\n[blocks.Brain.parts.R1]\n";
    let diagram = drawn("enable", &parts, table);
    let is_brain = |id| diagram.block(id).unwrap().title == "Brain";
    let mut harnesses = diagram.harnesses.iter();
    let debug = harnesses.find(|h| h.lines.iter().any(|l| l.net.name.ends_with("EN_DRV")));
    let debug = debug.unwrap();
    let to_brain = match is_brain(&debug.a) {
        true => HarnessFlow::BToA,
        false => HarnessFlow::AToB,
    };
    assert_ne!(debug.flow, to_brain);
}

/// Not [`HEADER`]: the parts of one symbol have its pins, and the header of the supply has two
const HEADER_7: [&str; 3] = [
    "Connector_Generic:Conn_01x07",
    "Conn_01x07",
    "Generic connector",
];
const NEEDLE: [&str; 3] = ["Connector:TestPoint", "Needle", "test point"];

/// A fixture whose needles TP1 to TP7 stand on the pins of the header J1 of a board with a controller, with the maps
/// for the first `count` needles
fn needles(test: &str, count: usize) -> BlockDiagram {
    const NETS: [&str; 7] = ["SWDIO", "SWCLK", "AUX1", "AUX2", "SPARE", "GND", "GND"];
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("blocks-harness-{test}"));
    std::fs::create_dir_all(&dir).unwrap();
    let ports = NETS[..5].iter().map(|n| (*n).to_owned());
    let mut board = supply();
    board.push(mcu((50.8, 50.8), &ports.collect::<Vec<_>>()));
    let pins = NETS.map(|net| ("Pin", "passive", net));
    board.push(part("J1", HEADER_7, (152.4, 50.8), &pins));
    std::fs::write(dir.join("dut.kicad_sch"), sheet(&board)).unwrap();

    let mut fixture = Vec::new();
    let mut table = "[internals.dut]\nschematic = \"dut.kicad_sch\"\n".to_owned();
    // A connector of the fixture that the needles go to
    let far = NETS.map(|net| ("Pin", "passive", net));
    fixture.push(part("J9", HEADER_7, (152.4, 50.8), &far));
    for (i, net) in NETS.iter().enumerate().take(count) {
        let name = format!("TP{}", i + 1);
        let at = (50.8, 50.8 + 12.7 * i as f64);
        fixture.push(part(name.as_str(), NEEDLE, at, &[("1", "passive", net)]));
        let _ = writeln!(
            table,
            "[parts.{name}]\ninternals = \"dut:J1\"\nmap = {{ \"100\" = \"{}\" }}",
            100 + i
        );
    }
    let main = dir.join("fixture.kicad_sch");
    std::fs::write(&main, sheet(&fixture)).unwrap();
    std::fs::write(main.with_extension("berc.toml"), table).unwrap();
    diagram(&main, Level::Sheets)
}

#[test]
fn needles_between_two_blocks_are_one_harness() {
    let diagram = needles("needles", 7);
    assert_eq!(names(&diagram, HarnessKind::Link), BTreeSet::new());
    let of_contacts = |h: &&Harness| h.kind == HarnessKind::Contacts;
    let contacts: Vec<&Harness> = diagram.harnesses.iter().filter(of_contacts).collect();
    let [contacts] = contacts[..] else {
        panic!("one harness: {:?}", names(&diagram, HarnessKind::Contacts));
    };
    assert_eq!(contacts.name, "SWD, 3 signals");
    // Interfaces first, then the ground with the pins of both its needles, then the other signals
    let nets: Vec<&str> = contacts.lines.iter().map(|l| l.net.name.as_str()).collect();
    assert_eq!(nets, ["SWCLK", "SWDIO", "GND", "AUX1", "AUX2", "SPARE"]);
    let ground = &contacts.lines[2];
    assert_eq!([ground.a.len(), ground.b.len()], [2, 2]);
    let text = contacts.lines[3].touching();
    let ends: BTreeSet<&str> = text.split(" to ").collect();
    assert_eq!(ends, BTreeSet::from(["J1.102", "TP3.100"]));
}

#[test]
fn one_needle_keeps_the_names_of_its_parts() {
    let diagram = needles("needle", 1);
    assert_eq!(names(&diagram, HarnessKind::Contacts), BTreeSet::new());
    let link = names(&diagram, HarnessKind::Link);
    let [name] = link.iter().copied().collect::<Vec<_>>()[..] else {
        panic!("one link: {link:?}");
    };
    assert!(name.contains("TP1") && name.contains("J1"), "{name}");
}
