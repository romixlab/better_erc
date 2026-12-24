//! The net changes of a revision as a reader tells them (RPT-16). [`netcmp`](erc_model::netcmp) pairs nets by their
//! pins and knows no more; here a net is followed through an edit by its name and its pins, so a pin that went from one
//! net to another is one change and not two.

use erc_model::natural_cmp;
use erc_model::netcmp::{NetDiff, PinSet};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// One change of the nets
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "change")]
pub enum NetChange {
    /// Another name for the same net
    Renamed {
        was: String,
        now: String,
        #[serde(flatten)]
        with: NetEdit,
    },
    /// Pins that went from one net to another
    Moved {
        pins: Vec<String>,
        from: String,
        to: String,
        /// They were all pins of `from`, and no net has its name now
        from_is_gone: bool,
        /// They are all pins of `to`, and no net had its name
        to_is_new: bool,
    },
    /// A net only the newer revision has
    Added {
        net: String,
        /// Its pins without the moved ones, which their own [`NetChange::Moved`] names
        pins: Vec<String>,
        moved: usize,
    },
    /// A net only the older revision has
    Removed {
        net: String,
        /// Its pins without the moved ones
        pins: Vec<String>,
        moved: usize,
    },
    /// A net that kept its name
    Changed {
        net: String,
        #[serde(flatten)]
        with: NetEdit,
    },
}

/// What else changed on a net that both revisions have
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetEdit {
    /// Pins that are on no net now
    pub pins_gone: Vec<String>,
    /// Pins that were on no net
    pub pins_new: Vec<String>,
    /// The net class before and now
    pub class: Option<(String, String)>,
}

impl NetEdit {
    fn is_empty(&self) -> bool {
        self.pins_gone.is_empty() && self.pins_new.is_empty() && self.class.is_none()
    }
}

/// The changes of a board's nets
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetChanges {
    /// Renamed, moved, new, gone, then changed; each by name in natural order
    pub changes: Vec<NetChange>,
    /// Nets that differ only by the pins of parts that are new or gone, which the parts name
    pub by_parts: usize,
}

impl NetChanges {
    /// The changes in `diff`. The pins `gone` of the older revision and `new` of the newer one are said elsewhere,
    /// with their parts: nets are compared without them.
    pub fn of(diff: &NetDiff, gone: &PinSet, new: &PinSet) -> NetChanges {
        let without = |nets: &[(String, PinSet)], pins: &PinSet| -> Side {
            let rest = |set: &PinSet| set.difference(pins).cloned().collect();
            nets.iter()
                .map(|(name, set)| (name.clone(), rest(set)))
                .collect()
        };
        let (was, now) = (without(&diff.only_a, gone), without(&diff.only_b, new));
        let nets = Nets::new(diff, &was, &now);
        let mut out = NetChanges::default();
        let mut add = |change: Option<NetChange>, silent: bool| match change {
            Some(change) => out.changes.push(change),
            None => out.by_parts += usize::from(silent),
        };
        for (old, new) in nets.to.iter().enumerate() {
            match new {
                Some(new) => add(nets.kept(old, *new), !nets.has_moves(Some(old), Some(*new))),
                None => add(nets.gone(old), !nets.has_moves(Some(old), None)),
            }
        }
        for new in (0..now.len()).filter(|new| nets.from[*new].is_none()) {
            add(nets.new_one(new), !nets.has_moves(None, Some(new)));
        }
        out.changes.extend(nets.moved());
        out.changes.extend(same_pins(diff));
        let key = |change: &NetChange| match change {
            NetChange::Renamed { was, .. } => (0, was.clone()),
            NetChange::Moved { from, to, .. } => (1, format!("{from} {to}")),
            NetChange::Added { net, .. } => (2, net.clone()),
            NetChange::Removed { net, .. } => (3, net.clone()),
            NetChange::Changed { net, .. } => (4, net.clone()),
        };
        out.changes.sort_by(|a, b| {
            let (a, b) = (key(a), key(b));
            a.0.cmp(&b.0).then_with(|| natural_cmp(&a.1, &b.1))
        });
        out
    }

    /// Whether the nets are the same, also those that only parts changed
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty() && self.by_parts == 0
    }
}

type Side = Vec<(String, PinSet)>;

/// The nets that do not have the same pins in both, and what became of each
struct Nets<'a> {
    /// What it is about, for the net classes
    diff: &'a NetDiff,
    was: &'a Side,
    now: &'a Side,
    /// For each net of `was` the one of `now` that it became, `None` for one that is gone
    to: Vec<Option<usize>>,
    /// The other way round
    from: Vec<Option<usize>>,
    /// The pins that went from a net of `was` to one of `now` that is another net, in natural order
    moves: BTreeMap<(usize, usize), Vec<&'a str>>,
}

/// The net each pin is on; `None` for a name that several pins have, such as before annotation
fn net_of(nets: &Side) -> HashMap<&str, Option<usize>> {
    let mut places = HashMap::new();
    for (at, (_, pins)) in nets.iter().enumerate() {
        for pin in pins {
            places
                .entry(pin.as_str())
                .and_modify(|place| *place = None)
                .or_insert(Some(at));
        }
    }
    places
}

impl<'a> Nets<'a> {
    fn new(diff: &'a NetDiff, was: &'a Side, now: &'a Side) -> Nets<'a> {
        let mut nets = Nets {
            diff,
            was,
            now,
            to: vec![None; was.len()],
            from: vec![None; now.len()],
            moves: BTreeMap::new(),
        };
        let (old, new) = (net_of(was), net_of(now));
        nets.pair_by_name();
        nets.pair_by_pins(&new);
        for (pin, from) in old {
            let to = new.get(pin).copied().flatten();
            if let (Some(from), Some(to)) = (from, to)
                && nets.to[from] != Some(to)
            {
                nets.moves.entry((from, to)).or_default().push(pin);
            }
        }
        for pins in nets.moves.values_mut() {
            pins.sort_by(|a, b| natural_cmp(a, b));
        }
        nets
    }

    fn pair(&mut self, was: usize, now: usize) {
        self.to[was] = Some(now);
        self.from[now] = Some(was);
    }

    fn pair_by_name(&mut self) {
        let mut named: HashMap<&str, Vec<usize>> = HashMap::new();
        for (at, (name, _)) in self.now.iter().enumerate() {
            named.entry(name).or_default().push(at);
        }
        for (was, (name, _)) in self.was.iter().enumerate() {
            if let Some(now) = named.get_mut(name.as_str()).and_then(Vec::pop) {
                self.pair(was, now);
            }
        }
    }

    /// Pairs a net whose name is gone with one whose name is new when most pins of each are the other's: it has
    /// another name, and other pins as well
    fn pair_by_pins(&mut self, net_now: &HashMap<&str, Option<usize>>) {
        for (was, (_, pins)) in self.was.iter().enumerate() {
            if self.to[was].is_some() {
                continue;
            }
            let mut common: BTreeMap<usize, usize> = BTreeMap::new();
            for pin in pins {
                if let Some(now) = net_now.get(pin.as_str()).copied().flatten() {
                    *common.entry(now).or_default() += 1;
                }
            }
            let is_most = |of: usize, count: usize| count * 2 > of;
            let became = common.into_iter().find(|(now, count)| {
                self.from[*now].is_none()
                    && is_most(pins.len(), *count)
                    && is_most(self.now[*now].1.len(), *count)
            });
            if let Some((now, _)) = became {
                self.pair(was, now);
            }
        }
    }

    /// Whether pins moved away from the net `was` or to the net `now`
    fn has_moves(&self, was: Option<usize>, now: Option<usize>) -> bool {
        let mut moves = self.moves.keys();
        moves.any(|(from, to)| Some(*from) == was || Some(*to) == now)
    }

    /// The pins of a net of `was` that `other` lacks and that went to no other net
    fn lost(&self, was: usize, other: &PinSet) -> Vec<String> {
        let moves = self.moves.iter().filter(|((from, _), _)| *from == was);
        left(&self.was[was].1, other, moves.flat_map(|(_, pins)| pins))
    }

    /// The pins of a net of `now` that `other` lacks and that came from no other net
    fn gained(&self, now: usize, other: &PinSet) -> Vec<String> {
        let moves = self.moves.iter().filter(|((_, to), _)| *to == now);
        left(&self.now[now].1, other, moves.flat_map(|(_, pins)| pins))
    }

    /// Whether the pins of these two nets that moved are all the pins of the older one, so that the move says that
    /// it is gone
    fn takes_all(&self, (was, now): (usize, usize)) -> bool {
        let moved = self.moves.get(&(was, now)).map_or(0, Vec::len);
        self.to[was].is_none() && moved == self.was[was].1.len()
    }

    /// Whether they are all the pins of the newer one, so that the move says that it is new
    fn makes_all(&self, (was, now): (usize, usize)) -> bool {
        let moved = self.moves.get(&(was, now)).map_or(0, Vec::len);
        self.from[now].is_none() && moved == self.now[now].1.len()
    }

    /// The net class before and now of a net that both have, when both state one and they differ
    fn class(&self, was: &str, now: &str) -> Option<(String, String)> {
        let (was, now) = (self.diff.class_a.get(was)?, self.diff.class_b.get(now)?);
        (was != now).then(|| (was.clone(), now.clone()))
    }

    /// A net that both have; `None` when moves or parts say all that changed
    fn kept(&self, was: usize, now: usize) -> Option<NetChange> {
        let ((old_name, old), (name, new)) = (&self.was[was], &self.now[now]);
        let with = NetEdit {
            pins_gone: self.lost(was, new),
            pins_new: self.gained(now, old),
            class: self.class(old_name, name),
        };
        if old_name != name {
            return Some(NetChange::Renamed {
                was: old_name.clone(),
                now: name.clone(),
                with,
            });
        }
        (!with.is_empty()).then(|| NetChange::Changed {
            net: name.clone(),
            with,
        })
    }

    /// A net that only the older revision has; `None` when a move or the parts say so
    fn gone(&self, was: usize) -> Option<NetChange> {
        let mut to = self.moves.keys().filter(|(from, _)| *from == was);
        let (net, all) = &self.was[was];
        if all.is_empty() || to.any(|between| self.takes_all(*between)) {
            return None;
        }
        let pins = self.lost(was, &PinSet::new());
        Some(NetChange::Removed {
            net: net.clone(),
            moved: all.len() - pins.len(),
            pins,
        })
    }

    /// A net that only the newer revision has; `None` when a move or the parts say so
    fn new_one(&self, now: usize) -> Option<NetChange> {
        let mut from = self.moves.keys().filter(|(_, to)| *to == now);
        let (net, all) = &self.now[now];
        if all.is_empty() || from.any(|between| self.makes_all(*between)) {
            return None;
        }
        let pins = self.gained(now, &PinSet::new());
        Some(NetChange::Added {
            net: net.clone(),
            moved: all.len() - pins.len(),
            pins,
        })
    }

    fn moved(&self) -> impl Iterator<Item = NetChange> + '_ {
        self.moves.iter().map(|(between, pins)| NetChange::Moved {
            pins: pins.iter().map(|pin| (*pin).to_owned()).collect(),
            from: self.was[between.0].0.clone(),
            to: self.now[between.1].0.clone(),
            from_is_gone: self.takes_all(*between),
            to_is_new: self.makes_all(*between),
        })
    }
}

/// The pins of `of` that are neither in `other` nor in `moved`, in natural order
fn left<'a, 'b: 'a>(
    of: &PinSet,
    other: &PinSet,
    moved: impl Iterator<Item = &'a &'b str>,
) -> Vec<String> {
    let mut left: PinSet = of.difference(other).cloned().collect();
    for pin in moved {
        left.remove(*pin);
    }
    let mut left: Vec<String> = left.into_iter().collect();
    left.sort_by(|a, b| natural_cmp(a, b));
    left
}

/// The nets with the same pins and another name or class
fn same_pins(diff: &NetDiff) -> Vec<NetChange> {
    // Kept in lists: two nets of the older revision can have one name
    let mut classes: Vec<_> = diff.classes.iter().collect();
    let mut out = Vec::new();
    for (was, now) in &diff.renamed {
        let class = classes.iter().position(|(name, ..)| name == was);
        let class = class.map(|at| classes.remove(at));
        out.push(NetChange::Renamed {
            was: was.clone(),
            now: now.clone(),
            with: NetEdit {
                class: class.map(|(_, was, now)| (was.clone(), now.clone())),
                ..NetEdit::default()
            },
        });
    }
    // What is left kept its name
    out.extend(
        classes
            .into_iter()
            .map(|(net, was, now)| NetChange::Changed {
                net: net.clone(),
                with: NetEdit {
                    class: Some((was.clone(), now.clone())),
                    ..NetEdit::default()
                },
            }),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(pins: &[&str]) -> PinSet {
        pins.iter().map(|pin| (*pin).to_owned()).collect()
    }

    fn side(nets: &[(&str, &[&str])]) -> Side {
        nets.iter()
            .map(|(name, pins)| ((*name).to_owned(), set(pins)))
            .collect()
    }

    /// The changes with the pins `gone` and `new` of parts said elsewhere
    fn compared(
        was: &[(&str, &[&str])],
        now: &[(&str, &[&str])],
        gone: &[&str],
        new: &[&str],
    ) -> NetChanges {
        let diff = NetDiff {
            only_a: side(was),
            only_b: side(now),
            ..NetDiff::default()
        };
        NetChanges::of(&diff, &set(gone), &set(new))
    }

    fn strings(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
    }

    fn moved(pins: &[&str], from: &str, to: &str) -> NetChange {
        NetChange::Moved {
            pins: strings(pins),
            from: from.to_owned(),
            to: to.to_owned(),
            from_is_gone: false,
            to_is_new: false,
        }
    }

    #[test]
    fn a_pin_that_moved_is_one_change() {
        let nets = compared(
            &[("SDA", &["R1.2", "U1.9"]), ("SCL", &["R2.2", "U1.10"])],
            &[("SDA", &["U1.9"]), ("SCL", &["R1.2", "R2.2", "U1.10"])],
            &[],
            &[],
        );
        assert_eq!(nets.changes, [moved(&["R1.2"], "SDA", "SCL")]);
        assert_eq!(nets.by_parts, 0);
    }

    #[test]
    fn a_pin_that_came_did_not_move() {
        let nets = compared(
            &[("SDA", &["R1.2", "U1.9"])],
            &[("SDA", &["U1.9", "U2.1"])],
            &[],
            &[],
        );
        let with = NetEdit {
            pins_gone: strings(&["R1.2"]),
            pins_new: strings(&["U2.1"]),
            class: None,
        };
        let net = "SDA".to_owned();
        assert_eq!(nets.changes, [NetChange::Changed { net, with }]);
    }

    #[test]
    fn a_net_cut_in_two_or_joined_to_another_is_one_move() {
        let (sda, both): (&[&str], &[&str]) = (&["U1.9", "U2.9"], &["R1.2", "U1.9", "U2.9"]);
        let nets = compared(
            &[("SDA", both)],
            &[("SDA", sda), ("NEW", &["R1.2"])],
            &[],
            &[],
        );
        let expected = NetChange::Moved {
            pins: strings(&["R1.2"]),
            from: "SDA".to_owned(),
            to: "NEW".to_owned(),
            from_is_gone: false,
            to_is_new: true,
        };
        assert_eq!(nets.changes, [expected]);
        let nets = compared(
            &[("SDA", sda), ("OLD", &["R1.2"])],
            &[("SDA", both)],
            &[],
            &[],
        );
        let expected = NetChange::Moved {
            pins: strings(&["R1.2"]),
            from: "OLD".to_owned(),
            to: "SDA".to_owned(),
            from_is_gone: true,
            to_is_new: false,
        };
        assert_eq!(nets.changes, [expected]);
    }

    #[test]
    fn a_net_whose_pins_went_to_two_others_is_gone_once() {
        let nets = compared(
            &[
                ("OLD", &["R1.1", "R2.1", "R3.1"]),
                ("A", &["U1.1"]),
                ("B", &["U1.2"]),
            ],
            &[("A", &["R1.1", "U1.1"]), ("B", &["R2.1", "U1.2"])],
            &[],
            &[],
        );
        let gone = NetChange::Removed {
            net: "OLD".to_owned(),
            pins: strings(&["R3.1"]),
            moved: 2,
        };
        let expected = [
            moved(&["R1.1"], "OLD", "A"),
            moved(&["R2.1"], "OLD", "B"),
            gone,
        ];
        assert_eq!(nets.changes, expected);
    }

    #[test]
    fn a_net_that_shares_half_its_pins_is_another_one() {
        let nets = compared(
            &[("OLD", &["R1.1", "R2.1"])],
            &[("NEW", &["R1.1", "R8.1"])],
            &[],
            &[],
        );
        let renamed = |change: &NetChange| matches!(change, NetChange::Renamed { .. });
        assert!(!nets.changes.iter().any(renamed), "{nets:?}");
        assert_eq!(nets.changes.len(), 3);
    }

    /// Parts without an annotation: which of the two pins of the name went where is not known
    #[test]
    fn a_pin_name_that_is_there_twice_does_not_move() {
        let nets = compared(
            &[("A", &["R?.1", "U1.1"]), ("B", &["R?.1", "U1.2"])],
            &[("A", &["U1.1"]), ("B", &["R?.1", "U1.2", "U1.3"])],
            &[],
            &[],
        );
        let moves = |change: &NetChange| matches!(change, NetChange::Moved { .. });
        assert!(!nets.changes.iter().any(moves), "{nets:?}");
    }

    #[test]
    fn pins_of_parts_that_are_new_or_gone_are_no_net_change() {
        let nets = compared(
            &[("SDA", &["R1.2", "R9.1"]), ("OLD", &["R9.2"])],
            &[("SDA", &["R1.2", "R5.1"]), ("NEW", &["R5.2", "R6.1"])],
            &["R9.1", "R9.2"],
            &["R5.1", "R5.2", "R6.1"],
        );
        assert_eq!(nets.changes, []);
        assert_eq!(nets.by_parts, 3);
        assert!(!nets.is_empty());
    }

    /// Two new parts on a net with one old pin: without their pins it is the same net under another name
    #[test]
    fn a_net_keeps_its_pins_under_a_new_name_whatever_parts_came() {
        let nets = compared(
            &[("OLD", &["R1.1"])],
            &[("NEW", &["R1.1", "R5.1", "R6.1"])],
            &[],
            &["R5.1", "R6.1"],
        );
        let expected = NetChange::Renamed {
            was: "OLD".to_owned(),
            now: "NEW".to_owned(),
            with: NetEdit::default(),
        };
        assert_eq!(nets.changes, [expected]);
        assert_eq!(nets.by_parts, 0);
    }

    #[test]
    fn a_net_that_only_a_new_part_is_on_still_exists() {
        let nets = compared(&[("SDA", &["R1.1"])], &[("SDA", &["R5.1"])], &[], &["R5.1"]);
        let with = NetEdit {
            pins_gone: strings(&["R1.1"]),
            ..NetEdit::default()
        };
        let net = "SDA".to_owned();
        assert_eq!(nets.changes, [NetChange::Changed { net, with }]);
    }

    /// A net that only a new part came to is told when its class changed, and only then
    #[test]
    fn a_net_with_other_pins_tells_its_class_too() {
        let classes = |class: &str| [("SDA".to_owned(), class.to_owned())].into();
        let diff = |now: &str| NetDiff {
            only_a: side(&[("SDA", &["R1.1"])]),
            only_b: side(&[("SDA", &["R1.1", "R5.1"])]),
            class_a: classes("Default"),
            class_b: classes(now),
            ..NetDiff::default()
        };
        let nets = NetChanges::of(&diff("Fast"), &PinSet::new(), &set(&["R5.1"]));
        let with = NetEdit {
            class: Some(("Default".to_owned(), "Fast".to_owned())),
            ..NetEdit::default()
        };
        let net = "SDA".to_owned();
        assert_eq!(nets.changes, [NetChange::Changed { net, with }]);
        assert_eq!(nets.by_parts, 0);
        let same = NetChanges::of(&diff("Default"), &PinSet::new(), &set(&["R5.1"]));
        assert_eq!((same.changes.len(), same.by_parts), (0, 1));
    }

    #[test]
    fn a_name_and_a_class_are_one_change() {
        let text = str::to_owned;
        let diff = NetDiff {
            renamed: vec![(text("A"), text("B"))],
            same: 4,
            classes: vec![
                (text("A"), text("Default"), text("Power")),
                (text("C"), text("Power"), text("Default")),
            ],
            ..NetDiff::default()
        };
        let nets = NetChanges::of(&diff, &PinSet::new(), &PinSet::new());
        let class = |was: &str, now: &str| NetEdit {
            class: Some((text(was), text(now))),
            ..NetEdit::default()
        };
        let expected = [
            NetChange::Renamed {
                was: text("A"),
                now: text("B"),
                with: class("Default", "Power"),
            },
            NetChange::Changed {
                net: text("C"),
                with: class("Power", "Default"),
            },
        ];
        assert_eq!(nets.changes, expected);
    }
}
