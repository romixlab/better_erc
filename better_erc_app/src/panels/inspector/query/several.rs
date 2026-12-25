//! What several selected items come to: the parts by class and value, and the net their pins share.

use super::Brief;
use better_erc::workspace::query::Named;
use std::collections::BTreeMap;

/// What several items come to
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Sums {
    /// The parts by class and value, the most frequent first; empty where every part is another
    pub parts: Vec<(String, Vec<Named>)>,
    /// The one net that all of the selected pins are on
    pub shared: Option<Named>,
    /// Two pins or more are selected and nothing else, and not on one net
    pub is_apart: bool,
}

impl Sums {
    pub(super) fn of(briefs: &[Brief]) -> Sums {
        let mut by_value: BTreeMap<&str, Vec<Named>> = BTreeMap::new();
        for part in briefs.iter().filter(|b| b.kind == "part") {
            let same = by_value.entry(&part.about).or_default();
            same.push(part.named.clone());
        }
        let mut parts: Vec<(String, Vec<Named>)> = by_value
            .into_iter()
            .map(|(value, parts)| (value.to_owned(), parts))
            .collect();
        parts.sort_by_key(|(_, parts)| std::cmp::Reverse(parts.len()));
        if parts.iter().all(|(_, parts)| parts.len() == 1) {
            parts.clear();
        }
        let is_pins = briefs.len() > 1 && briefs.iter().all(|b| b.kind == "pin");
        let first = briefs.first().and_then(|b| b.net.as_ref());
        let is_shared =
            is_pins && first.is_some() && briefs.iter().all(|b| b.net.as_ref() == first);
        Sums {
            parts,
            shared: first.filter(|_| is_shared).cloned(),
            is_apart: is_pins && !is_shared,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brief(kind: &'static str, name: &str, about: &str, net: Option<&str>) -> Brief {
        let named = |name: &str, item: &str| Named {
            item: format!("p:b/{item}").parse().unwrap(),
            name: name.to_owned(),
        };
        Brief {
            named: named(name, name),
            members: Vec::new(),
            kind,
            about: about.to_owned(),
            net: net.map(|net| named(net, &format!("net:{net}"))),
        }
    }

    #[test]
    fn parts_come_by_value_the_most_frequent_first() {
        let briefs = [
            brief("part", "C1", "capacitor 1u", None),
            brief("part", "R1", "resistor 10k", None),
            brief("part", "R2", "resistor 10k", None),
        ];
        let sums = Sums::of(&briefs);
        let lines: Vec<(&str, usize)> = { &sums.parts }
            .iter()
            .map(|(value, parts)| (value.as_str(), parts.len()))
            .collect();
        assert_eq!(lines, [("resistor 10k", 2), ("capacitor 1u", 1)]);
        assert_eq!(Sums::of(&briefs[..2]).parts, []);
    }

    #[test]
    fn pins_share_a_net_or_do_not() {
        let pin = |name, net| brief("pin", name, "", net);
        let same = Sums::of(&[pin("U1.1", Some("SDA")), pin("U2.5", Some("SDA"))]);
        assert_eq!(same.shared.map(|n| n.name).as_deref(), Some("SDA"));
        let apart = Sums::of(&[pin("U1.1", Some("SDA")), pin("U2.5", None)]);
        assert!(apart.is_apart && apart.shared.is_none());
        let open = Sums::of(&[pin("U1.1", None), pin("U2.5", None)]);
        assert!(open.is_apart, "no net is not one net");
    }
}
