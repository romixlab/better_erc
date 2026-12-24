//! The I2C buses that no net name states, by the pins on the nets: a part with its SCL pin on one net and its SDA pin
//! on another.
//!
//! - The function chosen on a symbol's pin says what the pin is, else its name. An MCU's pin with a list of functions
//!   (`PB6/I2C1_SCL`) can be I2C and makes no bus: that takes another part's pins or the names of the nets. Two such
//!   pins on nets with a resistor or a tie each get a note.
//! - The pins of a part that serves SPI too (`SCL/SCLK` with `SDA/SDI`, or a chip select beside them) make a bus only
//!   when an MCU's pins on the nets can be SCL and SDA of one peripheral and the clock's can be no SPI clock.
//! - Nets named for SPI are no I2C bus. The name of their sheet does not count.
//! - The name KiCad makes from a pin's (`Net-(U1-SCL)`) says no more than the pin.
//! - The nets have to lead to a second part. A device whose SCL and SDA are only pulled up is on no bus.
//! - A pair that stays open is not judged, and a note says why.

use super::by_name::{self, Doubt};
use super::{I2cBus, Lines, Recogniser};
use crate::graph::{net_parts, net_pins, part_nets};
use crate::names::{Interface, Signal, base, interface_signals, name_signals};
use erc_model::class::PartClass;
use erc_model::part_data::McuPin;
use erc_model::system::JOIN;
use erc_model::{NetId, NetKind, PartId, PinInst};
use std::collections::{BTreeMap, BTreeSet};

/// The buses found by pins, and a note for each pair that stays open
#[derive(Debug, Default)]
pub(super) struct Pinned {
    pub sure: Vec<Lines>,
    pub not_judged: Vec<String>,
}

/// What a part's two pins say of the nets they are on, from the strongest statement to the weakest
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    I2c,
    /// I2C or SPI, as the part is set up
    WithSpi,
    SmBus,
    /// An MCU's pins that can be SCL and SDA among other functions
    Possible,
}

/// Clock net and data net
type Pair = (NetId, NetId);

/// The parts that take a pair of nets for their clock and data, by what their pins say
type Claims = BTreeMap<Role, BTreeSet<PartId>>;

/// What is known of a pair
enum Verdict {
    Bus,
    /// Another interface, or a part with nothing at the other end
    NoBus,
    /// Open, with the reason
    Open(String),
}

/// What an MCU's pins on a pair can be
enum McuSays {
    /// SCL and SDA of one peripheral, and the clock's pin is no SPI clock
    I2c,
    /// An SPI clock and no SCL
    Spi,
    /// Both, neither, or no MCU with known pins on the nets
    Nothing,
}

/// The buses among the nets that `buses` does not hold. `unsure` are the pairs of nets whose names alone do not make
/// them a bus: the pins on them decide.
pub(super) fn pairs(r: &Recogniser, buses: &[I2cBus], unsure: Vec<(Lines, Doubt)>) -> Pinned {
    let mut taken: BTreeSet<NetId> = buses.iter().flat_map(|b| [b.scl, b.sda]).collect();
    let mut claims = r.claims(&taken);
    let mut named: BTreeMap<Pair, (String, Doubt)> = BTreeMap::new();
    for (lines, doubt) in unsure {
        let pair = (NetId::from_index(lines.scl), NetId::from_index(lines.sda));
        if taken.contains(&pair.0) || taken.contains(&pair.1) {
            continue;
        }
        claims.entry(pair).or_default();
        named.insert(pair, (lines.name, doubt));
    }
    let mut order: Vec<(Pair, Claims)> = claims.into_iter().collect();
    // The strongest statement of the most parts first; the pair itself is the last key, by the stable sort
    order.sort_by_key(|(_, by)| {
        let best = by.first_key_value();
        (
            best.map_or(Role::SmBus, |(role, _)| *role),
            usize::MAX - best.map_or(0, |(_, parts)| parts.len()),
        )
    });
    let mut out = Pinned::default();
    for (pair, by) in order {
        let name = named.remove(&pair);
        let verdict = if taken.contains(&pair.0) || taken.contains(&pair.1) {
            r.second_claim(&by)
        } else {
            r.verdict(pair, &by, name.as_ref().map(|(_, doubt)| *doubt))
        };
        let [scl, sda] = [pair.0, pair.1].map(|n| r.board.net(n).name.as_str());
        match verdict {
            Verdict::Bus => {
                taken.extend([pair.0, pair.1]);
                out.sure.push(Lines {
                    name: name.map_or_else(|| format!("{scl}+{sda}"), |(name, _)| name),
                    scl: pair.0.index(),
                    sda: pair.1.index(),
                });
            }
            Verdict::Open(why) => out.not_judged.push(format!(
                "Nets {scl} and {sda} are not judged as an I2C bus: {why}"
            )),
            Verdict::NoBus => {}
        }
    }
    out.sure.sort_by_key(|l| l.scl);
    out.not_judged.sort();
    out
}

impl Recogniser<'_> {
    /// The pairs of free nets that parts have their clock and data pins on
    fn claims(&self, taken: &BTreeSet<NetId>) -> BTreeMap<Pair, Claims> {
        let mut out: BTreeMap<Pair, Claims> = BTreeMap::new();
        for part in self.view.fitted_components() {
            for (pair, role) in self.part_claims(part) {
                let free = |n: NetId| {
                    !taken.contains(&n)
                        && !self.is_supply(n)
                        && self.board.net(n).kind != NetKind::Unconnected
                };
                if free(pair.0) && free(pair.1) {
                    out.entry(pair)
                        .or_default()
                        .entry(role)
                        .or_default()
                        .insert(part);
                }
            }
        }
        out
    }

    /// The pairs of nets on the clock and data pins of one part. Its pins pair by name as nets do, each function of a
    /// pin as one of its names. The pins that only list what they can be pair among themselves.
    fn part_claims(&self, part: PartId) -> Vec<(Pair, Role)> {
        let mut out = self.stated_claims(part);
        let (mut nets, mut names) = (Vec::new(), Vec::new());
        for id in &self.board.part(part).pins {
            let pin = self.board.pin(*id);
            if let (Some(net), None) = (pin.net, self.stated(pin)) {
                nets.push(net);
                names.push(pin.name.replace('/', JOIN));
            }
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        out.extend(
            by_name::pairs(&names)
                .sure
                .into_iter()
                .map(|l| ((nets[l.scl], nets[l.sda]), Role::Possible))
                .filter(|((scl, sda), _)| scl != sda),
        );
        out
    }

    /// The pairs of nets on the pins of a part whose names or chosen functions say clock and data
    fn stated_claims(&self, part: PartId) -> Vec<(Pair, Role)> {
        let (mut nets, mut names) = (Vec::new(), Vec::new());
        for id in &self.board.part(part).pins {
            let pin = self.board.pin(*id);
            let (Some(net), Some(stated)) = (pin.net, self.stated(pin)) else {
                continue;
            };
            nets.push(net);
            names.push(stated.replace('/', JOIN));
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let found = by_name::pairs(&names);
        let chip_select = self.has_chip_select(part);
        let serves_spi = |i: usize| {
            names[i]
                .split(JOIN)
                .flat_map(name_signals)
                .any(|s| s.interface() == Interface::Spi)
        };
        // `I2C1_SCL`: a function of I2C alone, whatever the other pins are
        let of_i2c = |i: usize| by_name::says_i2c(names[i]);
        let sure = found.sure.into_iter().map(|l| {
            let select = chip_select && !(of_i2c(l.scl) && of_i2c(l.sda));
            let role = if select || serves_spi(l.scl) || serves_spi(l.sda) {
                Role::WithSpi
            } else {
                Role::I2c
            };
            (l, role)
        });
        let unsure = found.unsure.into_iter().map(|(l, _)| (l, Role::SmBus));
        sure.chain(unsure)
            .map(|(l, role)| ((nets[l.scl], nets[l.sda]), role))
            .filter(|((scl, sda), _)| scl != sda)
            .collect()
    }

    /// Whether SPI is a part's other interface by its chip select: the one pin named so, on a signal. A supply
    /// (`V_{SS}`) is none, nor are the numbered outputs and touch inputs `CS1`, `CS2`, nor the current sense pair
    /// `CSP` and `CSN`. A pin tied to a supply or a ground (`CS` high for I2C) leaves no choice. On a programmable
    /// part a chip select says nothing of its other pins.
    fn has_chip_select(&self, part: PartId) -> bool {
        if self.classes.get(part).is_programmable() {
            return false;
        }
        let named = |name: &str| {
            !name.ends_with(|c: char| c.is_ascii_digit())
                && name_signals(name).contains(&Signal::Cs)
        };
        let pins = &self.board.part(part).pins;
        let selects = pins
            .iter()
            .map(|id| self.board.pin(*id))
            .filter(|pin| pin.net.is_some_and(|net| !self.is_supply(net)))
            .filter_map(|pin| self.stated(pin))
            .filter(|name| name.split('/').any(named))
            .count();
        let current_sense = pins.iter().any(|id| {
            let name = self.board.pin(*id).function_text().to_ascii_uppercase();
            name.starts_with("CSP")
        });
        selects == 1 && !current_sense
    }

    /// What the project file or the symbol says a pin is: the function stated or chosen for it, else its name. A list
    /// of functions, on a programmable part or behind the name of a port (`PB6/I2C1_SCL`), says only what the pin
    /// can be: `None`.
    fn stated<'p>(&self, pin: &'p PinInst) -> Option<&'p str> {
        if let Some(function) = &pin.function {
            return Some(function.value.text());
        }
        match &pin.alt {
            Some(alt) => Some(alt),
            None if pin.name.contains('/')
                && (self.classes.get(pin.part).is_programmable() || names_a_port(&pin.name)) =>
            {
                None
            }
            None => Some(&pin.name),
        }
    }

    fn verdict(&self, pair: Pair, by: &Claims, doubt: Option<Doubt>) -> Verdict {
        if self.named_for_spi(pair) {
            return Verdict::NoBus;
        }
        let claimants: BTreeSet<PartId> = by
            .iter()
            .filter(|(role, _)| **role != Role::Possible)
            .flat_map(|(_, parts)| parts.iter().copied())
            .collect();
        // No name but one made from a pin, and no part that says more than what its pins can be
        if claimants.is_empty() && matches!(doubt, None | Some(Doubt::Pin)) {
            return self.possible(pair, by);
        }
        if claimants.len() == 1 && !self.leads_on(pair, &claimants) {
            return Verdict::NoBus;
        }
        let spi_clocks = self.spi_clocks(pair.0, &claimants);
        if let Some(parts) = by.get(&Role::I2c) {
            if spi_clocks.is_empty() {
                return Verdict::Bus;
            }
            return Verdict::Open(format!(
                "SCL and SDA of {} are on them, and so is an SPI clock pin of {}",
                self.designators(parts),
                self.designators(&spi_clocks)
            ));
        }
        if let Some(parts) = by.get(&Role::WithSpi) {
            return match self.mcu_says(pair) {
                _ if !spi_clocks.is_empty() => Verdict::NoBus,
                McuSays::I2c => Verdict::Bus,
                McuSays::Spi => Verdict::NoBus,
                McuSays::Nothing => Verdict::Open(format!(
                    "{} can use its pins on them for I2C or SPI",
                    self.designators(parts)
                )),
            };
        }
        Verdict::Open(match (by.get(&Role::SmBus), doubt) {
            (Some(parts), _) => format!(
                "the pins of {} on them are named for SMBus",
                self.designators(parts)
            ),
            (None, Some(Doubt::Sheet)) => "only their sheet is named for I2C".to_owned(),
            (None, _) => "they are named for SMBus".to_owned(),
        })
    }

    /// The verdict on a pair that only an MCU's lists of functions speak for: worth a note where each net has a
    /// resistor or a tie, as a line of a bus has. Without one they are any two pins of the MCU.
    fn possible(&self, pair: Pair, by: &Claims) -> Verdict {
        let tied = |net: NetId| {
            net_parts(self.board, &[net])
                .into_iter()
                .any(|p| self.is_tie(p))
        };
        match by.get(&Role::Possible) {
            Some(parts) if tied(pair.0) && tied(pair.1) => Verdict::Open(format!(
                "the pins of {} on them can be SCL and SDA among other functions, and no other part or name says what they are",
                self.designators(parts)
            )),
            _ => Verdict::NoBus,
        }
    }

    /// The verdict on a pair with a net that a bus already has: a part with its pins crossed, or on two buses
    fn second_claim(&self, by: &Claims) -> Verdict {
        match by.get(&Role::I2c) {
            Some(parts) => Verdict::Open(format!(
                "{} has SCL and SDA on them, and another part's pins put one of them on another bus",
                self.designators(parts)
            )),
            None => Verdict::NoBus,
        }
    }

    /// `SPI1_CLK`, `MOSI`: a word of the net's own name, without its sheet, is for SPI. An `SCK` alone is not: some call
    /// an I2C clock so. A name made from a pin's (`Net-(U1-SDA/SDI)`) is not the net's.
    fn named_for_spi(&self, pair: Pair) -> bool {
        [pair.0, pair.1].into_iter().any(|n| {
            let names = self.board.net(n).name.split(JOIN);
            names
                .filter(|name| !by_name::made_from_pin(name))
                .any(|name| {
                    let data = name_signals(name)
                        .iter()
                        .any(|s| matches!(s, Signal::Mosi | Signal::Miso | Signal::SpiData));
                    data || by_name::words(base(name)).any(|w| w.ends_with("SPI"))
                })
        })
    }

    /// Whether both nets go to another part than `claimants`. A capacitor, a test point and a part to a supply (a
    /// pull-up) are no other end.
    fn leads_on(&self, pair: Pair, claimants: &BTreeSet<PartId>) -> bool {
        [pair.0, pair.1].into_iter().all(|net| {
            net_parts(self.board, &[net]).into_iter().any(|p| {
                let class = self.classes.get(p);
                let pull = (class == PartClass::Resistor || class.is_diode())
                    && part_nets(self.board, p)
                        .into_iter()
                        .any(|n| self.is_supply(n));
                !claimants.contains(&p)
                    && self.view.fitted(p)
                    && !class.is_capacitor()
                    && class != PartClass::TestPoint
                    && !pull
            })
        })
    }

    /// The parts besides `claimants` with an SPI clock pin on the clock net
    fn spi_clocks(&self, clock: NetId, claimants: &BTreeSet<PartId>) -> BTreeSet<PartId> {
        net_pins(self.board, clock)
            .map(|p| self.board.pin(p))
            .filter(|p| !claimants.contains(&p.part) && self.view.fitted(p.part))
            .filter(|p| {
                let signals = self.stated(p).map(|name| interface_signals([name]));
                signals.is_some_and(|s| s.contains(&Signal::Sck) && !s.contains(&Signal::Scl))
            })
            .map(|p| p.part)
            .collect()
    }

    /// What the vendor's data says the MCU pins on a pair can be. A pin whose function the symbol chooses is judged
    /// by that function instead ([`Recogniser::stated`]).
    fn mcu_says(&self, pair: Pair) -> McuSays {
        let known = |net: NetId| {
            net_pins(self.board, net)
                .filter(|p| self.view.fitted(self.board.pin(*p).part))
                .filter_map(|p| Some((self.board.pin(p).part, self.mcu.pins.get(&p)?)))
                .collect::<Vec<(PartId, &McuPin)>>()
        };
        let (clocks, datas) = (known(pair.0), known(pair.1));
        let i2c = clocks.iter().any(|(part, clock)| {
            let data = datas.iter().filter(|(p, _)| p == part);
            data.flat_map(|(_, d)| i2c_peripherals(d, "SDA"))
                .any(|sda| i2c_peripherals(clock, "SCL").any(|scl| scl == sda))
        });
        let spi = clocks.iter().any(|(_, clock)| {
            clock
                .signals
                .iter()
                .any(|s| s.peripheral.contains("SPI") && matches!(s.signal.as_str(), "SCK" | "CLK"))
        });
        match (i2c, spi) {
            (true, false) => McuSays::I2c,
            (false, true) => McuSays::Spi,
            _ => McuSays::Nothing,
        }
    }

    fn designators(&self, parts: &BTreeSet<PartId>) -> String {
        let all: Vec<&str> = parts
            .iter()
            .map(|p| self.board.part(*p).designator.as_str())
            .collect();
        all.join(", ")
    }
}

/// `PB6/I2C1_SCL`, `P0.26/SDA`: a word of the name is an MCU's port
fn names_a_port(name: &str) -> bool {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(|word| word.strip_prefix('P'))
        .map(|port| {
            port.strip_prefix(|c: char| c.is_ascii_uppercase())
                .unwrap_or(port)
        })
        .any(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

/// The I2C peripherals of which an MCU's pin can be `signal`
fn i2c_peripherals<'a>(pin: &'a McuPin, signal: &'a str) -> impl Iterator<Item = &'a str> {
    pin.signals
        .iter()
        .filter(move |s| s.peripheral.contains("I2C") && s.signal == signal)
        .map(|s| s.peripheral.as_str())
}

#[cfg(test)]
mod tests {
    use super::super::I2cBuses;
    use crate::PartClasses;
    use erc_model::part_data::{McuPins, PeripheralSignal};
    use erc_model::{Board, NetId};
    use std::collections::BTreeMap;
    use std::fmt::Write as _;

    /// A part of a test board: designator, library id and pins (name, net)
    type Row<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

    const MCU: &str = "MCU_Fixture:MCU";
    const CHIP: &str = "Fixture:Chip";

    /// A board from a netlist of `parts`, each with a library symbol of its own
    fn board(parts: &[Row]) -> Board {
        let (mut comps, mut libs) = (String::new(), String::new());
        let mut nets: BTreeMap<&str, String> = BTreeMap::new();
        for (designator, lib_id, pins) in parts {
            let (lib, symbol) = lib_id.split_once(':').unwrap();
            let name = format!("{symbol}_{designator}");
            write!(
                comps,
                r#"(comp (ref "{designator}") (value "{name}")
                  (libsource (lib "{lib}") (part "{name}") (description ""))
                  (sheetpath (names "/") (tstamps "/")) (tstamps "{designator}"))"#
            )
            .unwrap();
            let mut rows = String::new();
            for (i, (pin, net)) in pins.iter().enumerate() {
                let number = i + 1;
                write!(
                    rows,
                    r#"(pin (num "{number}") (name "{pin}") (type "bidirectional"))"#
                )
                .unwrap();
                write!(
                    nets.entry(*net).or_default(),
                    r#"(node (ref "{designator}") (pin "{number}") (pintype "bidirectional"))"#
                )
                .unwrap();
            }
            write!(
                libs,
                r#"(libpart (lib "{lib}") (part "{name}") (description "") (pins {rows}))"#
            )
            .unwrap();
        }
        let nets: String = nets
            .iter()
            .enumerate()
            .map(|(i, (name, nodes))| {
                format!(r#"(net (code "{}") (name "{name}") {nodes})"#, i + 1)
            })
            .collect();
        let text = format!(
            r#"(export (version "E") (design (source "t.kicad_sch") (tool "Eeschema 8.0.9"))
            (components {comps}) (libparts {libs}) (nets {nets}))"#
        );
        erc_kicad::netlist::read(&text, "t.net").unwrap().0
    }

    /// The names of the buses and the notes on pairs that are not judged
    fn found(board: &Board, mcu: &McuPins) -> (Vec<String>, Vec<String>) {
        let i2c = I2cBuses::with_mcu(board.view(None), &PartClasses::of(board), mcu);
        let mut notes = i2c.notes;
        notes.retain(|n| n.contains("not judged"));
        (i2c.buses.into_iter().map(|b| b.name).collect(), notes)
    }

    fn on(parts: &[Row]) -> (Vec<String>, Vec<String>) {
        found(&board(parts), &McuPins::default())
    }

    /// `signals` (`I2C1.SCL`) of the MCU pins on a net
    fn mcu_pins(board: &Board, rows: &[(&str, &[&str])]) -> McuPins {
        let mut out = McuPins::default();
        for (net, signals) in rows {
            let net = board.nets.iter().position(|n| n.name == *net).unwrap();
            for pin in &board.net(NetId::from_index(net)).pins {
                if board.part(board.pin(*pin).part).designator != "U1" {
                    continue;
                }
                out.pins.entry(*pin).or_default().signals = signals
                    .iter()
                    .map(|s| s.split_once('.').unwrap())
                    .map(|(peripheral, signal)| PeripheralSignal {
                        peripheral: peripheral.to_owned(),
                        signal: signal.to_owned(),
                        af: None,
                    })
                    .collect();
            }
        }
        out
    }

    #[test]
    fn a_device_names_the_lines() {
        let (buses, notes) = on(&[
            ("U1", MCU, &[("PA0", "/CK"), ("PA1", "/DT")]),
            ("U2", CHIP, &[("SCL", "/CK"), ("SDA", "/DT")]),
        ]);
        assert_eq!(buses, ["/CK+/DT"]);
        assert!(notes.is_empty(), "{notes:?}");
    }

    /// The symbol's list of what an MCU pin can be is no statement, a pull-up is no other end, and a strapped pin
    /// is on no bus
    #[test]
    fn no_bus() {
        for (buses, notes) in [
            on(&[
                ("U1", MCU, &[("PB6/I2C1_SCL", "/A"), ("PB7/I2C1_SDA", "/B")]),
                ("U2", CHIP, &[("IN", "/A"), ("OUT", "/B")]),
            ]),
            on(&[
                ("U2", CHIP, &[("SCL", "/A"), ("SDA", "/B")]),
                ("R1", "Device:R", &[("~", "/A"), ("~", "+3V3")]),
                ("R2", "Device:R", &[("~", "/B"), ("~", "+3V3")]),
            ]),
            on(&[
                ("U2", CHIP, &[("SCL", "GND"), ("SDA", "+3V3")]),
                ("U3", CHIP, &[("GND", "GND"), ("VDD", "+3V3")]),
            ]),
        ] {
            assert!(buses.is_empty() && notes.is_empty(), "{buses:?} {notes:?}");
        }
    }

    #[test]
    fn pins_that_serve_spi_too() {
        let parts = |clock: &'static str, data: &'static str| {
            board(&[
                ("U1", MCU, &[("PA0", clock), ("PA1", data)]),
                ("U2", CHIP, &[("SCL/SCLK", clock), ("SDA/SDI", data)]),
            ])
        };
        let b = parts("/CK", "/DT");
        let open = "Nets /CK and /DT are not judged as an I2C bus: U2 can use its pins on them for I2C or SPI";
        assert_eq!(
            found(&b, &McuPins::default()),
            (vec![], vec![open.to_owned()])
        );

        let i2c = mcu_pins(&b, &[("/CK", &["I2C1.SCL"]), ("/DT", &["I2C1.SDA"])]);
        assert_eq!(found(&b, &i2c), (vec!["/CK+/DT".to_owned()], vec![]));
        let spi = mcu_pins(&b, &[("/CK", &["SPI1.SCK"]), ("/DT", &["SPI1.MOSI"])]);
        assert_eq!(found(&b, &spi), (vec![], vec![]));
        let either = mcu_pins(
            &b,
            &[("/CK", &["I2C1.SCL", "SPI1.SCK"]), ("/DT", &["I2C1.SDA"])],
        );
        assert_eq!(found(&b, &either), (vec![], vec![open.to_owned()]));
        let two = mcu_pins(&b, &[("/CK", &["I2C1.SCL"]), ("/DT", &["I2C2.SDA"])]);
        assert_eq!(found(&b, &two), (vec![], vec![open.to_owned()]));

        let named = parts("/SPI1_CLK", "/SPI1_DAT");
        assert_eq!(found(&named, &McuPins::default()), (vec![], vec![]));
    }

    /// Pins named for their port and all their functions make no bus on their own, whatever class the part has; a
    /// device on the nets does
    #[test]
    fn pins_with_a_port_name() {
        const PINS: &[(&str, &str)] = &[("PB6/I2C1_SCL", "/LED_A"), ("PB7/I2C1_SDA", "/LED_B")];
        for lib in [MCU, CHIP] {
            let alone = on(&[
                ("U1", lib, PINS),
                ("J1", CHIP, &[("1", "/LED_A"), ("2", "/LED_B")]),
            ]);
            assert_eq!(alone, (vec![], vec![]), "{lib}");
            let (buses, notes) = on(&[
                ("U1", lib, PINS),
                ("R1", "Device:R", &[("~", "/LED_A"), ("~", "+3V3")]),
                ("R2", "Device:R", &[("~", "/LED_B"), ("~", "+1V8")]),
            ]);
            assert!(buses.is_empty(), "{lib} {buses:?}");
            assert!(
                notes.len() == 1 && notes[0].contains("among other functions"),
                "{notes:?}"
            );
            let (buses, notes) = on(&[
                ("U1", lib, PINS),
                ("U2", CHIP, &[("SCL", "/LED_A"), ("SDA", "/LED_B")]),
            ]);
            assert_eq!((buses.len(), notes.len()), (1, 0), "{lib} {notes:?}");
        }
        assert!(super::names_a_port("P0.26/SDA") && super::names_a_port("PA10/SCL"));
        assert!(!super::names_a_port("SCL/SPC") && !super::names_a_port("SDA/SDP"));
    }

    /// The pull-ups behind two net ties count for the bus of a device before them, also with two parts behind them
    #[test]
    fn pull_ups_behind_net_ties() {
        let b = board(&[
            ("U2", CHIP, &[("SCL", "/A"), ("SDA", "/B")]),
            ("NT1", "Device:NetTie_2", &[("1", "/A"), ("2", "/C")]),
            ("NT2", "Device:NetTie_2", &[("1", "/B"), ("2", "/D")]),
            ("R1", "Device:R", &[("~", "/C"), ("~", "+3V3")]),
            ("R2", "Device:R", &[("~", "/D"), ("~", "+3V3")]),
            ("U1", MCU, &[("PB6/I2C1_SCL", "/C"), ("PB7/I2C1_SDA", "/D")]),
            ("U3", CHIP, &[("X", "/C"), ("Y", "/D")]),
        ]);
        let i2c = I2cBuses::with_mcu(b.view(None), &PartClasses::of(&b), &McuPins::default());
        assert_eq!(i2c.direct_segments.len(), 1, "{:?}", i2c.buses);
        assert!(i2c.buses.iter().any(|bus| bus.pull_up.is_some()));
    }

    /// A bus on `/C2` and `/D2` with a pull-up each behind the P-FETs Q1 and Q2, which switch the rails `rails`, and
    /// the MCU's second controller on it by two net ties, crossed
    fn switched_and_crossed(rails: [&str; 2]) -> Board {
        const PMOS: &str = "Transistor_FET:PMOS";
        board(&[
            (
                "U1",
                MCU,
                &[
                    ("I2C2_SCL", "/C2"),
                    ("I2C2_SDA", "/D2"),
                    ("I2C1_SCL", "/C1"),
                    ("I2C1_SDA", "/D1"),
                    ("PA0", "/ON_A"),
                    ("PA1", "/ON_B"),
                ],
            ),
            ("J1", "Connector:Plug", &[("1", "/C2"), ("2", "/D2")]),
            ("U2", CHIP, &[("SCL", "/C2"), ("SDA", "/D2")]),
            ("R1", "Device:R", &[("~", "/C2"), ("~", "/PULL_A")]),
            ("R2", "Device:R", &[("~", "/D2"), ("~", "/PULL_B")]),
            (
                "Q1",
                PMOS,
                &[("G", "/ON_A"), ("S", rails[0]), ("D", "/PULL_A")],
            ),
            (
                "Q2",
                PMOS,
                &[("G", "/ON_B"), ("S", rails[1]), ("D", "/PULL_B")],
            ),
            ("NT1", "Device:NetTie_2", &[("1", "/C1"), ("2", "/D2")]),
            ("NT2", "Device:NetTie_2", &[("1", "/D1"), ("2", "/C2")]),
        ])
    }

    #[test]
    fn pull_ups_switched_from_one_rail() {
        let b = switched_and_crossed(["+3V3", "+3V3"]);
        let i2c = I2cBuses::with_mcu(b.view(None), &PartClasses::of(&b), &McuPins::default());
        let pull_up = i2c.by_name("/C2+/D2").unwrap().pull_up.unwrap();
        let name = |p| b.part(p).designator.as_str();
        assert_eq!([name(pull_up.scl), name(pull_up.sda)], ["R1", "R2"]);
        assert_eq!(b.net(pull_up.rail).name, "+3V3");
        // Two rails, or a transistor to ground, are no pull-up pair
        for rails in [["+3V3", "+1V8"], ["GND", "GND"]] {
            let b = switched_and_crossed(rails);
            let i2c = I2cBuses::with_mcu(b.view(None), &PartClasses::of(&b), &McuPins::default());
            assert!(
                i2c.buses.iter().all(|bus| bus.pull_up.is_none()),
                "{rails:?}"
            );
        }
    }

    #[test]
    fn a_crossed_second_controller() {
        let b = switched_and_crossed(["+3V3", "+3V3"]);
        let classes = PartClasses::of(&b);
        let i2c = I2cBuses::with_mcu(b.view(None), &classes, &McuPins::default());
        assert_eq!(i2c.buses.len(), 2, "{:?}", i2c.buses);
        assert_eq!(i2c.direct_segments.len(), 1, "{:?}", i2c.buses);
        let segment = &i2c.direct_segments[0];
        assert_eq!(i2c.pull_ups(segment).len(), 1);
        let lines = i2c.segment_nets(segment).map(|nets| {
            nets.into_iter()
                .map(|n| b.net(n).name.as_str())
                .collect::<Vec<_>>()
        });
        for (line, expected) in lines.iter().zip([["/C2", "/D1"], ["/C1", "/D2"]]) {
            let mut line = line.clone();
            line.sort_unstable();
            assert_eq!(line, expected);
        }
        let physical = i2c.physical(&classes);
        assert_eq!(physical.len(), 1);
        assert_eq!(i2c.buses[physical[0]].name, "/C2+/D2");
    }

    #[test]
    fn what_a_chip_select_is() {
        let with = |more: &[(&'static str, &'static str)]| {
            let mut pins = vec![("SCL", "/CK"), ("SDA", "/DT")];
            pins.extend(more);
            on(&[
                ("U1", MCU, &[("PA0", "/CK"), ("PA1", "/DT"), ("PA2", "/S")]),
                ("U2", CHIP, &pins),
            ])
        };
        for pins in [
            &[("V_{SS}", "GND")][..],
            &[("CS", "+3V3")],
            &[("CS1", "/S"), ("CS2", "/T")],
            &[("CSP", "/S"), ("CSN", "/T")],
        ] {
            let (buses, notes) = with(pins);
            assert_eq!(buses, ["/CK+/DT"], "{pins:?} {notes:?}");
        }
        let (buses, notes) = with(&[("CS", "/S")]);
        assert!(buses.is_empty() && notes.len() == 1, "{buses:?} {notes:?}");
        // An MCU's chip select is of another interface than its SCL and SDA
        let (buses, _) = on(&[
            (
                "U1",
                MCU,
                &[("I2C1_SCL", "/CK"), ("I2C1_SDA", "/DT"), ("SPI1_NSS", "/S")],
            ),
            ("J1", CHIP, &[("1", "/CK"), ("2", "/DT"), ("3", "/S")]),
        ]);
        assert_eq!(buses, ["/CK+/DT"]);
    }

    #[test]
    fn names_made_from_pins() {
        const CK: &str = "Net-(U2-SCL)";
        const DT: &str = "Net-(U2-SDA)";
        let parts = |pins: &[(&str, &str)]| {
            board(&[
                ("U1", MCU, &[("PA0", CK), ("PA1", DT), ("PA2", "/S")]),
                ("U2", CHIP, pins),
            ])
        };
        let b = parts(&[("SCL", CK), ("SDA", DT)]);
        assert_eq!(
            found(&b, &McuPins::default()),
            (vec!["Net-(U2-I2C)".to_owned()], vec![])
        );
        let b = parts(&[("SCL", CK), ("SDA", DT), ("CS", "/S")]);
        let spi = mcu_pins(&b, &[(CK, &["SPI1.SCK"]), (DT, &["SPI1.MOSI"])]);
        assert_eq!(found(&b, &spi), (vec![], vec![]));
        assert_eq!(found(&b, &McuPins::default()).1.len(), 1);
        // The other function of a pin in the name does not make it SPI
        let (clock, data) = ("Net-(U2-SCL/SPC)", "Net-(U2-SDA/SDI)");
        let b = board(&[
            ("U1", MCU, &[("PA0", clock), ("PA1", data)]),
            ("U2", CHIP, &[("SCL/SPC", clock), ("SDA/SDI", data)]),
        ]);
        let i2c = mcu_pins(&b, &[(clock, &["I2C1.SCL"]), (data, &["I2C1.SDA"])]);
        assert_eq!(found(&b, &i2c).0.len(), 1);
    }

    #[test]
    fn a_sheet_named_for_spi() {
        for (clock, data) in [
            ("/SPI_I2C/CLOCK", "/SPI_I2C/DATA"),
            ("/SPI/CLOCK", "/SPI/DATA"),
        ] {
            let (buses, notes) = on(&[
                ("U1", MCU, &[("PA0", clock), ("PA1", data)]),
                ("U2", CHIP, &[("SCL", clock), ("SDA", data)]),
            ]);
            assert_eq!(buses.len(), 1, "{clock} {notes:?}");
        }
    }

    #[test]
    fn an_i2c_device_beside_an_spi_clock() {
        let (buses, notes) = on(&[
            ("U1", MCU, &[("PA0", "/CK"), ("PA1", "/DT")]),
            ("U2", CHIP, &[("SCL", "/CK"), ("SDA", "/DT")]),
            ("U3", CHIP, &[("SCK", "/CK"), ("SDI", "/DT")]),
        ]);
        assert!(buses.is_empty(), "{buses:?}");
        assert_eq!(
            notes,
            [
                "Nets /CK and /DT are not judged as an I2C bus: SCL and SDA of U2 are on them, and so is an SPI clock \
                 pin of U3"
            ]
        );
    }

    #[test]
    fn smbus() {
        let smbus = |clock, data| {
            on(&[
                ("U1", MCU, &[("PA0", "/SMB_CLK"), ("PA1", "/SMB_DAT")]),
                ("U2", CHIP, &[(clock, "/SMB_CLK"), (data, "/SMB_DAT")]),
            ])
        };
        let open = "Nets /SMB_CLK and /SMB_DAT are not judged as an I2C bus:";
        assert_eq!(
            smbus("SMBCLK", "SMBDAT"),
            (
                vec![],
                vec![format!("{open} the pins of U2 on them are named for SMBus")]
            )
        );
        assert_eq!(
            smbus("A", "B"),
            (vec![], vec![format!("{open} they are named for SMBus")])
        );
        // An SCL and an SDA pin settle it
        assert_eq!(
            smbus("SCL/SMBCLK", "SDA/SMBDAT"),
            (vec!["/SMB".to_owned()], vec![])
        );
    }

    #[test]
    fn crossed_pins() {
        let (buses, notes) = on(&[
            ("U1", CHIP, &[("SCL", "/A"), ("SDA", "/B")]),
            ("U2", CHIP, &[("SCL", "/A"), ("SDA", "/B")]),
            ("U3", CHIP, &[("SCL", "/B"), ("SDA", "/A")]),
        ]);
        assert_eq!(buses, ["/A+/B"]);
        assert_eq!(
            notes,
            [
                "Nets /B and /A are not judged as an I2C bus: U3 has SCL and SDA on them, and another part's pins put \
                 one of them on another bus"
            ]
        );
    }
}
