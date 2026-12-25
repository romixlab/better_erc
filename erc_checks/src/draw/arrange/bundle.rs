//! Pass 2: nets that travel together, as buses. Only related names make a bus: a run of indices (`XS0` to `XS3`), a
//! shared first or last word (`SPI_SCK`, `SPI_MOSI`; `EN_A`, `ISET_A`, `VSET_A`), or the signals of one known
//! interface (`INT_SCL`, `INT_SDA`, `INA_ALERT`). Of the nets that share a relation, those that reach the pair of
//! places most of them reach are one bus with taps (`SPI_SCK` and `SPI_MOSI` to two sheets, `SPI_MISO` to one of
//! them). Unrelated nets that merely reach the same blocks stay single wires: a bus of them would hide them.

use super::{Bundle, Settings, SheetNet};
use erc_analysis::bundle::{RELATIONS, Relation, bus_name, is_interface, key};
use std::collections::{BTreeMap, BTreeSet};

/// The sheet's ports as one place of a bundle: a bus to the ports runs to the sheet's edge
const PORTS: usize = usize::MAX;

pub(super) fn bundles(nets: &[SheetNet], s: &Settings) -> Vec<Bundle> {
    let places = |n: &SheetNet| -> BTreeSet<usize> {
        let ports = (n.ports > 0).then_some(PORTS);
        n.blocks.iter().copied().chain(ports).collect()
    };
    let mut left: BTreeSet<usize> = (0..nets.len())
        .filter(|i| nets[*i].joins > 0 && !nets[*i].terminals.is_empty())
        .collect();
    let mut out = Vec::new();
    for relation in RELATIONS {
        let mut by_key: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for i in &left {
            if let Some(k) = key(relation, &nets[*i].name) {
                by_key.entry(k).or_default().push(*i);
            }
        }
        for (k, members) in by_key {
            let mut pool = members;
            while pool.len() >= s.bus_members {
                let Some(taken) = best_pair(&pool, |i| places(&nets[i])) else {
                    break;
                };
                let names = || -> Vec<&str> { taken.iter().map(|i| &*nets[*i].name).collect() };
                if taken.len() < s.bus_members
                    || (relation == Relation::Interface && !is_interface(&k, &names()))
                {
                    break;
                }
                pool.retain(|i| !taken.contains(i));
                for i in &taken {
                    left.remove(i);
                }
                out.push(bundle(nets, taken, &places));
            }
        }
    }
    out.sort_by(|a, b| erc_model::natural_cmp(&a.name, &b.name));
    out
}

/// The members of `pool` that reach the pair of places most of them reach; the lowest pair on a tie
fn best_pair(pool: &[usize], places: impl Fn(usize) -> BTreeSet<usize>) -> Option<Vec<usize>> {
    let mut count: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for i in pool {
        let p: Vec<usize> = places(*i).into_iter().collect();
        for (k, a) in p.iter().enumerate() {
            for b in &p[k + 1..] {
                count.entry((*a, *b)).or_default().push(*i);
            }
        }
    }
    let most = count.values().map(Vec::len).max()?;
    count.into_values().find(|m| m.len() == most)
}

fn bundle(
    nets: &[SheetNet],
    mut members: Vec<usize>,
    places: &impl Fn(&SheetNet) -> BTreeSet<usize>,
) -> Bundle {
    members.sort_by(|a, b| erc_model::natural_cmp(&nets[*a].name, &nets[*b].name));
    let common = members
        .iter()
        .map(|i| places(&nets[*i]))
        .reduce(|a, b| a.intersection(&b).copied().collect())
        .unwrap_or_default();
    let names: Vec<&str> = members.iter().map(|i| nets[*i].name.as_str()).collect();
    Bundle {
        name: bus_name(&names),
        on_bus: members.iter().all(|i| nets[*i].on_bus),
        ports: common.contains(&PORTS),
        blocks: common.into_iter().filter(|p| *p != PORTS).collect(),
        nets: members,
    }
}

/// The nets a bus label or a bus sheet pin carries: `D[0..7]` is `D0` to `D7`, `{SDA SCL}` and `I2C{SDA SCL}` are
/// `SDA` and `SCL` (and `I2C.SDA`, `I2C.SCL`), a group member naming one of `aliases` stands for that alias's
/// members; empty for a net's own name
pub(super) fn members(label: &str, aliases: &[(String, Vec<String>)]) -> Vec<String> {
    if let Some(open) = group_open(label) {
        let Some(body) = label[open + 1..].strip_suffix('}') else {
            return Vec::new();
        };
        let prefix = &label[..open];
        let mut out = Vec::new();
        let alias = |m: &str| aliases.iter().find(|(name, _)| name == m);
        let words = body.split_whitespace().flat_map(|m| {
            alias(m).map_or_else(
                || vec![m],
                |(_, of)| of.iter().map(String::as_str).collect(),
            )
        });
        for m in words {
            // An alias's member is a net or a vector, never another alias
            let inner = members(m, &[]);
            let names = if inner.is_empty() {
                vec![m.to_owned()]
            } else {
                inner
            };
            for n in names {
                if !prefix.is_empty() {
                    out.push(format!("{prefix}.{n}"));
                }
                out.push(n);
            }
        }
        return out;
    }
    let Some((stem, rest)) = label.split_once('[') else {
        return Vec::new();
    };
    let Some(range) = rest.strip_suffix(']') else {
        return Vec::new();
    };
    let Some((a, b)) = range.split_once("..") else {
        return Vec::new();
    };
    let (Ok(a), Ok(b)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) else {
        return Vec::new();
    };
    const SPAN_MAX: u32 = 1024;
    let (lo, hi) = (a.min(b), a.max(b));
    if hi - lo > SPAN_MAX {
        return Vec::new();
    }
    (lo..=hi).map(|i| format!("{stem}{i}")).collect()
}

/// Where a group bus's `{` is: one not after `~`, `_` or `^`, which open text markup
fn group_open(label: &str) -> Option<usize> {
    let bytes = label.as_bytes();
    (0..bytes.len())
        .find(|i| bytes[*i] == b'{' && (*i == 0 || !matches!(bytes[*i - 1], b'~' | b'_' | b'^')))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(name: &str, blocks: &[usize]) -> SheetNet {
        SheetNet {
            name: name.to_owned(),
            terminals: vec![super::super::Terminal {
                block: blocks[0],
                at: erc_model::Pt::new(0, 0),
                side: erc_model::geometry::Dir::Left,
                flow: super::super::Flow::Both,
            }],
            blocks: blocks.to_vec(),
            ports: 0,
            places: blocks.len(),
            joins: 1,
            inside: 0,
            wired: Vec::new(),
            on_bus: false,
            label: None,
        }
    }

    fn names(nets: &[SheetNet]) -> Vec<String> {
        let s = Settings {
            places_max: 4,
            bus_members: 3,
            starts: 1,
            routed: 1,
            passes: 0,
            parts_max: 3,
            pins_max: 4,
            weights: draw_check::Weights {
                len: 1.0,
                bend: 1.0,
                cross: 1.0,
                cross_near: 1.0,
                step: 1,
            },
        };
        let mut out: Vec<String> = bundles(nets, &s).into_iter().map(|b| b.name).collect();
        out.sort();
        out
    }

    /// Related names make a bus; unrelated ones between the same blocks stay single wires
    #[test]
    fn only_related_names() {
        let nets: Vec<SheetNet> = [
            "XS0",
            "XS1",
            "XS2",
            "EN_A",
            "ISET_A",
            "VSET_A",
            "INT_SCL",
            "INT_SDA",
            "INA_ALERT",
            "A8_OE",
            "FT_RST",
            "SWAP_B",
            "DUT_RST",
            "JP201",
        ]
        .iter()
        .map(|n| net(n, &[0, 1]))
        .collect();
        assert_eq!(
            names(&nets),
            [
                "XS[0..2]",
                "{EN_A ISET_A VSET_A}",
                "{INA_ALERT INT_SCL INT_SDA}"
            ]
        );
    }

    /// An interface's roles each once: two I2C buses between the same blocks are not one bus
    #[test]
    fn interface_roles_once() {
        let nets: Vec<SheetNet> = ["P_SCL", "P_SDA", "Q_SCL", "Q_SDA"]
            .iter()
            .map(|n| net(n, &[0, 1]))
            .collect();
        assert!(names(&nets).is_empty());
        let spi: Vec<SheetNet> = ["METER_CS", "SPI_MISO", "SPI_MOSI", "SPI_SCK"]
            .iter()
            .map(|n| net(n, &[0, 1]))
            .collect();
        assert_eq!(names(&spi), ["{METER_CS SPI_MISO SPI_MOSI SPI_SCK}"]);
    }

    #[test]
    fn bus_members() {
        assert_eq!(members("D[0..2]", &[]), ["D0", "D1", "D2"]);
        assert_eq!(members("{SDA SCL}", &[]), ["SDA", "SCL"]);
        assert_eq!(members("I2C{SDA}", &[]), ["I2C.SDA", "SDA"]);
        assert!(members("~{RESET}", &[]).is_empty());
        assert!(members("XS0", &[]).is_empty());
        let aliases = [(
            "PAIR".to_owned(),
            vec!["D[0..1]".to_owned(), "EN".to_owned()],
        )];
        assert_eq!(members("{PAIR CLK}", &aliases), ["D0", "D1", "EN", "CLK"]);
        assert_eq!(members("A{PAIR}", &aliases)[..2], ["A.D0", "D0"]);
    }
}
