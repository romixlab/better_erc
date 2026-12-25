//! The harnesses of the block diagram (VIEW-61): one name on both sides of a part that passes a signal on, pairs,
//! control signals, directions, levels and board links.

use crate::workspace::{HOST, fixture, loaded, sources, unwatched};
use better_erc::analysis::buses::InterfaceKind;
use better_erc::blocks::Blocks;
use better_erc::workspace::query::{
    BlockDiagram, BlockOptions, Harness, HarnessFlow, HarnessKind, HarnessLine, Level,
};
use better_erc::workspace::{OpenSpec, Scope};
use std::collections::BTreeSet;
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
