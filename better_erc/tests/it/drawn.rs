//! Small designs written part by part, with a global label on every pin, for the tests of the block diagram.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// A unit of a part: its reference, library id, value, description, unit and place, and its pins as name, type and net
pub struct Drawn {
    pub reference: String,
    pub lib_id: &'static str,
    pub value: &'static str,
    pub description: &'static str,
    pub unit: u32,
    pub at: (f64, f64),
    pub pins: Vec<(&'static str, &'static str, String)>,
}

pub fn part(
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

pub fn two(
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

pub const R: [&str; 3] = ["Device:R", "10k", "Resistor"];
pub const C: [&str; 3] = ["Device:C", "100n", "Unpolarized capacitor"];
pub const HEADER: [&str; 3] = [
    "Connector_Generic:Conn_01x02",
    "Conn_01x02",
    "Generic connector",
];
pub const LDO: [&str; 3] = [
    "Regulator_Linear:LDO",
    "LDO",
    "Linear regulator, fixed output",
];
pub const FLASH: [&str; 3] = ["Memory_Flash:W25Q", "W25Q", "SPI flash memory"];
pub const MCU: [&str; 3] = ["MCU_Fixture:MCU", "MCU", "Microcontroller"];

/// A supply that comes in at J90 and goes through U90 to +3V3, far from everything else
pub fn supply() -> Vec<Drawn> {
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

pub fn flash(reference: &str, value: &'static str, x: f64) -> Drawn {
    let select = format!("CS_{reference}");
    let pins = [
        ("VDD", "power_in", "+3V3"),
        ("GND", "power_in", "GND"),
        ("CS", "input", select.as_str()),
    ];
    part(reference, [FLASH[0], value, FLASH[2]], (x, 50.8), &pins)
}

/// A controller with these nets on its ports
pub fn mcu(at: (f64, f64), ports: &[String]) -> Drawn {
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

pub const ROOT: &str = "e9000000-0000-4000-8000-000000000000";
pub const CHILD: &str = "e9000000-0000-4000-8000-000000000001";

/// The text of a design that is one sheet with these parts
pub fn sheet(parts: &[Drawn]) -> String {
    page(parts, (ROOT, &format!("/{ROOT}")), "")
}

/// The path of a design whose root has `parts` and a sheet `Child` with parts of its own, beside this project file
pub fn with_child(test: &str, parts: &[Drawn], child: &[Drawn], project: &str) -> PathBuf {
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
pub fn page(parts: &[Drawn], (id, path): (&str, &str), more: &str) -> String {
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
