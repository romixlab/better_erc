//! The nets a drawn bus carries.

use super::drawn::OnSheet;
use crate::workspace::query::Named;
use erc_model::bus::Bus;
use erc_model::geometry::{DrawnWire, Segment};
use erc_model::{LabelKind, NetId, Pt, SheetId};
use std::collections::{BTreeSet, HashMap};

/// The nets a bus carries
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BusFacts {
    /// The labels and sheet pins that name it (`D[0..7]`), each once
    pub names: Vec<String>,
    /// The aliases in those names with what they stand for
    pub aliases: Vec<(String, Vec<String>)>,
    pub members: Vec<BusMember>,
}

/// A line of a bus
#[derive(Clone, Debug, PartialEq)]
pub struct BusMember {
    /// `D3`
    pub name: String,
    /// `None` for a name that no net has
    pub net: Option<Named>,
}

/// Whether two lines meet: an end of one is on the other
fn meet(a: &Segment, b: &Segment) -> bool {
    a.contains(b.a) || a.contains(b.b) || b.contains(a.a) || b.contains(a.b)
}

impl OnSheet<'_> {
    /// The bus that a label or a sheet pin names; `None` for one that names a net
    pub(super) fn bus_named(&self, name: &str, at: Pt) -> Option<BusFacts> {
        Bus::parse(name)?;
        Some(self.bus(Segment::new(at, at), &[name]))
    }

    /// The bus that `line` touches, with the lines of all that name it
    pub(super) fn bus(&self, line: Segment, names: &[&str]) -> BusFacts {
        let segments: Vec<Segment> = self.g.buses.iter().map(DrawnWire::segment).collect();
        let mut group = vec![line];
        let mut left: BTreeSet<usize> = (0..segments.len()).collect();
        let mut next = 0;
        while let Some(line) = group.get(next).copied() {
            let touching = left.iter().filter(|i| meet(&line, &segments[**i]));
            let touching: Vec<usize> = touching.copied().collect();
            for i in touching {
                left.remove(&i);
                group.push(segments[i]);
            }
            next += 1;
        }
        let is_on = |at: Pt| group.iter().any(|s| s.contains(at));
        let labels = self.g.labels.iter().filter(|l| is_on(l.at));
        let labels = labels.map(|l| l.text.text.as_str());
        let pins = self.g.sheets.iter().flat_map(|s| &s.pins);
        let pins = pins.filter(|p| is_on(p.at)).map(|p| p.name.as_str());
        let mut out = BusFacts::default();
        let aliases: HashMap<String, Vec<String>> = self.g.bus_aliases.iter().cloned().collect();
        let own = self.b.labels.iter().filter(|l| l.sheet == self.id);
        let own = own.filter(|l| l.kind == LabelKind::SheetPin && l.at.is_some_and(is_on));
        let inside: Vec<(SheetId, Bus)> = own
            .filter_map(|l| Some((l.child?, Bus::parse(&l.text)?.with_aliases(&aliases))))
            .collect();
        for name in names.iter().copied().chain(labels).chain(pins) {
            let Some(bus) = Bus::parse(name) else {
                continue;
            };
            if out.names.iter().any(|n| n == name) {
                continue;
            }
            out.names.push(name.to_owned());
            let used = self.g.bus_aliases.iter();
            let used = used.filter(|(alias, _)| names_alias(name, alias));
            for alias in used {
                if !out.aliases.contains(alias) {
                    out.aliases.push(alias.clone());
                }
            }
            let bus = bus.with_aliases(&aliases);
            for (nth, member) in bus.member_names().into_iter().enumerate() {
                if !out.members.iter().any(|m| m.name == member) {
                    let here = self.member_net(&member);
                    let net = here.or_else(|| self.net_inside(&inside, (&bus, nth), &member));
                    out.members.push(BusMember {
                        net: net.map(|net| self.net(net)),
                        name: member,
                    });
                }
            }
        }
        out
    }

    /// The net of a line of `bus` that only the sheets its pins lead to name. KiCad joins the lines of vectors by
    /// their place and those of groups by name.
    fn net_inside(
        &self,
        inside: &[(SheetId, Bus)],
        (bus, nth): (&Bus, usize),
        member: &str,
    ) -> Option<NetId> {
        inside.iter().find_map(|(sheet, pin)| {
            let mut names = pin.member_names().into_iter();
            let name = match (bus, pin) {
                (Bus::Vector { .. }, Bus::Vector { .. }) => names.nth(nth),
                _ => names.find(|name| name == member),
            }?;
            let mut labels = self.b.labels.iter().filter(|l| l.sheet == *sheet);
            labels.find_map(|l| l.net.filter(|_| l.text == name))
        })
    }

    /// The net a member of a bus is here: that of a label with its name on this sheet, else the net KiCad names so
    fn member_net(&self, member: &str) -> Option<NetId> {
        let mut here = self.b.labels.iter().filter(|l| l.sheet == self.id);
        let by_label = here.find_map(|l| l.net.filter(|_| l.text == member));
        by_label.or_else(|| {
            let local = format!("{}{member}", self.b.sheet_path(self.id));
            let named = |name: &str| self.b.nets.iter().position(|n| n.name == name);
            let at = named(&local).or_else(|| named(member))?;
            Some(NetId::from_index(at))
        })
    }
}

/// Whether a bus label has an alias among its members (`{USB CTRL}` has `USB`)
fn names_alias(label: &str, alias: &str) -> bool {
    let inside = label
        .split_once('{')
        .map(|(_, rest)| rest.trim_end_matches('}'));
    inside.is_some_and(|members| members.split_whitespace().any(|m| m == alias))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_is_a_whole_member() {
        assert!(names_alias("{USB CTRL}", "USB"));
        assert!(names_alias("PORT{USB}", "USB"));
        assert!(!names_alias("{USB2}", "USB"));
        assert!(!names_alias("USB[0..3]", "USB"));
    }
}
