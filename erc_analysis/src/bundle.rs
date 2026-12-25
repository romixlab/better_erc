//! Nets that travel together: how their names are related, what a bus of them is called, and which way a pin drives.
//! The arrangement of a sheet (`TOOL-22`) and the block diagram (`VIEW-61`) read it.

use erc_model::EcadPinType;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Which way a signal runs through a pin, as its electrical type says
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flow {
    /// The block drives the net
    Out,
    /// The block reads the net
    In,
    /// Either, or the type does not say
    Both,
}

impl Flow {
    /// The flow of a pin of this electrical type
    pub fn of(t: EcadPinType) -> Flow {
        match t {
            EcadPinType::Output
            | EcadPinType::PowerOut
            | EcadPinType::OpenCollector
            | EcadPinType::OpenEmitter => Flow::Out,
            EcadPinType::Input | EcadPinType::PowerIn => Flow::In,
            _ => Flow::Both,
        }
    }
}

/// How a group of names is related, tried in this order
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    /// One stem with a run of indices: `XS0`, `XS1`
    Index,
    /// The signals of one known interface, each role once: `SCL`, `SDA`, `ALERT`
    Interface,
    /// The same first word: `SPI_SCK`, `SPI_MOSI`
    Prefix,
    /// The same last word: `EN_A`, `ISET_A`
    Suffix,
}

/// Every relation, in the order they are tried
pub const RELATIONS: [Relation; 4] = [
    Relation::Index,
    Relation::Interface,
    Relation::Prefix,
    Relation::Suffix,
];

/// A known interface: its name, the roles of its signals, and the roles of which one each is needed for it to be
/// the interface (a clock and its data)
struct Interface {
    name: &'static str,
    roles: &'static [&'static str],
    needs: &'static [&'static [&'static str]],
}

const INTERFACES: [Interface; 5] = [
    Interface {
        name: "SPI",
        roles: &[
            "SCK", "SCLK", "CLK", "MOSI", "MISO", "SDI", "SDO", "COPI", "CIPO", "CS", "NSS", "SS",
        ],
        needs: &[
            &["SCK", "SCLK", "CLK"],
            &["MOSI", "MISO", "SDI", "SDO", "COPI", "CIPO"],
        ],
    },
    Interface {
        name: "I2C",
        roles: &["SCL", "SDA", "ALERT", "SMBALERT", "INT", "IRQ"],
        needs: &[&["SCL"], &["SDA"]],
    },
    Interface {
        name: "UART",
        roles: &["TX", "RX", "TXD", "RXD", "RTS", "CTS"],
        needs: &[&["TX", "TXD"], &["RX", "RXD"]],
    },
    Interface {
        name: "SWD",
        roles: &["SWCLK", "SWDIO", "SWO", "NRST", "RST"],
        needs: &[&["SWCLK"], &["SWDIO"]],
    },
    Interface {
        name: "JTAG",
        roles: &["TCK", "TMS", "TDI", "TDO", "TRST", "NTRST"],
        needs: &[&["TCK"], &["TMS"]],
    },
];

/// Whether the names are one instance of the interface `interface`: each role once, and the roles it needs
pub fn is_interface(interface: &str, names: &[&str]) -> bool {
    let Some(i) = INTERFACES.iter().find(|i| i.name == interface) else {
        return false;
    };
    let roles: Vec<&str> = names.iter().filter_map(|n| role(i, n)).collect();
    let distinct: BTreeSet<&str> = roles.iter().copied().collect();
    distinct.len() == names.len()
        && i.needs
            .iter()
            .all(|any| any.iter().any(|r| distinct.contains(r)))
}

/// The role a name plays in an interface: the last of its words that is one of the interface's, as in `INT_SCL`
fn role(i: &Interface, name: &str) -> Option<&'static str> {
    let plain = plain(name);
    let words: Vec<&str> = words(&plain).collect();
    words
        .into_iter()
        .rev()
        .find_map(|w| i.roles.iter().copied().find(|r| r.eq_ignore_ascii_case(w)))
}

/// A name's words: split at `_`, `-` and `.`
fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split(['_', '-', '.']).filter(|w| !w.is_empty())
}

/// What a net's name groups by under a relation: `XS` of `XS3` by its index, `I2C` of `INT_SCL` by its interface,
/// `SPI` of `SPI_SCK` by its first word, `A` of `EN_A` by its last; `None` when the name has no such part
pub fn key(relation: Relation, name: &str) -> Option<String> {
    let plain = plain(name);
    let w: Vec<&str> = words(&plain).collect();
    match relation {
        Relation::Index => {
            let (stem, index) = split_index(&plain);
            (index.is_some() && !stem.is_empty() && !stem.ends_with('_')).then(|| stem.to_owned())
        }
        Relation::Interface => INTERFACES
            .iter()
            .find(|i| role(i, name).is_some())
            .map(|i| i.name.to_owned()),
        Relation::Prefix => (w.len() > 1).then(|| w[0].to_owned()),
        Relation::Suffix => (w.len() > 1).then(|| w[w.len() - 1].to_owned()),
    }
}

/// A name without KiCad's text markup: `~{XE0}` is `XE0`
fn plain(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '~' | '_' | '^') && chars.peek() == Some(&'{') {
            chars.next();
            continue;
        }
        if c == '}' {
            continue;
        }
        out.push(c);
    }
    out
}

/// A name's stem and its trailing index: `XS3` is `XS` and 3
fn split_index(name: &str) -> (&str, Option<u32>) {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let index = name[stem.len()..].parse().ok();
    (stem, index)
}

/// The bus that carries these nets, as KiCad names it: a vector `XS[0..3]` for one run of indices, else a group
/// `{SPI_MISO SPI_MOSI SPI_SCK}` with runs of indices as vectors in it
pub fn bus_name(names: &[&str]) -> String {
    let mut runs: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    let mut words: Vec<String> = Vec::new();
    for n in names {
        match split_index(n) {
            (stem, Some(i)) if !stem.is_empty() && !n.contains('{') => {
                runs.entry(stem).or_default().push(i);
            }
            _ => words.push((*n).to_owned()),
        }
    }
    for (stem, mut idx) in runs {
        idx.sort_unstable();
        idx.dedup();
        let mut start = 0;
        for k in 1..=idx.len() {
            if k < idx.len() && idx[k] == idx[k - 1] + 1 {
                continue;
            }
            let (a, b) = (idx[start], idx[k - 1]);
            words.push(if a == b {
                format!("{stem}{a}")
            } else {
                format!("{stem}[{a}..{b}]")
            });
            start = k;
        }
    }
    // A run sorts by its first member: `B_A[2..3]` before `B_A5`
    let first = |w: &str| match w.split_once('[') {
        Some((stem, rest)) if rest.contains("..") => {
            format!("{stem}{}", rest.split("..").next().unwrap_or(""))
        }
        _ => w.to_owned(),
    };
    words.sort_by(|a, b| erc_model::natural_cmp(&first(a), &first(b)));
    match words.as_slice() {
        [one] if one.contains('[') => one.clone(),
        _ => format!("{{{}}}", words.join(" ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_names() {
        assert_eq!(bus_name(&["XS0", "XS1", "XS2", "XS3"]), "XS[0..3]");
        assert_eq!(
            bus_name(&["SPI_SCK", "SPI_MOSI", "SPI_MISO"]),
            "{SPI_MISO SPI_MOSI SPI_SCK}"
        );
        assert_eq!(
            bus_name(&["B_A2", "B_A3", "B_A5", "B_B2"]),
            "{B_A[2..3] B_A5 B_B2}"
        );
        assert_eq!(
            bus_name(&["INT_SCL", "INT_SDA", "~{INA_ALERT}"]),
            "{INT_SCL INT_SDA ~{INA_ALERT}}"
        );
    }

    #[test]
    fn keys() {
        use Relation::*;
        assert_eq!(key(Prefix, "SPI_SCK").as_deref(), Some("SPI"));
        assert_eq!(key(Suffix, "EN_A").as_deref(), Some("A"));
        assert_eq!(key(Index, "XS3").as_deref(), Some("XS"));
        assert_eq!(key(Index, "~{XE0}").as_deref(), Some("XE"));
        assert_eq!(key(Interface, "INA_ALERT").as_deref(), Some("I2C"));
        assert_eq!(key(Interface, "METER_CS").as_deref(), Some("SPI"));
        assert_eq!(key(Index, "RESET"), None);
        assert_eq!(key(Prefix, "RESET"), None);
    }
}
