//! Which part is in which block (VIEW-9): whom a part serves, what is left over and why, blocks alike as one.
//!
//! The small sheets are written here, part by part, with a global label on every pin.

use crate::workspace::sources;
use better_erc::blocks::Blocks;
use better_erc::workspace::query::{Block, BlockDiagram, BlockKind, BlockOptions, Level};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// A unit of a part: its reference, library id, value, description, unit and place, and its pins as name, type and net
struct Drawn {
    reference: String,
    lib_id: &'static str,
    value: &'static str,
    description: &'static str,
    unit: u32,
    at: (f64, f64),
    pins: Vec<(&'static str, &'static str, String)>,
}

fn part(
    reference: impl Into<String>,
    kind: [&'static str; 3],
    at: (f64, f64),
    pins: &[(&'static str, &'static str, &str)],
) -> Drawn {
    let [lib_id, value, description] = kind;
    let pins = pins
        .iter()
        .map(|(name, etype, net)| (*name, *etype, (*net).to_owned()));
    Drawn {
        reference: reference.into(),
        lib_id,
        value,
        description,
        unit: 1,
        at,
        pins: pins.collect(),
    }
}

fn two(
    reference: impl Into<String>,
    kind: [&'static str; 3],
    at: (f64, f64),
    nets: [&str; 2],
) -> Drawn {
    part(
        reference,
        kind,
        at,
        &[("~", "passive", nets[0]), ("~", "passive", nets[1])],
    )
}

const R: [&str; 3] = ["Device:R", "10k", "Resistor"];
const C: [&str; 3] = ["Device:C", "100n", "Unpolarized capacitor"];
const HEADER: [&str; 3] = [
    "Connector_Generic:Conn_01x02",
    "Conn_01x02",
    "Generic connector",
];
const LDO: [&str; 3] = [
    "Regulator_Linear:LDO",
    "LDO",
    "Linear regulator, fixed output",
];
const FLASH: [&str; 3] = ["Memory_Flash:W25Q", "W25Q", "SPI flash memory"];
const MCU: [&str; 3] = ["MCU_Fixture:MCU", "MCU", "Microcontroller"];

/// A supply that comes in at J90 and goes through U90 to +3V3, far from everything else
fn supply() -> Vec<Drawn> {
    vec![
        part(
            "J90",
            HEADER,
            (50.8, 254.0),
            &[("Pin_1", "passive", "+5V"), ("Pin_2", "passive", "GND")],
        ),
        part(
            "U90",
            LDO,
            (101.6, 254.0),
            &[
                ("VI", "power_in", "+5V"),
                ("GND", "power_in", "GND"),
                ("VO", "power_out", "+3V3"),
            ],
        ),
    ]
}

fn flash(reference: &str, value: &'static str, x: f64) -> Drawn {
    let select = format!("CS_{reference}");
    let pins = [
        ("VDD", "power_in", "+3V3"),
        ("GND", "power_in", "GND"),
        ("CS", "input", select.as_str()),
    ];
    part(reference, [FLASH[0], value, FLASH[2]], (x, 50.8), &pins)
}

/// A controller with these nets on its ports
fn mcu(at: (f64, f64), ports: &[String]) -> Drawn {
    const PORTS: [&str; 16] = [
        "PA0", "PA1", "PA2", "PA3", "PA4", "PA5", "PA6", "PA7", "PB0", "PB1", "PB2", "PB3", "PB4",
        "PB5", "PB6", "PB7",
    ];
    let mut pins = vec![("VDD", "power_in", "+3V3"), ("VSS", "power_in", "GND")];
    assert!(ports.len() <= PORTS.len(), "more nets than ports");
    pins.extend(
        PORTS
            .iter()
            .zip(ports)
            .map(|(name, net)| (*name, "bidirectional", net.as_str())),
    );
    part("U1", MCU, at, &pins)
}

const ROOT: &str = "e9000000-0000-4000-8000-000000000000";
const CHILD: &str = "e9000000-0000-4000-8000-000000000001";

/// The text of a design that is one sheet with these parts
fn sheet(parts: &[Drawn]) -> String {
    page(parts, (ROOT, &format!("/{ROOT}")), "")
}

/// The path of a design whose root has `parts` and a sheet `Child` with parts of its own, beside this project file
fn with_child(test: &str, parts: &[Drawn], child: &[Drawn], project: &str) -> PathBuf {
    const FONT: &str = "(effects (font (size 1.27 1.27)))";
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("blocks-reduce-{test}"));
    std::fs::create_dir_all(&dir).unwrap();
    let symbol = format!(
        "(sheet (at 304.8 50.8) (size 25.4 25.4) (uuid \"{CHILD}\") \
         (property \"Sheetname\" \"Child\" (at 304.8 50 0) {FONT}) \
         (property \"Sheetfile\" \"child.kicad_sch\" (at 304.8 77 0) {FONT}) \
         (instances (project \"t\" (path \"/{ROOT}\" (page \"2\")))))\n"
    );
    let main = dir.join(format!("{test}.kicad_sch"));
    let root = page(parts, (ROOT, &format!("/{ROOT}")), &symbol);
    std::fs::write(&main, root).unwrap();
    let path = format!("/{ROOT}/{CHILD}");
    let child = page(child, ("e9000000-0000-4000-9000-000000000000", &path), "");
    std::fs::write(dir.join("child.kicad_sch"), child).unwrap();
    std::fs::write(main.with_extension("berc.toml"), project).unwrap();
    main
}

/// The text of a sheet with its UUID and its path: pins below one another on the left, a global label at the end of
/// each, then `more`
fn page(parts: &[Drawn], (id, path): (&str, &str), more: &str) -> String {
    const FONT: &str = "(effects (font (size 1.27 1.27)))";
    let property =
        |name: &str, text: &str| format!("(property \"{name}\" \"{text}\" (at 0 0 0) {FONT})");
    let mut libs: BTreeMap<&str, BTreeMap<u32, &Drawn>> = BTreeMap::new();
    for part in parts {
        libs.entry(part.lib_id)
            .or_default()
            .entry(part.unit)
            .or_insert(part);
    }
    let mut out = format!(
        "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") (uuid \"{id}\") \
         (paper \"A2\") (lib_symbols\n"
    );
    for (lib_id, units) in &libs {
        let name = lib_id.split(':').next_back().unwrap();
        let first = units.values().next().unwrap();
        let _ = write!(
            out,
            "(symbol \"{lib_id}\" (in_bom yes) (on_board yes) {} {} {}",
            property(
                "Reference",
                first.reference.trim_end_matches(char::is_numeric)
            ),
            property("Value", first.value),
            property("Description", first.description),
        );
        for (unit, drawn) in units {
            let _ = write!(out, "\n(symbol \"{name}_{unit}_1\"");
            for (i, (pin, etype, _)) in drawn.pins.iter().enumerate() {
                let y = -2.54 * i as f64;
                let number = drawn.number(i);
                let _ = write!(
                    out,
                    "\n(pin {etype} line (at -5.08 {y:.2} 0) (length 1.27) (name \"{pin}\" {FONT}) \
                     (number \"{number}\" {FONT}))"
                );
            }
            out.push(')');
        }
        out.push_str(")\n");
    }
    out.push_str(")\n");
    let mut uuids = 1..;
    let mut uuid = || format!("{}0000-{:012}", &id[..20], uuids.next().unwrap());
    for part in parts {
        let (x, y) = part.at;
        let _ = writeln!(
            out,
            "(symbol (lib_id \"{}\") (at {x:.2} {y:.2} 0) (unit {unit}) (in_bom yes) (on_board yes) (dnp no) (uuid \"{}\") \
             {} {} {} (instances (project \"t\" (path \"{path}\" (reference \"{}\") (unit {unit})))))",
            part.lib_id,
            uuid(),
            property("Reference", &part.reference),
            property("Value", part.value),
            property("Description", part.description),
            part.reference,
            unit = part.unit,
        );
        for (i, (_, _, net)) in part.pins.iter().enumerate() {
            let _ = writeln!(
                out,
                "(global_label \"{net}\" (shape input) (at {:.2} {:.2} 180) {FONT} (uuid \"{}\"))",
                x - 5.08,
                y + 2.54 * i as f64,
                uuid(),
            );
        }
    }
    out.push_str(more);
    out.push_str("(sheet_instances (path \"/\" (page \"1\"))))\n");
    out
}

impl Drawn {
    /// The number of a pin, no other unit has the same
    fn number(&self, index: usize) -> String {
        (self.unit as usize * 100 + index).to_string()
    }
}

fn open(path: &Path) -> Blocks {
    Blocks::open(path, None).unwrap()
}

fn blocks_of(blocks: &Blocks, level: Level) -> BlockDiagram {
    let options = BlockOptions {
        level,
        ..BlockOptions::default()
    };
    blocks.report(&options).diagram
}

/// Every part of a diagram, as often as it is in a closed block or left over
fn part_names(diagram: &BlockDiagram) -> Vec<String> {
    let closed = diagram.blocks.iter().filter(|b| !b.is_open);
    let parts = closed.flat_map(|b| &b.parts);
    let left = diagram.leftovers.iter().map(|l| &l.part);
    let mut names: Vec<String> = parts.chain(left).map(|p| p.name.clone()).collect();
    names.sort_unstable();
    names
}

/// The functions of a sheet; at every level each part is checked to be in one place
fn functions(blocks: &Blocks) -> BlockDiagram {
    let all = part_names(&blocks_of(blocks, Level::Sheets));
    let mut once = all.clone();
    once.dedup();
    assert_eq!(all, once, "a part twice");
    assert_eq!(part_names(&blocks_of(blocks, Level::Parts)), all);
    let functions = blocks_of(blocks, Level::Functions);
    assert_eq!(part_names(&functions), all);
    functions
}

fn drawn(test: &str, parts: &[Drawn]) -> BlockDiagram {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("blocks-reduce-{test}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{test}.kicad_sch"));
    std::fs::write(&path, sheet(parts)).unwrap();
    functions(&open(&path))
}

fn fixture(name: &str) -> BlockDiagram {
    functions(&open(&sources().join(format!("{name}.kicad_sch"))))
}

/// The block a part is in
fn block<'d>(diagram: &'d BlockDiagram, part: &str) -> &'d Block {
    let mut blocks = diagram.blocks.iter();
    let found = blocks.find(|b| b.parts.iter().any(|p| p.name == part));
    found.unwrap_or_else(|| panic!("{part} is in no block: {:?}", diagram.leftovers))
}

/// Asserts that each of these parts is in the block made around `main`
#[track_caller]
fn assert_serve(diagram: &BlockDiagram, main: &str, parts: &[&str]) {
    for part in parts {
        let block = block(diagram, part);
        let mains: Vec<&str> = block.alike.iter().map(|m| m.name.as_str()).collect();
        assert!(
            mains.contains(&main),
            "{part} is with {mains:?}, not with {main}"
        );
    }
}

fn reason(diagram: &BlockDiagram, part: &str) -> String {
    let mut left = diagram.leftovers.iter();
    let found = left.find(|l| l.part.name == part);
    found
        .unwrap_or_else(|| panic!("{part} is in a block"))
        .reason
        .to_string()
}

/// The main parts that the block of `part` stands for, by name
fn alike(diagram: &BlockDiagram, part: &str) -> Vec<String> {
    let mut names: Vec<String> = block(diagram, part)
        .alike
        .iter()
        .map(|m| m.name.clone())
        .collect();
    names.sort_unstable();
    names
}

#[test]
fn a_decoupling_capacitor_goes_to_the_nearest_ic_on_its_rail() {
    let mut parts = supply();
    // The supply pins are 5.08 mm left of the symbols, so C3 is in the middle of them
    parts.extend([flash("U2", "W25Q16", 101.6), flash("U3", "W25Q32", 203.2)]);
    parts.extend(
        [("C1", 111.76), ("C2", 190.5), ("C3", 147.32)]
            .map(|(c, x)| two(c, C, (x, 50.8), ["+3V3", "GND"])),
    );
    let diagram = drawn("nearest", &parts);
    assert_serve(&diagram, "U2", &["C1"]);
    assert_serve(&diagram, "U3", &["C2"]);
    let why = reason(&diagram, "C3");
    assert!(why.contains("U2") && why.contains("U3"), "{why}");
}

#[test]
fn the_units_of_an_ic_are_one_block_and_a_capacitor_is_beside_its_supply_pins() {
    const OPAMP: [&str; 3] = [
        "Amplifier_Operational:OPA2",
        "OPA2",
        "Dual operational amplifier",
    ];
    let mut parts = supply();
    parts.push(part(
        "U2",
        OPAMP,
        (50.8, 50.8),
        &[
            ("+", "input", "IN"),
            ("-", "input", "OUT"),
            ("~", "output", "OUT"),
        ],
    ));
    let supply_unit = part(
        "U2",
        OPAMP,
        (254.0, 50.8),
        &[("V+", "power_in", "+3V3"), ("V-", "power_in", "GND")],
    );
    parts.push(Drawn {
        unit: 2,
        ..supply_unit
    });
    parts.push(flash("U3", FLASH[1], 152.4));
    // Nearer to U3 than to the amplifier's first unit
    parts.push(two("C1", C, (241.3, 50.8), ["+3V3", "GND"]));
    let diagram = drawn("units", &parts);
    let of_opamp = diagram
        .blocks
        .iter()
        .filter(|b| b.parts.iter().any(|p| p.name == "U2"));
    assert_eq!(of_opamp.count(), 1);
    assert_serve(&diagram, "U2", &["C1"]);
}

#[test]
fn a_power_led_goes_to_what_makes_its_rail() {
    let diagram = fixture("dbg-4_power_leds");
    assert_serve(&diagram, "U1", &["R1", "D1"]);
}

#[test]
fn protection_on_a_supply_goes_to_the_connector_it_comes_in_by() {
    let diagram = fixture("pin-8_tvs_standoff");
    assert_serve(&diagram, "J1", &["D1", "D2"]);
    assert_serve(&diagram, "J2", &["D3", "D4"]);
    // The last three are behind the fuse
    assert_serve(&diagram, "J3", &["F1", "D5", "D6", "D7"]);
}

#[test]
fn common_mode_chokes_go_to_the_connector_they_protect() {
    assert_serve(&fixture("hs-9_choke_on_lanes"), "J1", &["L1", "L2"]);
}

#[test]
fn an_esd_array_is_a_function_only_as_an_ic_with_several_channels() {
    const ARRAY: [&str; 3] = [
        "Protection_Fixture:ESD2",
        "ESD2",
        "ESD protection array, two lines",
    ];
    const DIODES: [&str; 3] = ["Protection_Fixture:TVS2", "TVS2", "Dual TVS diode"];
    let lines = ["USB_DP", "USB_DM", "SENSE_A", "SENSE_B"].map(str::to_owned);
    let array = |name: &str, kind, x, a: &str, b: &str| {
        part(
            name,
            kind,
            (x, 50.8),
            &[
                ("IO1", "passive", a),
                ("IO2", "passive", b),
                ("GND", "passive", "GND"),
            ],
        )
    };
    let header = |name: &str, x, a: &str, b: &str| {
        part(
            name,
            HEADER,
            (x, 101.6),
            &[("Pin_1", "passive", a), ("Pin_2", "passive", b)],
        )
    };
    let mut parts = supply();
    parts.extend([
        mcu((50.8, 50.8), &lines),
        array("U2", ARRAY, 152.4, &lines[0], &lines[1]),
        array("D2", DIODES, 203.2, &lines[2], &lines[3]),
        header("J1", 152.4, &lines[0], &lines[1]),
        header("J2", 203.2, &lines[2], &lines[3]),
    ]);
    let diagram = drawn("esd", &parts);
    assert_eq!(alike(&diagram, "U2"), ["U2"]);
    assert_serve(&diagram, "J2", &["D2"]);
}

#[test]
fn a_transistor_that_switches_a_rail_is_a_supply_with_its_driver() {
    const PMOS: [&str; 3] = ["Transistor_FET:PMOS", "PMOS", "P-Channel MOSFET"];
    const NPN: [&str; 3] = ["Transistor_BJT:NPN", "NPN", "NPN transistor"];
    let mut parts = supply();
    parts.extend([
        mcu((50.8, 50.8), &["LOAD_EN".to_owned()]),
        part(
            "Q1",
            PMOS,
            (152.4, 50.8),
            &[
                ("G", "input", "GATE"),
                ("S", "passive", "+5V"),
                ("D", "passive", "+5V_SW"),
            ],
        ),
        part(
            "Q2",
            NPN,
            (203.2, 50.8),
            &[
                ("B", "input", "BASE"),
                ("C", "passive", "PULL"),
                ("E", "passive", "GND"),
            ],
        ),
        two("R1", R, (152.4, 101.6), ["+5V", "GATE"]),
        two("R2", R, (203.2, 101.6), ["GATE", "PULL"]),
        two("R3", R, (254.0, 101.6), ["LOAD_EN", "BASE"]),
        two("C1", C, (304.8, 101.6), ["+5V_SW", "GND"]),
        part(
            "J1",
            HEADER,
            (304.8, 50.8),
            &[("Pin_1", "passive", "+5V_SW"), ("Pin_2", "passive", "GND")],
        ),
    ]);
    let diagram = drawn("switch", &parts);
    assert_eq!(alike(&diagram, "Q1"), ["Q1"]);
    assert_serve(&diagram, "Q1", &["Q2", "R1", "R2", "R3", "C1"]);
    assert_eq!(block(&diagram, "Q1").kind, BlockKind::Supply);
}

#[test]
fn two_transistors_back_to_back_are_one_supply() {
    const PMOS: [&str; 3] = ["Transistor_FET:PMOS", "PMOS", "P-Channel MOSFET"];
    const NMOS: [&str; 3] = ["Transistor_FET:NMOS", "NMOS", "N-Channel MOSFET"];
    let fet = |reference: &str, x: f64, drain: &'static str| {
        let pins = [
            ("G", "input", "GATE"),
            ("S", "passive", "MIDDLE"),
            ("D", "passive", drain),
        ];
        part(reference, PMOS, (x, 50.8), &pins)
    };
    let mut parts = supply();
    parts.extend([
        mcu((50.8, 50.8), &["LOAD_EN".to_owned()]),
        fet("Q1", 152.4, "+5V"),
        fet("Q2", 203.2, "+5V_SW"),
        part(
            "Q3",
            NMOS,
            (254.0, 50.8),
            &[
                ("G", "input", "LOAD_EN"),
                ("D", "passive", "GATE"),
                ("S", "passive", "GND"),
            ],
        ),
        two("R1", R, (152.4, 101.6), ["MIDDLE", "GATE"]),
        part(
            "U2",
            LDO,
            (304.8, 50.8),
            &[
                ("VI", "power_in", "+5V_SW"),
                ("GND", "power_in", "GND"),
                ("VO", "power_out", "+1V8"),
            ],
        ),
    ]);
    let diagram = drawn("back_to_back", &parts);
    let switch = block(&diagram, "Q2");
    let names: Vec<&str> = switch.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Q1", "Q2", "Q3", "R1"]);
    assert_eq!(switch.kind, BlockKind::Supply);
    assert_eq!(switch.text.as_deref(), Some("Switch 5 V to +5V_SW"));
    let made = switch.supplies.iter().filter(|t| t.is_source);
    let made: Vec<&str> = made.map(|t| t.net.name.as_str()).collect();
    assert_eq!(made, ["+5V_SW"]);
}

#[test]
fn a_part_without_pins_is_no_block() {
    let mut parts = supply();
    // `M` is the reference of a motor too
    let enclosure = ["Mechanical:Box", "Box", "Aluminium enclosure"];
    parts.push(part("M1", enclosure, (50.8, 50.8), &[]));
    assert_eq!(reason(&drawn("enclosure", &parts), "M1"), "mechanical");
}

#[test]
fn a_usb_transceiver_is_an_interface_and_a_port_protector_a_protection() {
    let ic = |value: &'static str, x: f64, description: &'static str, nets: [&'static str; 2]| {
        let kind = ["Interface:Part", value, description];
        let pins = nets.map(|net| (net, "passive", net));
        let supply = [("VCC", "power_in", "+3V3"), ("GND", "power_in", "GND")];
        part(value, kind, (x, 50.8), &[supply, pins].concat())
    };
    let mut parts = supply();
    parts.extend([
        ic(
            "U11",
            50.8,
            "Transceiver USB 2.0, 24-QFN",
            ["PHY_A", "PHY_B"],
        ),
        ic(
            "U12",
            101.6,
            "Dual USB UART/FIFO, QFN-64",
            ["COM_A", "COM_B"],
        ),
        ic("U13", 152.4, "USB Type-C port protector", ["CC_A", "CC_B"]),
    ]);
    let diagram = drawn("usb_kinds", &parts);
    let kinds = ["U11", "U12", "U13"].map(|name| block(&diagram, name).kind);
    let interface = BlockKind::Interface;
    assert_eq!(kinds, [interface, interface, BlockKind::Protection]);
}

#[test]
fn switches_alike_with_a_card_each_are_one_block_beside_one_of_cards() {
    let diagram = fixture("seq-9_switched_supplies");
    // R4 and R6 discharge the rails behind the switches
    assert_serve(&diagram, "Q3", &["R3", "C3", "R4"]);
    assert_eq!(alike(&diagram, "Q3"), ["Q3", "Q4"]);
    assert_eq!(alike(&diagram, "J3"), ["J3", "J4"]);
    // Without such a resistor it is another circuit
    assert_eq!(alike(&diagram, "Q1"), ["Q1"]);
}

#[test]
fn a_row_of_channels_is_one_block_with_a_count() {
    const DRIVER: [&str; 3] = ["Driver_FET:BRIDGE", "BRIDGE", "Half bridge driver"];
    const BUTTON: [&str; 3] = ["Switch:SW_Push", "SW_Push", "Push button switch"];
    let channels: Vec<String> = (1..=3).map(|n| format!("PWM{n}")).collect();
    let buttons: Vec<String> = (1..=4).map(|n| format!("KEY{n}")).collect();
    let mut parts = supply();
    parts.push(mcu(
        (50.8, 50.8),
        &[channels.clone(), buttons.clone()].concat(),
    ));
    for (i, net) in channels.iter().enumerate() {
        let (n, x) = (i + 1, 101.6 + 50.8 * i as f64);
        let phase = format!("PHASE{n}");
        let pins = [
            ("VDD", "power_in", "+3V3"),
            ("GND", "power_in", "GND"),
            ("IN", "input", net.as_str()),
            ("PHASE", "output", phase.as_str()),
        ];
        parts.push(part(format!("U{}", n + 1), DRIVER, (x, 50.8), &pins));
        parts.push(two(format!("R{n}"), R, (x, 101.6), [net, "GND"]));
        parts.push(part(
            format!("J{n}"),
            HEADER,
            (x, 127.0),
            &[
                ("Pin_1", "passive", phase.as_str()),
                ("Pin_2", "passive", "GND"),
            ],
        ));
    }
    // A capacitor for one of them only is no difference
    parts.push(two("C1", C, (106.68, 50.8), ["+3V3", "GND"]));
    for (i, net) in buttons.iter().enumerate() {
        let x = 101.6 + 50.8 * i as f64;
        parts.push(two(
            format!("SW{}", i + 1),
            BUTTON,
            (x, 177.8),
            [net, "GND"],
        ));
        parts.push(two(format!("R{}", i + 11), R, (x, 203.2), ["+3V3", net]));
    }
    let diagram = drawn("channels", &parts);
    assert_eq!(alike(&diagram, "U2"), ["U2", "U3", "U4"]);
    assert_eq!(alike(&diagram, "J1"), ["J1", "J2", "J3"]);
    assert_eq!(alike(&diagram, "SW1"), ["SW1", "SW2", "SW3", "SW4"]);
}

#[test]
fn a_strip_of_leds_with_a_controller_is_one_block() {
    const LED: [&str; 3] = [
        "LED:WS2812B",
        "WS2812B",
        "RGB LED with integrated controller",
    ];
    const COUNT: usize = 20;
    let mut parts = supply();
    parts.push(mcu((50.8, 50.8), &["DATA0".to_owned()]));
    for n in 0..COUNT {
        let (from, to) = (format!("DATA{n}"), format!("DATA{}", n + 1));
        let pins = [
            ("VDD", "power_in", "+3V3"),
            ("DOUT", "output", to.as_str()),
            ("VSS", "power_in", "GND"),
            ("DIN", "input", from.as_str()),
        ];
        parts.push(part(
            format!("D{}", n + 1),
            LED,
            (25.4 + 25.4 * n as f64, 101.6),
            &pins,
        ));
    }
    let diagram = drawn("strip", &parts);
    assert_eq!(block(&diagram, "D1").alike.len(), COUNT);
}

#[test]
fn headers_with_different_interfaces_stay_apart_and_a_test_point_is_left_over() {
    const TEST_POINT: [&str; 3] = ["Connector:TestPoint", "TestPoint", "test point"];
    let nets = [
        "I2C1_SCL", "I2C1_SDA", "LINE_A", "LINE_B", "LINE_C", "LINE_D",
    ]
    .map(str::to_owned);
    let mut parts = supply();
    parts.push(mcu((50.8, 50.8), &nets));
    for (i, pair) in nets.chunks(2).enumerate() {
        let pins = [
            ("Pin_1", "passive", pair[0].as_str()),
            ("Pin_2", "passive", pair[1].as_str()),
        ];
        parts.push(part(
            format!("J{}", i + 1),
            HEADER,
            (152.4 + 50.8 * i as f64, 50.8),
            &pins,
        ));
    }
    parts.push(two("R1", R, (152.4, 101.6), ["+3V3", &nets[0]]));
    parts.push(two("R2", R, (203.2, 101.6), ["+3V3", &nets[1]]));
    parts.push(part(
        "TP1",
        TEST_POINT,
        (254.0, 101.6),
        &[("1", "passive", nets[2].as_str())],
    ));
    let diagram = drawn("headers", &parts);
    assert_eq!(alike(&diagram, "J1"), ["J1"]);
    assert_eq!(alike(&diagram, "J2"), ["J2", "J3"]);
    assert_eq!(reason(&diagram, "TP1"), "test point");
}

#[test]
fn open_sheets_hold_what_serves_an_ic_on_another_sheet() {
    let blocks = open(&crate::workspace::fixture("i2c-11_sensors_on_second_sheet"));
    let closed = blocks_of(&blocks, Level::Sheets);
    let options = BlockOptions {
        level: Level::Sheets,
        open: closed.blocks.iter().map(|b| b.id.clone()).collect(),
    };
    let opened = blocks.report(&options).diagram;
    assert!(opened.blocks.iter().any(|b| b.is_open), "no sheet opened");
    assert_eq!(part_names(&opened), part_names(&closed));
}

#[test]
fn a_sheet_of_the_project_file_takes_what_serves_its_parts() {
    let project = "[blocks.Store]\nsheets = [\"/Child/\"]\nhide = true\n";
    let hidden = "in Store, which the project file hides";
    let mut root = supply();
    root.push(two("R5", R, (203.2, 101.6), ["+3V3", "CS_U2"]));
    let child = [flash("U2", "W25Q", 50.8)];
    let blocks = open(&with_child("hidden", &root, &child, project));
    for level in [Level::Sheets, Level::Functions, Level::Parts] {
        let diagram = blocks_of(&blocks, level);
        for part in ["U2", "R5"] {
            assert_eq!(reason(&diagram, part), hidden, "{level:?}");
        }
    }
}

#[test]
fn what_serves_an_ic_in_another_block_is_a_box_that_says_so() {
    let mut root = supply();
    root.push(flash("U3", "W25Q", 152.4));
    let child = [
        flash("U2", "W25Q", 50.8),
        two("R6", R, (101.6, 101.6), ["+3V3", "CS_U3"]),
    ];
    let blocks = open(&with_child("piece", &root, &child, ""));
    let closed = blocks_of(&blocks, Level::Sheets);
    let mut options = BlockOptions {
        level: Level::Sheets,
        open: closed.blocks.iter().map(|b| b.id.clone()).collect(),
    };
    let opened = blocks.report(&options).diagram;
    let piece = opened.blocks.iter().find(|b| b.title == "Parts for U3");
    let piece = piece.expect("R6 is on another sheet than U3");
    let names: Vec<&str> = piece.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["R6"]);
    assert_eq!(piece.sheet.as_ref().unwrap().name, "Child");
    assert!(piece.main.is_none());
    assert!(piece.can_open);
    let titles = opened.blocks.iter().filter(|b| b.title.starts_with("U3"));
    assert_eq!(titles.count(), 1, "U3 is there once");
    options.open.insert(piece.id.clone());
    let inner = blocks.report(&options).diagram;
    let part = inner.blocks.iter().find(|b| b.title == "R6 10k");
    assert_eq!(part.unwrap().parent.as_ref(), Some(&piece.id));
}

#[test]
fn supplies_of_different_voltages_stay_apart() {
    let diagram = fixture("rail-23_sibling_voltages");
    assert_eq!(alike(&diagram, "U2"), ["U2"]);
    assert_eq!(alike(&diagram, "U5"), ["U5"]);
}

/// Four rails that a transistor each switches, with a USB socket on the first and a header behind a ferrite
fn switched_rails() -> Vec<Drawn> {
    const PMOS: [&str; 3] = ["Transistor_FET:PMOS", "PMOS", "P-Channel MOSFET"];
    const USB: [&str; 3] = ["Connector:USB_A", "USB_A", "USB Type A connector"];
    const BEAD: [&str; 3] = ["Device:FerriteBead", "600R", "Ferrite bead"];
    let rails = [
        ("+5V_A", "OFF_A"),
        ("+5V_B", "OFF_B"),
        ("+5V_C", "OFF_C"),
        ("+5V_D", "OFF_D"),
    ];
    let mut parts = supply();
    parts[0].pins[0].2 = "+12V".to_owned();
    // The board makes its 5 V: else they would come in at the socket
    let ldo = [
        ("VI", "power_in", "+12V"),
        ("GND", "power_in", "GND"),
        ("VO", "power_out", "+5V"),
    ];
    parts.push(part("U91", LDO, (152.4, 254.0), &ldo));
    let ports: Vec<String> = rails.iter().map(|(_, off)| (*off).to_owned()).collect();
    parts.push(mcu((50.8, 50.8), &ports));
    for (i, (rail, off)) in rails.into_iter().enumerate() {
        let pins = [
            ("G", "input", off),
            ("S", "passive", "+5V"),
            ("D", "passive", rail),
        ];
        let at = (152.4 + 50.8 * i as f64, 50.8);
        parts.push(part(format!("Q{}", i + 1), PMOS, at, &pins));
        let below = (at.0, 101.6);
        parts.push(two(format!("R{}", i + 1), R, below, ["+5V", off]));
    }
    parts.push(part(
        "J1",
        USB,
        (152.4, 152.4),
        &[
            ("VBUS", "power_in", "+5V_A"),
            ("D-", "bidirectional", "USB_DM"),
            ("D+", "bidirectional", "USB_DP"),
            ("GND", "power_out", "GND"),
        ],
    ));
    parts.push(two("FB1", BEAD, (203.2, 152.4), ["+3V3", "+3V3_EXT"]));
    parts.push(part(
        "J2",
        HEADER,
        (254.0, 152.4),
        &[
            ("Pin_1", "passive", "+3V3_EXT"),
            ("Pin_2", "passive", "GND"),
        ],
    ));
    parts
}

#[test]
fn a_connector_behind_a_transistor_or_a_ferrite_hands_its_supply_out() {
    let diagram = drawn("outlets", &switched_rails());
    let text = |part: &str| block(&diagram, part).text.as_deref();
    assert_eq!(text("J1"), Some("USB-A, 5 V out"));
    assert_eq!(text("J2"), Some("3.3 V out"));
    let supplies = &block(&diagram, "U90").supplies;
    let made = supplies.iter().filter(|t| t.is_source);
    let made: Vec<&str> = made.map(|t| t.net.name.as_str()).collect();
    assert_eq!(made, ["+3V3", "+3V3_EXT"]);
}

#[test]
fn a_block_of_switches_says_which_rails_they_give_power_to() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blocks-reduce-switches");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("switches.kicad_sch");
    std::fs::write(&path, sheet(&switched_rails())).unwrap();
    let named = |names: &[&str]| {
        let parts = names.iter().map(|n| format!("[blocks.Load.parts.{n}]\n"));
        let text: String = parts.collect();
        std::fs::write(path.with_extension("berc.toml"), text).unwrap();
        let diagram = blocks_of(&open(&path), Level::Functions);
        let mut blocks = diagram.blocks.into_iter();
        let load = blocks.find(|b| b.title == "Load").unwrap();
        (load.kind, load.text)
    };
    let one = "Switch 5 V to +5V_A";
    assert_eq!(named(&["Q1"]), (BlockKind::Supply, Some(one.to_owned())));
    let all = "4 supplies: +5V_A, +5V_B, +5V_C and +5V_D from 5 V";
    let found = named(&["Q1", "Q2", "Q3", "Q4"]);
    assert_eq!(found, (BlockKind::Supply, Some(all.to_owned())));
}
