//! The I2C buses that no net name states, by the pins on the nets: a part with its SCL pin on one net and its SDA pin
//! on another.
//!
//! - The function chosen on a symbol's pin says what the pin is, else its name. A programmable part's pin with a list
//!   of functions (`PB6/I2C1_SCL`) can be I2C and says nothing.
//! - The pins of a part that serves SPI too (`SCL/SCLK` with `SDA/SDI`, or a chip select beside them) make a bus only
//!   when an MCU's pins on the nets can be SCL and SDA of one peripheral and the clock's can be no SPI clock.
//! - Nets named for SPI are no I2C bus.
//! - The nets have to lead to a second part. A device whose SCL and SDA are only pulled up is on no bus.
//! - A pair that stays open is not judged, and a note says why.

use super::by_name::{self, Doubt};
use super::{I2cBus, Lines, Recogniser};
use crate::graph::{net_parts, net_pins, part_nets};
use crate::names::{Interface, Signal, interface_signals, name_signals};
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
    /// pin as one of its names.
    fn part_claims(&self, part: PartId) -> Vec<(Pair, Role)> {
        let (mut nets, mut names) = (Vec::new(), Vec::new());
        let mut chip_select = false;
        for id in &self.board.part(part).pins {
            let pin = self.board.pin(*id);
            let (Some(net), Some(stated)) = (pin.net, self.stated(pin)) else {
                continue;
            };
            chip_select |= interface_signals([stated]).contains(&Signal::Cs);
            nets.push(net);
            names.push(stated.replace('/', JOIN));
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let found = by_name::pairs(&names);
        let serves_spi = |i: usize| {
            names[i]
                .split(JOIN)
                .flat_map(name_signals)
                .any(|s| s.interface() == Interface::Spi)
        };
        let sure = found.sure.into_iter().map(|l| {
            let role = if chip_select || serves_spi(l.scl) || serves_spi(l.sda) {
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

    /// What the symbol says a pin is: the function chosen on it, else its name. A programmable part's list of
    /// functions says only what the pin can be.
    fn stated<'p>(&self, pin: &'p PinInst) -> Option<&'p str> {
        match &pin.alt {
            Some(alt) => Some(alt),
            None if pin.name.contains('/') && self.classes.get(pin.part).is_programmable() => None,
            None => Some(&pin.name),
        }
    }

    fn verdict(&self, pair: Pair, by: &Claims, doubt: Option<Doubt>) -> Verdict {
        if self.named_for_spi(pair) {
            return Verdict::NoBus;
        }
        let claimants: BTreeSet<PartId> = by.values().flatten().copied().collect();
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

    /// `SPI1_CLK`, `MOSI`: a word of the name is for SPI. An `SCK` alone is not: some call an I2C clock so.
    fn named_for_spi(&self, pair: Pair) -> bool {
        [pair.0, pair.1].into_iter().any(|n| {
            self.board.net(n).name.split(JOIN).any(|name| {
                let data = name_signals(name)
                    .iter()
                    .any(|s| matches!(s, Signal::Mosi | Signal::Miso | Signal::SpiData));
                data || by_name::words(name).any(|w| w.ends_with("SPI"))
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
