//! `eda/data`: the nets, which feature of which layer belongs to which of them, and the packages

use super::text::{Attributes, split_attributes};
use erc_model::layout::Side;
use std::collections::BTreeMap;

/// The most features put on a net, and the most nets, subnets and pins of packages
const LINKS_MAX: usize = 12_000_000;
const RECORDS_MAX: usize = 4_000_000;

/// The net of what is on no net
const NO_NET: &str = "$NONE$";

/// What a part of a net is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// The copper of a pin: its side, component and pin, each by its place in the component file
    Toeprint {
        side: Side,
        component: u32,
        pin: u32,
    },
    Via,
    /// A track or an area
    Copper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Subnet {
    /// By place in [`Eda::nets`]
    pub net: u32,
    pub part: Part,
}

/// Whether a pin goes through the board
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mounting {
    Surface,
    Through,
    Unknown,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Package {
    pub name: String,
    pub pins: Vec<Mounting>,
}

#[derive(Debug, Default)]
pub(super) struct Eda {
    /// The name of each net, empty for what is on no net
    pub nets: Vec<String>,
    pub subnets: Vec<Subnet>,
    pub packages: Vec<Package>,
    /// By layer name in small letters: each feature by its number with the subnet it belongs to, in order
    links: BTreeMap<String, Vec<(u32, u32)>>,
    /// Records that could not be read, and the line of the first one
    pub unread: usize,
    pub first_unread: Option<usize>,
    pub is_cut: bool,
}

impl Eda {
    /// The name of a net; `None` for one the file does not have, and for what is on no net
    pub fn net(&self, number: u32) -> Option<&str> {
        let name = self.nets.get(number as usize)?;
        Some(name.as_str()).filter(|n| !n.is_empty())
    }

    /// The features of a layer that belong to a net
    pub fn links(&self, layer: &str) -> Links<'_> {
        let of_layer = self.links.get(&layer.to_ascii_lowercase());
        Links {
            of_layer: of_layer.map_or(&[], Vec::as_slice),
            subnets: &self.subnets,
        }
    }

    /// Whether it puts any feature on a net at all
    pub fn has_links(&self) -> bool {
        self.links.values().any(|l| !l.is_empty())
    }
}

/// The features of one layer that belong to a net
#[derive(Clone, Copy)]
pub(super) struct Links<'e> {
    of_layer: &'e [(u32, u32)],
    subnets: &'e [Subnet],
}

impl Links<'_> {
    /// What a feature belongs to, by its number
    pub fn of(&self, feature: usize) -> Option<Subnet> {
        let feature = u32::try_from(feature).ok()?;
        let at = self.of_layer.binary_search_by_key(&feature, |(f, _)| *f);
        let (_, subnet) = self.of_layer.get(at.ok()?)?;
        self.subnets.get(*subnet as usize).copied()
    }
}

pub(super) fn read(text: &str) -> Eda {
    let mut out = Eda::default();
    let mut attributes = Attributes::default();
    let mut layers: Vec<Vec<(u32, u32)>> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut links = 0;
    for (at, line) in text.lines().map(str::trim).enumerate() {
        if attributes.take(line) || line.starts_with('#') {
            continue;
        }
        let (record, _) = split_attributes(line);
        let mut words = record.split_ascii_whitespace();
        let read = match words.next() {
            Some("LYR") => {
                names = words.map(str::to_ascii_lowercase).collect();
                layers = names.iter().map(|_| Vec::new()).collect();
                Some(())
            }
            Some("NET") => words.next().map(|name| {
                let name = if name == NO_NET { "" } else { name };
                out.nets.push(name.to_owned());
            }),
            Some("SNT") => read_subnet(&mut words, out.nets.len()).map(|s| out.subnets.push(s)),
            Some("FID") => {
                links += 1;
                read_link(&mut words, &mut layers, out.subnets.len())
            }
            Some("PKG") => words.next().map(|name| {
                out.packages.push(Package {
                    name: name.to_owned(),
                    pins: Vec::new(),
                });
            }),
            Some("PIN") => {
                let mounting = match words.nth(1) {
                    Some("S") => Mounting::Surface,
                    Some("T") => Mounting::Through,
                    _ => Mounting::Unknown,
                };
                out.packages.last_mut().map(|p| p.pins.push(mounting))
            }
            // Properties, outlines, groups of features
            _ => Some(()),
        };
        if read.is_none() {
            out.unread += 1;
            out.first_unread.get_or_insert(at + 1);
            // A net without a name and a part of it that is not known still count, for the numbers behind them
            match record.get(..3) {
                Some("NET") => out.nets.push(String::new()),
                Some("SNT") => out.subnets.push(Subnet {
                    net: last_index(out.nets.len()).unwrap_or(u32::MAX),
                    part: Part::Copper,
                }),
                _ => {}
            }
        }
        if links > LINKS_MAX || at > LINKS_MAX + RECORDS_MAX {
            out.is_cut = true;
            break;
        }
    }
    for (name, mut links) in names.into_iter().zip(layers) {
        links.sort_unstable();
        links.dedup_by_key(|(feature, _)| *feature);
        out.links.insert(name, links);
    }
    out
}

/// The place of the last of `count` records
fn last_index(count: usize) -> Option<u32> {
    u32::try_from(count.checked_sub(1)?).ok()
}

/// `SNT TOP side component pin`, `SNT VIA`, `SNT TRC`, `SNT PLN ...`
fn read_subnet<'t>(words: &mut impl Iterator<Item = &'t str>, nets: usize) -> Option<Subnet> {
    let net = last_index(nets)?;
    let part = match words.next()? {
        "TOP" => Part::Toeprint {
            side: match words.next()? {
                "T" => Side::Front,
                "B" => Side::Back,
                _ => return None,
            },
            component: words.next()?.parse().ok()?,
            pin: words.next()?.parse().ok()?,
        },
        "VIA" => Part::Via,
        _ => Part::Copper,
    };
    Some(Subnet { net, part })
}

/// `FID type layer feature`
fn read_link<'t>(
    words: &mut impl Iterator<Item = &'t str>,
    layers: &mut [Vec<(u32, u32)>],
    subnets: usize,
) -> Option<()> {
    let layer: usize = words.nth(1)?.parse().ok()?;
    let feature = words.next()?.parse().ok()?;
    let subnet = last_index(subnets)?;
    layers.get_mut(layer)?.push((feature, subnet));
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = "HDR any\nUNITS=MM\nLYR TOP drill bottom\n#@0 .net_type\nNET $NONE$ ;;ID=1\nSNT TRC\nFID C 0 5\n\
        NET /GND;0=1\n#NET 1\nSNT TOP B 3 1\nFID C 2 7\nFID H 1 0\nSNT VIA\nFID C 0 2\nFID H 1 4\nSNT PLN S E 0\nFID C 0 9\n\
        PKG SOT23 0.95 0 0 1 1;;ID=2\nPRP x 'y'\nPIN 1 S 0 0 0 E S\nPIN 2 T 0 0 0 E T\n";

    #[test]
    fn nets_and_what_belongs_to_them() {
        let eda = read(DATA);
        assert_eq!((eda.unread, eda.is_cut), (0, false));
        assert_eq!(
            (eda.net(0), eda.net(1), eda.net(2)),
            (None, Some("/GND"), None)
        );
        let top = eda.links("Top");
        let part = |feature| top.of(feature).map(|s| (s.net, s.part));
        assert_eq!(part(2), Some((1, Part::Via)));
        assert_eq!(part(9), Some((1, Part::Copper)));
        assert_eq!(part(5), Some((0, Part::Copper)));
        assert_eq!(part(3), None);
        let pin = Part::Toeprint {
            side: Side::Back,
            component: 3,
            pin: 1,
        };
        assert_eq!(eda.links("bottom").of(7).unwrap().part, pin);
        assert_eq!(eda.links("DRILL").of(0).unwrap().part, pin);
        assert_eq!(eda.links("other").of(0), None);
        assert_eq!(eda.packages[0].name, "SOT23");
        let pins = [Mounting::Surface, Mounting::Through];
        assert_eq!(eda.packages[0].pins, pins);
    }

    // Nets are known by their number, so one that cannot be read must not shift the others
    #[test]
    fn broken_records() {
        let eda = read(
            "LYR top\nFID C 0 1\nSNT VIA\nNET\nNET B\nSNT TOP X 0 0\nFID C 0 3\nFID C 8 3\nFID C 0\n",
        );
        assert_eq!(eda.net(1), Some("B"));
        assert_eq!(eda.unread, 6);
        assert_eq!(eda.first_unread, Some(2));
        assert_eq!(eda.links("top").of(3).unwrap().net, 1);
    }
}
