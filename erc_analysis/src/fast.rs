//! The fast nets of a board in one place: clocks, differential pairs and the lines of parallel buses, each with what
//! told that it is fast, and the limits its interface sets on the tracks (NET-37).
//!
//! It adds no recogniser of its own. The lines come from [`crate::buses`], the clocks also from the outputs of the
//! clock parts, and a project can state the speed of a net. The board checks ask here and never by net names.

use crate::buses::{Interface, InterfaceKind, Interfaces, Line};
use crate::names::pair_halves;
use crate::power::Power;
use erc_model::{EcadPinType, NetId, PartId, PinId, View};
use std::collections::{BTreeMap, BTreeSet};

/// A net the project states to be at least this fast counts as fast, Hz
pub const STATED_FAST_HZ: f64 = 25e6;

/// nm in a thousandth of an inch, the unit of most layout guides
const MIL: f64 = 25_400.0;
const MM: f64 = 1_000_000.0;

/// What a fast net is on its interface
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// A clock or a strobe: every edge counts, all the time
    Clock,
    /// A line of a differential pair
    Pair,
    /// Data, address or control, sampled by a clock
    Data,
}

/// The fast links that set limits on their tracks
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Link {
    Usb2,
    Usb3,
    Pcie,
    Sata,
    Hdmi,
    DisplayPort,
    Sgmii,
    /// The pairs between an Ethernet PHY and its magnetics or jack
    Mdi,
    Mipi,
    /// RGMII and GMII
    Rgmii,
    /// RMII and MII
    Rmii,
    Ddr,
    Sd,
    Qspi,
    /// SPI, I2S and debug: slow enough to need no matching, with edges as fast as any other output's
    Slow,
    /// The output of an oscillator, a clock generator or a clock buffer
    Clock,
    /// A pair or a net that nothing tells more of
    Other,
}

/// A figure of a layout guide, with the document it is from
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    pub value: f64,
    pub source: &'static str,
}

/// What an interface asks of its tracks; `None` where no document at hand sets a limit
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    /// Ω, of a pair between its two lines
    pub pair_ohms: Option<Limit>,
    /// Ω, of a single line
    pub line_ohms: Option<Limit>,
    /// The most the two lines of a pair may differ in length, nm
    pub pair_skew: Option<Limit>,
    /// The most the lines of a group may differ in length, nm
    pub group_skew: Option<Limit>,
    /// The longest track, nm
    pub length: Option<Limit>,
}

const SPRAAR7: &str = "TI SPRAAR7J, High-Speed Interface Layout Guidelines, tables A-1 to A-7";
const DP83867: &str =
    "TI SNLS484J, DP83867IR, 9.2.2.1.1 RGMII Layout Guidelines and 9.2.2.2.1 MDI Layout Guidelines";
const DP83848: &str = "TI SNLS266E, DP83848C, 7.2.2.1.2 Recommended Maximum Trace Length";
const AN5419: &str = "ST AN5419, High speed signal layout, SDMMC and Octo-SPI";
const SDRAM: &str = "Microchip SDRAM hardware aspects, after Micron TN-46-14";

const fn limit(value: f64, source: &'static str) -> Option<Limit> {
    Some(Limit { value, source })
}

impl Link {
    pub fn name(self) -> &'static str {
        match self {
            Link::Usb2 => "USB 2.0",
            Link::Usb3 => "USB 3",
            Link::Pcie => "PCIe",
            Link::Sata => "SATA",
            Link::Hdmi => "HDMI",
            Link::DisplayPort => "DisplayPort",
            Link::Sgmii => "SGMII",
            Link::Mdi => "Ethernet MDI",
            Link::Mipi => "MIPI",
            Link::Rgmii => "RGMII",
            Link::Rmii => "RMII",
            Link::Ddr => "DDR",
            Link::Sd => "SD/eMMC",
            Link::Qspi => "QSPI",
            Link::Slow => "serial",
            Link::Clock => "clock",
            Link::Other => "a fast link",
        }
    }

    /// The limits of the interface, each with its source
    pub fn limits(self) -> Limits {
        let none = Limits::default();
        let pairs = |ohms: f64, skew: f64, length: Option<Limit>| Limits {
            pair_ohms: limit(ohms, SPRAAR7),
            pair_skew: limit(skew * MIL, SPRAAR7),
            length,
            ..none
        };
        match self {
            Link::Usb2 => pairs(90.0, 50.0, limit(12_000.0 * MIL, SPRAAR7)),
            Link::Usb3 => pairs(90.0, 5.0, limit(3_500.0 * MIL, SPRAAR7)),
            Link::Pcie => pairs(100.0, 5.0, limit(4_700.0 * MIL, SPRAAR7)),
            Link::Sata => pairs(100.0, 5.0, limit(3_500.0 * MIL, SPRAAR7)),
            Link::Hdmi => pairs(100.0, 5.0, limit(4_000.0 * MIL, SPRAAR7)),
            Link::Sgmii => pairs(95.0, 5.0, limit(7_500.0 * MIL, SPRAAR7)),
            Link::Mipi => Limits {
                pair_ohms: limit(100.0, SPRAAR7),
                length: limit(10_000.0 * MIL, SPRAAR7),
                ..none
            },
            Link::Mdi => Limits {
                pair_ohms: limit(100.0, DP83867),
                ..none
            },
            Link::Rgmii => Limits {
                line_ohms: limit(50.0, DP83867),
                group_skew: limit(60.0 * MIL, DP83867),
                length: limit(6_000.0 * MIL, DP83867),
                ..none
            },
            Link::Rmii => Limits {
                line_ohms: limit(50.0, DP83848),
                group_skew: limit(2_000.0 * MIL, DP83848),
                length: limit(6_000.0 * MIL, DP83848),
                ..none
            },
            Link::Ddr => Limits {
                pair_skew: limit(20.0 * MIL, SDRAM),
                group_skew: limit(50.0 * MIL, SDRAM),
                ..none
            },
            Link::Sd | Link::Qspi => Limits {
                line_ohms: limit(50.0, AN5419),
                group_skew: limit(10.0 * MM, AN5419),
                length: limit(120.0 * MM, AN5419),
                ..none
            },
            Link::DisplayPort | Link::Slow | Link::Clock | Link::Other => none,
        }
    }

    /// Whether its data is fast too; of a slow bus only the clock counts, for its edges
    pub fn is_fast(self) -> bool {
        self != Link::Slow
    }
}

/// What told that a net is fast
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// It is this line of an interface of the board (`REF_CLK` of `ETH`)
    Line {
        interface: Option<String>,
        signal: String,
    },
    /// The output pin of a clock part drives it
    ClockPart(PinId),
    /// The part data names this pin of a PHY or a transformer as a line of an Ethernet pair
    Ethernet(PinId),
    /// The project file states its speed, Hz
    Stated(f64),
}

/// A fast net
#[derive(Clone, Debug, PartialEq)]
pub struct FastNet {
    pub net: NetId,
    pub role: Role,
    pub link: Link,
    pub why: Why,
}

impl FastNet {
    /// Why it counts as fast, for a message: `the line REF_CLK of ETH (RMII)`
    pub fn reason(&self, board: &erc_model::Board) -> String {
        match &self.why {
            Why::Line { interface, signal } => match interface {
                Some(name) => format!("the line {signal} of {name} ({})", self.link.name()),
                None => format!("the line {signal} of {}", self.link.name()),
            },
            Why::ClockPart(pin) => format!("the clock from {}", board.pin_name(*pin)),
            Why::Ethernet(pin) => format!("the Ethernet pair at {}", board.pin_name(*pin)),
            Why::Stated(hz) => format!("{} MHz by the project file", hz / 1e6),
        }
    }
}

/// The two nets of a differential pair. A pair with parts in series has one of these on each side of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastPair {
    pub positive: NetId,
    pub negative: NetId,
    pub link: Link,
}

/// Lines that one clock or strobe samples, which have to arrive together
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// As the interface and the part of it are called: `ETH transmit`, `DDR byte 0`
    pub name: String,
    pub link: Link,
    /// The clock or strobe; of a differential one its positive line
    pub clock: Option<NetId>,
    /// The other lines
    pub lines: Vec<NetId>,
}

/// What a fast net belongs to, so that what is the same on all lines of a bus is said once
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bundle<'a> {
    /// The interface of this name
    Interface(Link, &'a str),
    /// The lines of an interface without a name that one clock samples, by index in [`FastNets::groups`]
    Group(usize),
    /// A differential pair, by the lower of its two nets
    Pair(NetId),
    Net(NetId),
}

/// The fast nets of a board
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FastNets {
    nets: BTreeMap<NetId, FastNet>,
    pub pairs: Vec<FastPair>,
    pub groups: Vec<Group>,
}

/// What the fast nets are found from
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    pub view: View<'a>,
    pub interfaces: &'a Interfaces,
    pub power: &'a Power,
    /// The oscillators, clock generators and clock buffers
    pub clock_parts: &'a [PartId],
    /// The pairs between the Ethernet PHYs and their jacks, positive line first: the pin and the nets of each line
    pub ethernet: &'a [[(PinId, BTreeSet<NetId>); 2]],
    /// The speeds the project states, Hz
    pub stated: &'a BTreeMap<NetId, f64>,
}

impl FastNets {
    pub fn of(inputs: Inputs) -> FastNets {
        let mut out = FastNets::default();
        for lines in inputs.ethernet {
            out.ethernet(&inputs, lines);
        }
        for interface in &inputs.interfaces.interfaces {
            out.interface(&inputs, interface);
        }
        out.clocks(&inputs);
        for (net, hz) in inputs
            .stated
            .iter()
            .filter(|(_, hz)| **hz >= STATED_FAST_HZ)
        {
            out.add(FastNet {
                net: *net,
                role: Role::Data,
                link: Link::Other,
                why: Why::Stated(*hz),
            });
        }
        out.pairs_by_name(inputs.view.board);
        out
    }

    pub fn get(&self, net: NetId) -> Option<&FastNet> {
        self.nets.get(&net)
    }

    /// In the order of the board's nets
    pub fn iter(&self) -> impl Iterator<Item = &FastNet> {
        self.nets.values()
    }

    /// The clocks and strobes, those of slow buses included
    pub fn clocks_iter(&self) -> impl Iterator<Item = &FastNet> {
        self.iter().filter(|n| n.role == Role::Clock)
    }

    /// The pair a net is a line of
    pub fn pair_of(&self, net: NetId) -> Option<&FastPair> {
        let mut pairs = self.pairs.iter();
        pairs.find(|p| p.positive == net || p.negative == net)
    }

    /// The bus a net is a line of, else its pair, else the net alone
    pub fn bundle_of(&self, net: NetId) -> Bundle<'_> {
        let pair = self.pair_of(net).map(|p| p.positive.min(p.negative));
        let net = pair.unwrap_or(net);
        if let Some(fast) = self.get(net)
            && let Why::Line {
                interface: Some(name),
                ..
            } = &fast.why
        {
            return Bundle::Interface(fast.link, name);
        }
        let has = |g: &Group| g.clock == Some(net) || g.lines.contains(&net);
        match (self.groups.iter().position(has), pair) {
            (Some(group), _) => Bundle::Group(group),
            (None, Some(pair)) => Bundle::Pair(pair),
            (None, None) => Bundle::Net(net),
        }
    }

    /// The first that says something of a net stays: the interfaces know more than a clock part's pin
    fn add(&mut self, fast: FastNet) {
        self.nets.entry(fast.net).or_insert(fast);
    }

    /// A net is of one pair: the first that is found with it
    fn add_pair(&mut self, pair: FastPair) {
        if self.pair_of(pair.positive).is_none() && self.pair_of(pair.negative).is_none() {
            self.pairs.push(pair);
        }
    }

    fn ethernet(&mut self, inputs: &Inputs, lines: &[(PinId, BTreeSet<NetId>); 2]) {
        for (pin, nets) in lines {
            for net in nets {
                self.add(FastNet {
                    net: *net,
                    role: Role::Pair,
                    link: Link::Mdi,
                    why: Why::Ethernet(*pin),
                });
            }
        }
        let halves = lines
            .each_ref()
            .map(|(_, nets)| nets.iter().copied().collect::<Vec<_>>());
        for (positive, negative) in paired(inputs.view.board, &halves) {
            self.add_pair(FastPair {
                positive,
                negative,
                link: Link::Mdi,
            });
        }
    }

    fn interface(&mut self, inputs: &Inputs, interface: &Interface) {
        let board = inputs.view.board;
        let lines: Vec<&Line> = interface
            .lines
            .iter()
            .filter(|l| !inputs.power.is_power_net(l.net))
            .collect();
        let Some(link) = link_of(inputs, interface) else {
            return;
        };
        let pairs = pairs_of(board, &lines, link);
        let paired: BTreeSet<NetId> = pairs
            .iter()
            .flat_map(|p| [p.positive, p.negative])
            .collect();
        for line in &lines {
            let role = if is_clock(&line.signal) {
                Role::Clock
            } else if paired.contains(&line.net) {
                Role::Pair
            } else {
                Role::Data
            };
            if role == Role::Clock || (link.is_fast() && !is_static(&line.signal)) {
                self.add(FastNet {
                    net: line.net,
                    role,
                    link,
                    why: Why::Line {
                        interface: interface.name.clone(),
                        signal: line.signal.clone(),
                    },
                });
            }
        }
        for pair in pairs {
            self.add_pair(pair);
        }
        self.groups.extend(groups_of(interface, &lines, link));
    }

    /// The pairs among the clocks of clock parts and the nets of a stated speed: nothing but their names tells of them
    fn pairs_by_name(&mut self, board: &erc_model::Board) {
        let alone =
            |n: &&FastNet| !matches!(n.why, Why::Line { .. }) && self.pair_of(n.net).is_none();
        let nets: Vec<(NetId, Link)> = self.iter().filter(alone).map(|n| (n.net, n.link)).collect();
        let names: Vec<&str> = nets.iter().map(|n| board.net(n.0).name.as_str()).collect();
        for found in pair_halves(&names).0 {
            let ((positive, link), (negative, _)) = (nets[found.pos], nets[found.neg]);
            for net in [positive, negative] {
                if let Some(fast) = self.nets.get_mut(&net).filter(|n| n.role == Role::Data) {
                    fast.role = Role::Pair;
                }
            }
            self.pairs.push(FastPair {
                positive,
                negative,
                link,
            });
        }
    }

    fn clocks(&mut self, inputs: &Inputs) {
        let board = inputs.view.board;
        for part in inputs.clock_parts {
            for pin in &board.part(*part).pins {
                let p = board.pin(*pin);
                let drives = matches!(
                    p.etype.get(),
                    Some(EcadPinType::Output | EcadPinType::TriState)
                );
                let Some(net) = p.net.filter(|n| drives && !inputs.power.is_power_net(*n)) else {
                    continue;
                };
                if board.net(net).pins.len() > 1 {
                    self.add(FastNet {
                        net,
                        role: Role::Clock,
                        link: Link::Clock,
                        why: Why::ClockPart(*pin),
                    });
                }
            }
        }
    }
}

/// The link an interface is; `None` for one without fast edges
fn link_of(inputs: &Inputs, interface: &Interface) -> Option<Link> {
    Some(match interface.kind {
        InterfaceKind::Spi | InterfaceKind::I2s | InterfaceKind::Debug => Link::Slow,
        InterfaceKind::Qspi => Link::Qspi,
        InterfaceKind::Usb => Link::Usb2,
        InterfaceKind::Sd => Link::Sd,
        InterfaceKind::Mipi => Link::Mipi,
        InterfaceKind::Ddr => Link::Ddr,
        InterfaceKind::Rmii => {
            // Only RGMII and GMII have a transmit clock the controller drives and four data lines
            let has = |s: &str| interface.lines.iter().any(|l| l.signal == s);
            let gigabit = has("TX_CTL") || has("RX_CTL") || has("TXD4");
            if gigabit { Link::Rgmii } else { Link::Rmii }
        }
        InterfaceKind::HighSpeed => lanes(inputs, interface),
        InterfaceKind::Uart
        | InterfaceKind::Rs485
        | InterfaceKind::Can
        | InterfaceKind::Lin
        | InterfaceKind::OneWire
        | InterfaceKind::Mdio => return None,
    })
}

/// What the lanes of a gigabit link are, by the words of their nets and of the pins on them
fn lanes(inputs: &Inputs, interface: &Interface) -> Link {
    const WORDS: &[(Link, &[&str])] = &[
        (Link::Usb3, &["SSTX", "SSRX", "USB3", "USBSS"]),
        (Link::Pcie, &["PCIE", "PERP", "PERN", "PETP", "PETN", "PEX"]),
        (Link::Sata, &["SATA"]),
        (Link::Hdmi, &["HDMI", "TMDS"]),
        (Link::DisplayPort, &["DISPLAYPORT", "EDP"]),
        (Link::Sgmii, &["SGMII", "QSGMII"]),
        (
            Link::Mdi,
            &["MDI", "TRD", "BIDA", "BIDB", "BIDC", "BIDD", "ETH"],
        ),
    ];
    let board = inputs.view.board;
    let mut names: Vec<String> = interface.name.iter().map(|n| n.to_uppercase()).collect();
    for line in &interface.lines {
        names.push(board.net(line.net).name.to_uppercase());
        let pins = line.pins.iter();
        names.extend(pins.map(|p| board.pin(*p).name.to_uppercase()));
    }
    let says = |words: &[&str]| {
        names.iter().any(|name| {
            let mut parts = name.split(|c: char| !c.is_ascii_alphanumeric());
            parts.any(|part| words.iter().any(|w| part.starts_with(w)))
        })
    };
    let found = WORDS.iter().find(|(_, words)| says(words));
    found.map_or(Link::Other, |(link, _)| *link)
}

/// The signal without its sign: `CLK` of `CLK+`, `DQS0` of `DQS0#`
fn unsigned(signal: &str) -> &str {
    signal.trim_end_matches(['+', '-', '#'])
}

/// The name without the number behind it
fn stem(signal: &str) -> &str {
    unsigned(signal).trim_end_matches(|c: char| c.is_ascii_digit())
}

fn is_clock(signal: &str) -> bool {
    matches!(
        stem(signal),
        "SCK"
            | "CLK"
            | "CK"
            | "BCLK"
            | "MCLK"
            | "TX_CLK"
            | "RX_CLK"
            | "REF_CLK"
            | "REFCLK"
            | "SWCLK"
            | "TCK"
            | "DQS"
            | "LDQS"
            | "UDQS"
    )
}

/// Lines that change once in a while: chip selects, resets, detects
fn is_static(signal: &str) -> bool {
    matches!(
        stem(signal),
        "CS" | "CD" | "WP" | "RST" | "RESET" | "CKE" | "ODT" | "COL" | "ZQ" | "VREF" | "INT"
    )
}

/// The pairs among the lines of an interface: by the signs of their signals, and where a signal is on several nets
/// (parts in series), by the names of those nets
fn pairs_of(board: &erc_model::Board, lines: &[&Line], link: Link) -> Vec<FastPair> {
    let mut halves: BTreeMap<&str, [Vec<NetId>; 2]> = BTreeMap::new();
    let has_hash = |signal: &str| lines.iter().any(|l| l.signal == format!("{signal}#"));
    for line in lines {
        let half = match line.signal.chars().last() {
            Some('+') => 0,
            Some('-' | '#') => 1,
            _ if has_hash(&line.signal) => 0,
            _ => continue,
        };
        halves.entry(unsigned(&line.signal)).or_default()[half].push(line.net);
    }
    let pairs = halves.values().flat_map(|halves| paired(board, halves));
    let pair = |(positive, negative)| FastPair {
        positive,
        negative,
        link,
    };
    pairs.map(pair).collect()
}

/// Which nets of the positive line go with which of the negative one, where parts in series make several of each: by
/// the names of the nets
fn paired(board: &erc_model::Board, [positive, negative]: &[Vec<NetId>; 2]) -> Vec<(NetId, NetId)> {
    let found = if let ([p], [n]) = (&positive[..], &negative[..]) {
        vec![(*p, *n)]
    } else {
        let nets: Vec<NetId> = positive.iter().chain(negative).copied().collect();
        let names: Vec<&str> = nets.iter().map(|n| board.net(*n).name.as_str()).collect();
        let pairs = pair_halves(&names).0;
        pairs.iter().map(|p| (nets[p.pos], nets[p.neg])).collect()
    };
    found.into_iter().filter(|(p, n)| p != n).collect()
}

/// The lines that one clock samples
fn groups_of(interface: &Interface, lines: &[&Line], link: Link) -> Vec<Group> {
    let title = interface.name.as_deref().unwrap_or(link.name());
    let number = |signal: &str| -> Option<u32> { signal[stem(signal).len()..].parse().ok() };
    let pick = |wanted: &dyn Fn(&str) -> bool| -> Vec<NetId> {
        let on = lines.iter().filter(|l| wanted(&l.signal));
        let nets: BTreeSet<NetId> = on.map(|l| l.net).collect();
        nets.into_iter().collect()
    };
    let group = |part: &str, clock: &dyn Fn(&str) -> bool, wanted: &dyn Fn(&str) -> bool| Group {
        name: format!("{title}{}{part}", if part.is_empty() { "" } else { " " }),
        link,
        clock: pick(&|s| !s.ends_with(['-', '#']) && clock(s))
            .first()
            .copied(),
        lines: pick(&|s| !is_clock(s) && !is_static(s) && wanted(s)),
    };
    let any = |_: &str| true;
    let out = match link {
        Link::Rgmii => vec![
            group("transmit", &|s| s == "TX_CLK", &|s| s.starts_with("TX")),
            group("receive", &|s| s == "RX_CLK", &|s| s.starts_with("RX")),
        ],
        Link::Rmii | Link::Sd | Link::Qspi => vec![group("", &is_clock, &any)],
        Link::Ddr => {
            let bytes: BTreeSet<u32> = lines
                .iter()
                .filter(|l| stem(&l.signal) == "DQ")
                .filter_map(|l| Some(number(&l.signal)? / 8))
                .collect();
            let mut out: Vec<Group> = bytes
                .into_iter()
                .map(|byte| {
                    let strobe = |s: &str| match stem(s) {
                        "DQS" => number(unsigned(s)).unwrap_or(0) == byte,
                        "LDQS" => byte == 0,
                        "UDQS" => byte == 1,
                        _ => false,
                    };
                    let of_byte = |s: &str| match stem(s) {
                        "DQ" => number(s).is_some_and(|n| n / 8 == byte),
                        "DM" | "DQM" => number(s).unwrap_or(0) == byte,
                        "LDM" | "LDQM" => byte == 0,
                        "UDM" | "UDQM" => byte == 1,
                        _ => false,
                    };
                    group(&format!("byte {byte}"), &strobe, &of_byte)
                })
                .collect();
            let is_data = |s: &str| {
                matches!(
                    stem(s),
                    "DQ" | "DM" | "DQM" | "LDM" | "LDQM" | "UDM" | "UDQM"
                )
            };
            out.push(group(
                "address and command",
                &|s| matches!(stem(s), "CK" | "CLK"),
                &|s| !is_data(s),
            ));
            out
        }
        _ => Vec::new(),
    };
    out.into_iter().filter(|g| g.lines.len() > 1).collect()
}
