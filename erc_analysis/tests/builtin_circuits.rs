//! Every circuit of the built-in part files reduces to edges, on a board with one part that has all its pins. A stop is
//! listed here with its reason, or fails: an element that the reduction does not follow is a gap somebody has to know.

use erc_analysis::class::PartClasses;
use erc_analysis::conduction::inner::{Kind, When};
use erc_analysis::conduction::{Conduction, Element};
use erc_analysis::pins::Pins;
use erc_analysis::power::Power;
use erc_analysis::value::Values;
use erc_model::part_data::{Level, McuPins, OutputType, PinData, ResetState, WhenOpen};
use erc_model::{Board, PinId};
use erc_parts::db::{BoardParts, ProjectParts, builtin_circuits, entries_of};
use std::collections::BTreeSet;
use std::fmt::Write;

/// While a buffer drives its output, the pin has a way to the supply or the ground of the buffer
const DRIVEN: &str =
    "whether an output is joined to its supply or to ground follows from the signal";

const REGISTER: &str = "a register switches it, which no pin shows";

/// Part and element, with why its stop, or its condition that is not known, is right. A way of several elements is named
/// by all of them: `switch S1 and resistor R2`. The name without a number stands for every copy of a repeat.
const STOPS: &[(&str, &str, &str)] = &[
    (
        "CD74HC4067",
        "switch",
        "the datasheet does not say what a gate passes without a supply",
    ),
    (
        "CD74HCT4067",
        "switch",
        "the datasheet does not say what a gate passes without a supply",
    ),
    (
        "TMUX1108",
        "scripted MUX",
        "the datasheet does not say what a switch passes without a supply",
    ),
    ("RT5760", "part Power stage", "a converter, no contact"),
    (
        "RT5760",
        "switch power good",
        "with EN high it follows the output voltage, which no pin shows",
    ),
    ("TLV702", "part Pass element", "a regulator, no contact"),
    ("TLV702P", "part Pass element", "a regulator, no contact"),
    (
        "TS3A5223",
        "switch",
        "the datasheet does not say what a switch passes without a supply",
    ),
    ("SN74LVC1T45", "gate to B", DRIVEN),
    ("SN74LVC1T45", "gate to A", DRIVEN),
    ("SN74LXC1T45", "gate to B", DRIVEN),
    ("SN74LXC1T45", "gate to A", DRIVEN),
    ("SN74LXC2T45", "gate to B", DRIVEN),
    ("SN74LXC2T45", "gate to A", DRIVEN),
    ("SN74LXC8T245", "gate to B", DRIVEN),
    ("SN74LXC8T245", "gate to A", DRIVEN),
    ("TXU0101", "gate to B", DRIVEN),
    ("TXU0104", "gate to B", DRIVEN),
    ("TXUN0104", "gate to B", DRIVEN),
    ("TXU0204", "gate to B", DRIVEN),
    ("TXU0204", "gate to A", DRIVEN),
    ("TXU0304", "gate to B", DRIVEN),
    ("TXU0304", "gate to A", DRIVEN),
    (
        "INA181",
        "switch OUTPUT_OFF",
        "what the output does with a supply is the amplifier's, not in the circuit",
    ),
    (
        "INA181-Q1",
        "switch OUTPUT_OFF",
        "what the output does with a supply is the amplifier's, not in the circuit",
    ),
    ("TCAN1044V", "part BIAS_UNIT", "a source, no contact"),
    ("TPD12S016", "gate HPD", DRIVEN),
    ("TPD12S016", "gate to A", DRIVEN),
    ("TPD12S016", "gate to B", DRIVEN),
    ("TPD12S016", "part LDO", "a regulator, no contact"),
    ("USB3315", "part LDO", "a regulator, no contact"),
    ("USB3315", "resistor HSTERM", REGISTER),
    ("USB3315", "resistor RCD", REGISTER),
    ("USB3315", "resistor RIDPD", REGISTER),
    ("USB3315", "resistor RPD", REGISTER),
    ("USB3315", "resistor RPU", REGISTER),
    ("USB3315", "resistor RVPU", REGISTER),
];

/// Whether an element of a part is in the list, or a way of several, by all of them or by one of them alone
fn is_listed(part: &str, names: &str) -> bool {
    let names = without_numbers(names);
    let mut listed = STOPS.iter().filter(|(p, _, _)| *p == part);
    listed.any(|(_, e, _)| *e == names || names.split(" and ").any(|name| name == *e))
}

/// A netlist with one part, each pin on a net of its own
fn netlist(name: &str, pins: &[String]) -> String {
    let (mut own, mut nets) = (String::new(), String::new());
    for (i, pin) in pins.iter().enumerate() {
        let n = i + 1;
        write!(own, r#"(pin (num "{n}") (name "{pin}") (type "passive"))"#).unwrap();
        let net = if pin.contains("GND") {
            "GND".to_owned()
        } else {
            format!("/{pin}")
        };
        write!(
            nets,
            r#"(net (code "{n}") (name "{net}") (node (ref "U1") (pin "{n}") (pintype "passive")))"#
        )
        .unwrap();
    }
    format!(
        r#"(export (version "E") (design (source "t.kicad_sch") (tool "Eeschema 8.0.9"))
        (components (comp (ref "U1") (value "{name}") (libsource (lib "T") (part "{name}") (description "IC"))
        (sheetpath (names "/") (tstamps "/")) (tstamps "1")))
        (libparts (libpart (lib "T") (part "{name}") (description "IC") (pins {own}))) (nets {nets}))"#
    )
}

/// A board with one part of a built-in entry, and its reduced circuit
fn reduced(name: &str) -> (Board, Conduction) {
    let entry = entries_of(&ProjectParts::new(), &[name]).pop().flatten();
    let entry = entry.unwrap_or_else(|| panic!("no entry matches its own name {name}"));
    let circuit = entry.data.circuit.expect("listed for its circuit");
    let mut pins: Vec<String> = circuit.flat().pins().map(|(o, _)| o.name.clone()).collect();
    pins.sort();
    let board = erc_kicad::netlist::read(&netlist(name, &pins), "t.net")
        .unwrap()
        .0;
    let view = board.view(None);
    let classes = PartClasses::of(&board);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let data = BoardParts::of(view, &ProjectParts::new()).entries;
    let own = Pins::of(view, &classes, &power, &data, &McuPins::default());
    let graph = Conduction::with_circuits(view, &classes, &values, &power, &own, &data);
    (board, graph)
}

/// `gate to B[1]` without its number
fn without_numbers(names: &str) -> String {
    let mut inside = false;
    let kept = names.chars().filter(|c| {
        inside |= *c == '[';
        let is_kept = !inside;
        inside &= *c != ']';
        is_kept
    });
    kept.collect()
}

#[test]
fn every_builtin_circuit_becomes_edges() {
    let names = builtin_circuits();
    assert!(names.len() >= 3, "{names:?}");
    let mut wrong = Vec::new();
    for name in names {
        let (_, graph) = reduced(name);
        if graph.inner.edges.is_empty() {
            wrong.push(format!("{name}: no edge"));
        }
        for stop in &graph.inner.stopped {
            let element = stop.element.name.as_str();
            // This board has every name of a pin as a pin of its own
            if stop.why == "the chip joins them" {
                continue;
            }
            if !is_listed(name, element) {
                wrong.push(format!("{name}: {element}: {}", stop.why));
            }
        }
        for inner in graph.inner.edges.values() {
            if let Some(why) = inner.when.not_known()
                && !is_listed(name, &inner.names())
            {
                wrong.push(format!("{name}: {}: {why}", inner.names()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The ways inside a part as text: the contacts, resistors, diodes and buffers, each with every condition it names
fn ways(name: &str) -> BTreeSet<String> {
    let (board, graph) = reduced(name);
    let pin = |p: PinId| board.pin(p).name.as_str();
    let inner = graph.inner.edges.iter();
    inner
        .filter_map(|(i, inner)| {
            let edge = &graph.edges[*i];
            let (a, b) = (pin(edge.pins.0), pin(edge.pins.1));
            let (first, second) = if a <= b { (a, b) } else { (b, a) };
            let mut way = match inner.kind {
                _ if edge.element == Element::Buffered => format!("{a} drives {b}"),
                Kind::Contact => format!("{first} - {second}"),
                Kind::Resistor => format!("{first} - {second} pull"),
                Kind::Diode => format!("{a} > {b}"),
                _ => return None,
            };
            if let Some(ohms) = inner.ohms.as_ref().and_then(|o| o.typ) {
                write!(way, " {ohms} ohm").unwrap();
            }
            for limit in &inner.passes_up_to {
                write!(way, " up to {}", pin(*limit)).unwrap();
            }
            let mut terms = BTreeSet::new();
            inner.when.each(&mut |term| {
                terms.insert(match term {
                    When::Always => "always".to_owned(),
                    When::High(p) => format!("{} high", pin(*p)),
                    When::Low(p) => format!("{} low", pin(*p)),
                    When::Powered(p) => format!("{} powered", pin(*p)),
                    When::Unpowered(p) => format!("{} unpowered", pin(*p)),
                    When::NotKnown(why) => format!("not known: {why}"),
                    other => format!("{other:?}"),
                });
            });
            let terms: Vec<String> = terms.into_iter().collect();
            let figure = if inner.is_from_figure() {
                ", from a figure"
            } else {
                ""
            };
            Some(format!("{way}: {}{figure}", terms.join(", ")))
        })
        .collect()
}

fn set<S: AsRef<str>>(ways: &[S]) -> BTreeSet<String> {
    ways.iter().map(|w| w.as_ref().to_owned()).collect()
}

/// A diode from ground to each of these pins
fn clamped(pins: &[&str]) -> BTreeSet<String> {
    pins.iter().map(|p| format!("GND > {p}: always")).collect()
}

#[test]
fn a_pass_gate_translator_joins_its_channels_and_its_references() {
    // SDLS972B p. 13: one transistor for each channel and one between the reference pins, all with their gate at EN.
    // Typical resistance p. 6.
    let mut expected = set(&[
        "A1 - B1 9 ohm up to Vref_A: EN high",
        "A2 - B2 9 ohm up to Vref_A: EN high",
        "Vref_A - Vref_B up to EN: EN high, from a figure",
        "GND > Vref_A: always, from a figure",
        "GND > Vref_B: always, from a figure",
    ]);
    expected.extend(clamped(&["A1", "A2", "B1", "B2", "EN"]));
    assert_eq!(ways("LSF0102"), expected);
}

#[test]
fn a_translator_with_a_direction_pin_drives_either_way() {
    let supplies = "VCCA powered, VCCB powered";
    let turned = format!("DIR high, DIR low, {supplies}");
    // SCES515N has no pull-down at DIR; SCES934A p. 20, SCES938B p. 21 and SCES916A p. 20 have 5 MOhm
    let mut lvc = set(&[format!("A drives B: {turned}")]);
    lvc.extend(clamped(&["A", "B", "DIR"]));
    assert_eq!(ways("SN74LVC1T45"), lvc);

    let mut lxc = lvc;
    lxc.insert("DIR - GND pull 5000000 ohm: always".to_owned());
    assert_eq!(ways("SN74LXC1T45"), lxc);

    let mut two = set(&[
        format!("A1 drives B1: {turned}"),
        format!("A2 drives B2: {turned}"),
        "DIR - GND pull 5000000 ohm: always".to_owned(),
    ]);
    two.extend(clamped(&["A1", "A2", "B1", "B2", "DIR"]));
    assert_eq!(ways("SN74LXC2T45"), two);

    // The output enable is active low, SCES916A table 8-1 p. 22
    let mut eight = set(&[
        "DIR - GND pull 5000000 ohm: always",
        "GND - OE pull 5000000 ohm: always",
    ]);
    eight.extend(clamped(&["DIR", "OE"]));
    for i in 1..=8 {
        let (a, b) = (format!("A{i}"), format!("B{i}"));
        eight.insert(format!(
            "{a} drives {b}: DIR high, DIR low, OE low, {supplies}"
        ));
        eight.extend(clamped(&[&a, &b]));
    }
    assert_eq!(ways("SN74LXC8T245"), eight);
}

/// A translator, the level that enables it, and its channels, each from its input to its output
type Fixed<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

#[test]
fn a_translator_with_fixed_directions_drives_only_its_outputs() {
    // The function tables: SCES940A p. 22, SCES937B p. 24 (OE of the TXUN0104 is active low),
    // SCES936A p. 23, SCES935A p. 23
    let parts: [Fixed; 5] = [
        ("TXU0101", "high", &[("A", "BY")]),
        (
            "TXU0104",
            "high",
            &[("A1", "B1Y"), ("A2", "B2Y"), ("A3", "B3Y"), ("A4", "B4Y")],
        ),
        (
            "TXUN0104",
            "low",
            &[("A1", "B1Y"), ("A2", "B2Y"), ("A3", "B3Y"), ("A4", "B4Y")],
        ),
        (
            "TXU0204",
            "high",
            &[("A1", "B1Y"), ("A2", "B2Y"), ("B3", "A3Y"), ("B4", "A4Y")],
        ),
        (
            "TXU0304",
            "high",
            &[("A1", "B1Y"), ("A2", "B2Y"), ("A3", "B3Y"), ("B4", "A4Y")],
        ),
    ];
    for (name, enable, channels) in parts {
        let mut expected = set(&["GND - OE pull 5000000 ohm: always"]);
        expected.extend(clamped(&["OE"]));
        for (input, output) in channels {
            expected.insert(format!(
                "{input} drives {output}: OE {enable}, VCCA powered, VCCB powered"
            ));
            let (first, second) = if *input <= "GND" {
                (*input, "GND")
            } else {
                ("GND", *input)
            };
            expected.insert(format!("{first} - {second} pull 5000000 ohm: always"));
            expected.extend(clamped(&[input, output]));
        }
        assert_eq!(ways(name), expected, "{name}");
    }
}

/// The part has each of these ways, beside others
fn has_ways(name: &str, expected: &[&str]) {
    let found = ways(name);
    let missing: Vec<&&str> = expected.iter().filter(|w| !found.contains(**w)).collect();
    assert!(missing.is_empty(), "{name}: {missing:#?} not in {found:#?}");
}

#[test]
fn a_port_protector_opens_its_lines_and_shows_rd_without_supply() {
    // DS40644 p. 5 for the resistances, tables 1 and 2 p. 11 for the states
    let expected = set(&[
        "CC1C - CC1S 0.35 ohm: VSYS powered",
        "CC2C - CC2S 0.35 ohm: VSYS powered",
        "CC1S > CC1C: always, from a figure",
        "CC2S > CC2C: always, from a figure",
        "CC1C - GND pull 5100 ohm: VSYS unpowered",
        "CC2C - GND pull 5100 ohm: VSYS unpowered",
        "SBU1C - SBU1S 5 ohm: VSYS powered",
        "SBU2C - SBU2S 5 ohm: VSYS powered",
        "SBU1S > SBU1C: always, from a figure",
        "SBU2S > SBU2C: always, from a figure",
    ]);
    assert_eq!(ways("DPO2036"), expected);
}

#[test]
fn the_pulls_of_an_hdmi_companion_follow_its_control_pins() {
    // SLLSE96F table 6.5 p. 7 and p. 8 for the resistances, table 1 p. 17 for the states
    has_ways(
        "TPD12S016",
        &[
            "5V_OUT - VCC5V 0.64 ohm: CT_HPD high, VCC5V powered, VCCA powered",
            "SCL_A - VCCA pull 10000 ohm: CT_HPD high, VCC5V powered, VCCA powered",
            "CEC_A - VCCA pull 10000 ohm: CT_HPD high, VCC5V powered, VCCA powered",
            "5V_OUT - SDA_B pull 1750 ohm: CT_HPD high, VCC5V powered, VCCA powered",
            "GND - HPD_B pull 11000 ohm: always",
            "GND - LS_OE pull 470000 ohm: always, from a figure",
        ],
    );
}

#[test]
fn a_usb_transceiver_tells_its_fixed_pulls_from_those_of_a_register() {
    // USB3315-2.1 tables 4.4 p. 16 and 4.7 p. 18 and p. 19
    has_ways(
        "USB3315",
        &[
            "STP - VDDIO pull 60000 ohm: RESETB high",
            "DATA[0] - GND pull 67000 ohm: RESETB high",
            "DATA0 - GND pull 67000 ohm: RESETB high",
            "GND - VBUS pull: always",
            "ID - VDD3.3 pull: always",
            "VBUS - VDD3.3 pull 340 ohm: not known: what drives ChargeVbus",
        ],
    );
}

#[test]
fn a_cmos_amplifier_conducts_to_both_rails() {
    // SBOS833R p. 14 and p. 34, SBOS839N p. 10 and p. 26, SBOS923I p. 5 and p. 20
    for name in ["TLV900x", "TLV906x", "LMV3xxA"] {
        has_ways(
            name,
            &[
                "+ > V+: always",
                "V- > +: always",
                "IN2- > V+: always",
                "V- > IN2-: always",
                "OUT1 > V+: always",
                "V- > OUT1: always",
            ],
        );
    }
    // SBOS833R p. 27: only this family pulls its shutdown pin up
    has_ways("TLV900x", &["SHDN - V+ pull: always"]);
}

#[test]
fn the_inputs_of_an_lm358_conduct_to_the_negative_rail_only() {
    // DocID2163 p. 5 note 2
    let inputs = ["+", "-", "In1+", "In1-", "In2+", "In2-"];
    let rails = ["Vcc-", "V-"];
    let expected = rails
        .iter()
        .flat_map(|rail| inputs.map(|input| format!("{rail} > {input}: always")));
    assert_eq!(ways("LM358"), expected.collect::<BTreeSet<String>>());
}

#[test]
fn a_current_sense_amplifier_joins_its_inputs_to_output_and_reference() {
    // SBOS793H p. 22, the figure p. 16 shows which input goes where. Without a supply the output is a path to ground;
    // whether the output stage has diodes the datasheet does not say.
    let mut expected = set(&["- - OUT pull: always", "+ - REF pull: always"]);
    for (n, copy) in ["", "1", "2", "3", "4"].into_iter().zip(1..) {
        expected.insert(format!("IN-{n} - OUT{n} pull: always"));
        expected.insert(format!("IN+{n} - REF{n} pull: always"));
        expected.insert(format!("GND - OUT{n}: VS unpowered"));
        for diode in [format!("GND > OUT{n}"), format!("OUT{n} > GND")] {
            let switch = format!("the switch OUTPUT_OFF[{copy}]");
            expected.insert(format!(
                "{diode}: not known: what {switch} does while it is off"
            ));
        }
    }
    assert_eq!(ways("INA181"), expected);
}

#[test]
fn a_can_transceiver_pulls_up_only_with_its_supply() {
    // SLLSFG2 p. 3 and p. 7 for the pull-ups, p. 14 for the bus, table 2 p. 18 for the bus without VIO. The current of
    // STB has no typical value.
    let dominant = "STB low, TXD low, VCC powered, VIO powered, from a figure";
    let expected = set(&[
        "TXD - VIO pull 55000 ohm: VIO powered".to_owned(),
        "STB - VIO pull: VIO powered".to_owned(),
        "CANH - CANL pull: VIO powered".to_owned(),
        format!("VCC > CANH: {dominant}"),
        format!("CANL > GND: {dominant}"),
    ]);
    assert_eq!(ways("TCAN1044V"), expected);
}

#[test]
fn a_darlington_array_has_the_input_resistor_of_its_variant() {
    // SLRS027T p. 14: the resistors from the input to the emitter in series
    for (name, input) in [("ULN2003A", 12_900), ("ULN2004A", 20_700)] {
        has_ways(
            name,
            &[
                "1C - E: 1B high",
                "GND - O7: 7B high",
                "E > 1C: always",
                "1C > COM: always",
                "E > 1B: always",
                &format!("1B - E pull {input} ohm: always"),
            ],
        );
    }
    let zener = ways("ULN2002A");
    assert!(zener.contains("1C > COM: always"), "{zener:#?}");
    let has_pull = zener.iter().any(|w| w.contains("pull"));
    assert!(
        !has_pull,
        "a Zener diode is before the resistor: {zener:#?}"
    );
}

/// What the entry says of one pin
fn pin_data(part: &str, pin: &str) -> PinData {
    let entry = entries_of(&ProjectParts::new(), &[part]).pop().flatten();
    let entry = entry.unwrap_or_else(|| panic!("no entry for {part}"));
    let mut pins = entry.data.pins.into_iter();
    let found = pins.find(|p| p.names.iter().any(|n| n == pin));
    found.unwrap_or_else(|| panic!("{part} has no pin {pin}"))
}

#[test]
fn control_pins_without_a_pull_must_not_be_left_open() {
    // SBOS839N section 7.3.5 p. 23, USB3315-2.1 section 5.5.2 p. 26
    for (part, pin) in [("TLV9062S", "SHDN1"), ("USB3315", "RESETB")] {
        let data = pin_data(part, pin);
        assert_eq!(data.when_open, Some(WhenOpen::Forbidden), "{part} {pin}");
        assert_eq!(data.pull, None, "{part} {pin}");
    }
}

#[test]
fn a_usb_transceiver_starts_with_its_pull_downs_and_vbus_off() {
    // USB3315-2.1 table 5.1 p. 21 and p. 56 for the lines, p. 10 for CPEN
    let states = ["DP", "DM", "CPEN"].map(|pin| pin_data("USB3315", pin).reset);
    let down = Some(ResetState::PullDown);
    assert_eq!(states, [down, down, Some(ResetState::Low)]);
}

#[test]
fn a_port_protector_takes_more_at_the_connector_than_behind_it() {
    // DS40644 p. 4, and p. 2 for the open drain
    let max = |pin| pin_data("DPO2036", pin).abs_max;
    for pin in ["CC1C", "CC2C", "SBU1C", "SBU2C"] {
        assert_eq!(max(pin), Some(Level::Volts(24.0)), "{pin}");
    }
    for pin in ["CC1S", "CC2S", "SBU1S", "SBU2S", "VSYS", "FAULTB"] {
        assert_eq!(max(pin), Some(Level::Volts(6.0)), "{pin}");
    }
    let fault = pin_data("DPO2036", "FAULTB");
    assert_eq!(fault.output, Some(OutputType::OpenDrain));
}
