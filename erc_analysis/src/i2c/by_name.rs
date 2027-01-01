//! The I2C buses that net names state: `SCL` with `SDA` in the same place, or a clock word with a data word beside
//! `I2C`, in any case

use super::Lines;
use crate::names::base;
use erc_model::system::JOIN;
use std::collections::{BTreeMap, BTreeSet};

/// The pairs of nets that names make
#[derive(Debug, Default)]
pub(super) struct Named {
    /// In the order of their SCL nets, each net in one pair at most
    pub sure: Vec<Lines>,
    /// Pairs of a clock and a data net whose names leave it open whether they are I2C
    pub unsure: Vec<(Lines, Doubt)>,
}

/// Why the names of a clock and a data net do not make them an I2C bus
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Doubt {
    /// Only the sheet they are on is named for I2C (`/I2C/CLK`)
    Sheet,
    /// They are named for SMBus (`/SMB_CLK`)
    SmBus,
    /// Nobody named them: KiCad made the names from a pin's (`Net-(U1-SCL)`)
    Pin,
}

/// What the name of a clock line says, from the strongest statement to the weakest
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Style {
    /// `SCL`
    Scl,
    /// A clock word beside `I2C`
    I2cClock,
    Unsure(Doubt),
}

/// A name that a data line would have beside a clock line's name
struct Partner {
    style: Style,
    data: String,
    bus: String,
}

/// The clock words, each with the data words that go with it
const CLOCKS: [(&str, [&str; 2]); 2] = [("CLK", ["DAT", "DATA"]), ("CLOCK", ["DATA", "DAT"])];

/// The words of a name, in capitals and without the digits at their end
pub(super) fn words(name: &str) -> impl Iterator<Item = String> + '_ {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_uppercase)
}

/// `I2C1_CLK`, `IIC_CLK`, `I2CCLK`, `TWI_CLK`
pub(super) fn says_i2c(name: &str) -> bool {
    words(name).any(|w| w.starts_with("I2C") || w.starts_with("IIC") || w == "TWI")
}

/// `SMB_CLK`, `SMBCLK`, `SMBUS_DAT`
fn says_smbus(name: &str) -> bool {
    words(name).any(|w| w.starts_with("SMB"))
}

/// `/Sensors/Net-(U1-SCL)`: a name made from a pin's
pub(super) fn made_from_pin(name: &str) -> bool {
    name.rsplit('/').any(|part| part.starts_with("Net-("))
}

/// What a clock word in `name` says by the words beside it; `None` when nothing in the name is about I2C
fn clock_style(name: &str) -> Option<Style> {
    let own = base(name);
    if says_smbus(own) {
        Some(Style::Unsure(Doubt::SmBus))
    } else if says_i2c(own) {
        Some(Style::I2cClock)
    } else if says_i2c(name) {
        Some(Style::Unsure(Doubt::Sheet))
    } else {
        None
    }
}

/// `word`, which is in capitals, in the case of `like`
fn in_case_of(like: &str, word: &str) -> String {
    if like.bytes().any(|b| b.is_ascii_uppercase()) {
        word.to_owned()
    } else {
        word.to_ascii_lowercase()
    }
}

/// The names of the data lines that would make a bus with the clock line `name`
fn partners(name: &str) -> Vec<Partner> {
    // ASCII only, so that positions in it are positions in `name`
    let upper = name.to_ascii_uppercase();
    let mut out = Vec::new();
    let pin = made_from_pin(name);
    // `bus` stands in the bus's name where the clock word stood, unless the words beside it say I2C already
    let mut add = |at: usize, clock: &str, data: &str, bus: &str, style: Style| {
        let (prefix, rest) = name.split_at(at);
        let (word, suffix) = rest.split_at(clock.len());
        let bus = if says_i2c(base(&format!("{prefix}{suffix}"))) {
            ""
        } else {
            bus
        };
        // `/SCL_I2C1` is a line of `/I2C1`
        let joined = if bus.is_empty() && (prefix.is_empty() || prefix.ends_with('/')) {
            suffix.trim_start_matches('_')
        } else {
            suffix
        };
        let bus = collapse_underscores(&format!("{prefix}{bus}{joined}"));
        out.push(Partner {
            style: if pin {
                Style::Unsure(Doubt::Pin)
            } else {
                style
            },
            data: format!("{prefix}{}{suffix}", in_case_of(word, data)),
            bus: bus.trim_end_matches(['_', '-', '.', '/']).to_owned(),
        });
    };
    for (at, scl) in upper.match_indices("SCL") {
        add(at, scl, "SDA", "I2C", Style::Scl);
    }
    if let Some(style) = clock_style(name) {
        for (clock, data) in CLOCKS {
            for (at, _) in upper.match_indices(clock) {
                for word in data {
                    add(at, clock, word, "", style);
                }
            }
        }
    }
    out
}

/// The net with a name, and how early in the net's name it stands
type ByName = BTreeMap<String, (usize, usize)>;

/// How well two nets match, the best first: by what the clock's name says, whether the data line is written in another
/// case, how early in its net's name each half stands, and the order of the nets
type Fit = (Style, bool, usize, usize, usize, usize);

/// The buses that the names of `nets` state, each net by its position. Pin names pair the same way
/// ([`super::by_pins`]).
///
/// A net joined over a link has a name of each board (`/SCL = sensor/SCL`), and any of them can make the pair: the
/// first that does names the bus. Each net is in one pair at most. Where two SCL nets match one SDA net (lines crossed
/// at a connector), the SCL net that matches by its earlier name has it, and the other pairs by a later name or is no
/// bus.
pub(super) fn pairs(nets: &[&str]) -> Named {
    let (mut exact, mut any_case) = (ByName::new(), ByName::new());
    for (net, name) in nets.iter().enumerate() {
        for (rank, member) in name.split(JOIN).enumerate() {
            exact.entry(member.to_owned()).or_insert((net, rank));
            any_case
                .entry(member.to_ascii_uppercase())
                .or_insert((net, rank));
        }
    }
    let mut matches: BTreeMap<Fit, Lines> = BTreeMap::new();
    for (scl, name) in nets.iter().enumerate() {
        for (rank, member) in name.split(JOIN).enumerate() {
            for partner in partners(member) {
                let same_case = exact.get(&partner.data);
                let found = same_case.or_else(|| any_case.get(&partner.data.to_ascii_uppercase()));
                let Some(&(sda, sda_rank)) = found else {
                    continue;
                };
                // The two shorted over a link are no bus
                if sda == scl {
                    continue;
                }
                let fit = (partner.style, same_case.is_none(), rank, sda_rank, scl, sda);
                matches.entry(fit).or_insert(Lines {
                    name: partner.bus,
                    scl,
                    sda,
                });
            }
        }
    }
    let mut taken = BTreeSet::new();
    let mut out = Named::default();
    for ((style, ..), lines) in matches {
        if taken.contains(&lines.scl) || taken.contains(&lines.sda) {
            continue;
        }
        taken.extend([lines.scl, lines.sda]);
        match style {
            Style::Scl | Style::I2cClock => out.sure.push(lines),
            Style::Unsure(doubt) => out.unsure.push((lines, doubt)),
        }
    }
    out.sure.sort_by_key(|l| l.scl);
    out
}

fn collapse_underscores(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if !(c == '_' && out.ends_with('_')) {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(collapse_underscores("/I2C1__3V3"), "/I2C1_3V3");
        assert_eq!(collapse_underscores("/_I2C_"), "/_I2C_");
    }

    /// The pairs among `nets` as `bus: SCL net + SDA net`
    fn paired(nets: &[&str]) -> Vec<String> {
        let shown = |l: Lines| {
            let [scl, sda] = [l.scl, l.sda].map(|n| nets[n]);
            format!("{}: {scl} + {sda}", l.name)
        };
        pairs(nets).sure.into_iter().map(shown).collect()
    }

    #[test]
    fn lines_of_one_board() {
        assert_eq!(
            paired(&["/SDA1", "/SCL2", "/SCL1", "/SDA2", "/SCL_ALONE", "GND"]),
            ["/I2C2: /SCL2 + /SDA2", "/I2C1: /SCL1 + /SDA1"]
        );
    }

    #[test]
    fn a_bus_is_named_i2c_once() {
        assert_eq!(
            paired(&["/MCU/I2C_SCL", "/MCU/I2C_SDA", "/I2C2_SCL", "/I2C2_SDA"]),
            [
                "/MCU/I2C: /MCU/I2C_SCL + /MCU/I2C_SDA",
                "/I2C2: /I2C2_SCL + /I2C2_SDA"
            ]
        );
        assert_eq!(
            paired(&["/SCL_I2C1", "/SDA_I2C1"]),
            ["/I2C1: /SCL_I2C1 + /SDA_I2C1"]
        );
        assert_eq!(
            paired(&["I2C_INT.SCL", "I2C_INT.SDA"]),
            ["I2C_INT: I2C_INT.SCL + I2C_INT.SDA"]
        );
    }

    #[test]
    fn lines_in_any_case() {
        assert_eq!(paired(&["/scl", "/sda"]), ["/I2C: /scl + /sda"]);
        assert_eq!(
            paired(&["/Sens_Scl", "/Sens_SDA"]),
            ["/Sens_I2C: /Sens_Scl + /Sens_SDA"]
        );
        // The data line in the clock's own case goes first
        assert_eq!(
            paired(&["/scl", "/SDA", "/sda", "/SCL"]),
            ["/I2C: /scl + /sda", "/I2C: /SCL + /SDA"]
        );
        // `scl` in the sheet's name is not the clock
        assert_eq!(
            paired(&["/muscle/scl", "/muscle/sda"]),
            ["/muscle/I2C: /muscle/scl + /muscle/sda"]
        );
    }

    #[test]
    fn clock_and_data_words_beside_i2c() {
        assert_eq!(
            paired(&["/I2C1_CLK", "/I2C1_DAT", "/i2c2_clk", "/i2c2_data"]),
            [
                "/I2C1: /I2C1_CLK + /I2C1_DAT",
                "/i2c2: /i2c2_clk + /i2c2_data"
            ]
        );
        for nets in [
            ["/SPI1_CLK", "/SPI1_DAT"],
            ["/SD_CLK", "/SD_DAT"],
            ["/SWCLK", "/SWDAT"],
            ["/TWIN_CLK", "/TWIN_DAT"],
            ["/SCLK", "/SDATA"],
        ] {
            let found = pairs(&nets);
            assert!(
                found.sure.is_empty() && found.unsure.is_empty(),
                "{found:?}"
            );
        }
    }

    #[test]
    fn names_that_leave_it_open() {
        for (nets, doubt) in [
            (["/SMBCLK", "/SMBDAT"], Doubt::SmBus),
            (["/SMB_CLK", "/SMB_DATA"], Doubt::SmBus),
            (["/I2C/CLK", "/I2C/DAT"], Doubt::Sheet),
            (["Net-(U1-SCL)", "Net-(U1-SDA)"], Doubt::Pin),
            (["/A/Net-(U1-SCL)", "/A/Net-(U1-SDA)"], Doubt::Pin),
        ] {
            let found = pairs(&nets);
            assert!(found.sure.is_empty(), "{found:?}");
            let doubts: Vec<Doubt> = found.unsure.iter().map(|(_, d)| *d).collect();
            assert_eq!(doubts, [doubt], "{nets:?}");
        }
        // SMBus lines with the names of I2C lines are found as such
        assert_eq!(
            paired(&["/SMB_SCL", "/SMB_SDA"]),
            ["/SMB_I2C: /SMB_SCL + /SMB_SDA"]
        );
    }

    #[test]
    fn lines_joined_over_a_link() {
        let both = ["/SCL = sensor/SCL", "/SDA = sensor/SDA"];
        assert_eq!(
            paired(&both),
            ["/I2C: /SCL = sensor/SCL + /SDA = sensor/SDA"]
        );
        // The host names one of the two otherwise, or neither
        for nets in [
            ["/SCL = sensor/SCL", "/DATA = sensor/SDA"],
            ["/CLOCK = sensor/SCL", "/SDA = sensor/SDA"],
            ["/CLOCK = sensor/SCL", "/DATA = sensor/SDA"],
        ] {
            assert_eq!(
                paired(&nets),
                [format!("sensor/I2C: {} + {}", nets[0], nets[1])]
            );
        }
        // The module says nothing of I2C
        assert_eq!(
            paired(&["/SCL = sensor/IO1", "/SDA"]),
            ["/I2C: /SCL = sensor/IO1 + /SDA"]
        );
        assert!(paired(&["/SCL = sensor/IO1", "/IO2 = sensor/SDA"]).is_empty());
        assert!(paired(&["/SCL = /SDA = sensor/SCL"]).is_empty());
    }

    #[test]
    fn two_clocks_for_one_data_line() {
        // SDA goes to the wrong bus of the host: each host bus keeps its own data line
        assert_eq!(
            paired(&["/SCL1 = sensor/SCL", "/SCL2", "/SDA1", "/SDA2 = sensor/SDA"]),
            [
                "/I2C1: /SCL1 = sensor/SCL + /SDA1",
                "/I2C2: /SCL2 + /SDA2 = sensor/SDA"
            ]
        );
        // Without a data line of its own the first clock is no bus, in either order of the nets
        for nets in [
            ["/SCL1 = sensor/SCL", "/SCL2", "/SDA2 = sensor/SDA"],
            ["/SDA2 = sensor/SDA", "/SCL2", "/SCL1 = sensor/SCL"],
        ] {
            assert_eq!(paired(&nets), ["/I2C2: /SCL2 + /SDA2 = sensor/SDA"]);
        }
    }
}
