//! The net changes as rows. The comparison pairs nets by their pins and knows no more; here a net is followed through
//! an edit by its name and its pins, so that a pin that went from one net to another is one change and not two.

use super::open::OnBoard;
use super::panel::CompareFilter;
use super::rows::{Change, Row, counted};
use better_erc::model::natural_cmp;
use better_erc::model::netcmp::{NetDiff, PinSet};
use std::collections::{BTreeMap, HashMap};

/// The rows of the nets, each change in one of them: a net with another name, the pins that moved from one net to
/// another, a net that is new or gone, and one that only gained or lost pins or has another class
pub(super) fn rows(diff: &NetDiff, open: Option<&OnBoard<'_>>) -> Vec<Row> {
    let nets = Nets::new(&diff.only_a, &diff.only_b);
    let mut rows = Vec::new();
    for (was, now) in nets.to.iter().enumerate() {
        match now {
            Some(now) => rows.extend(nets.kept((was, *now), open)),
            None => rows.extend(nets.gone(was, open)),
        }
    }
    let new = (0..nets.now.len()).filter(|now| nets.from[*now].is_none());
    rows.extend(new.filter_map(|now| nets.new_one(now, open)));
    let moves = nets.moves.iter();
    rows.extend(moves.map(|(between, pins)| nets.moved(*between, pins, open)));
    rows.extend(same_pins(diff, open));
    rows
}

type Side = [(String, PinSet)];

/// The nets that do not have the same pins in both, and what became of each
struct Nets<'a> {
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
    fn new(was: &'a Side, now: &'a Side) -> Nets<'a> {
        let mut nets = Nets {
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

    /// A net that both have; `None` when the pins that moved are all that changed
    fn kept(&self, (was, now): (usize, usize), open: Option<&OnBoard<'_>>) -> Option<Row> {
        let ((old_name, old), (name, new)) = (&self.was[was], &self.now[now]);
        let (lost, gained) = (self.lost(was, new), self.gained(now, old));
        let has_new_name = old_name != name;
        if lost.is_empty() && gained.is_empty() && !has_new_name {
            return None;
        }
        let change = match has_new_name {
            true => Change::Renamed,
            false => Change::Changed,
        };
        let mut row = net_row(name, change, open);
        if has_new_name {
            row.what.push("name".to_owned());
            row.before.push(old_name.clone());
            row.now.push(name.clone());
        }
        if !lost.is_empty() {
            row.what
                .push(format!("{} gone", counted(lost.len(), "pin")));
        }
        if !gained.is_empty() {
            row.what
                .push(format!("{} new", counted(gained.len(), "pin")));
        }
        row.before.extend(lost);
        row.now.extend(gained);
        Some(row)
    }

    /// A net that only the older revision has; `None` when a move says so
    fn gone(&self, was: usize, open: Option<&OnBoard<'_>>) -> Option<Row> {
        let mut to = self.moves.keys().filter(|(from, _)| *from == was);
        if to.any(|between| self.takes_all(*between)) {
            return None;
        }
        let (name, pins) = &self.was[was];
        let lost = self.lost(was, &PinSet::new());
        Some(Row {
            what: pins_and_moved(lost.len(), pins.len()),
            before: lost,
            ..net_row(name, Change::Removed, open)
        })
    }

    /// A net that only the open design has; `None` when a move says so
    fn new_one(&self, now: usize, open: Option<&OnBoard<'_>>) -> Option<Row> {
        let mut from = self.moves.keys().filter(|(_, to)| *to == now);
        if from.any(|between| self.makes_all(*between)) {
            return None;
        }
        let (name, pins) = &self.now[now];
        let gained = self.gained(now, &PinSet::new());
        Some(Row {
            what: pins_and_moved(gained.len(), pins.len()),
            now: gained,
            ..net_row(name, Change::Added, open)
        })
    }

    fn moved(&self, between: (usize, usize), pins: &[&str], open: Option<&OnBoard<'_>>) -> Row {
        let (was, now) = (&self.was[between.0].0, &self.now[between.1].0);
        let mut what = vec![format!(
            "{}: {}",
            counted(pins.len(), "pin"),
            pins.join(", ")
        )];
        if self.takes_all(between) {
            what.push(format!("{was} is gone"));
        }
        if self.makes_all(between) {
            what.push(format!("{now} is new"));
        }
        Row {
            what,
            before: vec![was.clone()],
            now: vec![now.clone()],
            ..net_row(now, Change::Moved, open)
        }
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

/// What to say of a net that only one revision has: the pins listed, and how many the rows of the moves list
fn pins_and_moved(listed: usize, all: usize) -> Vec<String> {
    let moved = all - listed;
    let mut what = Vec::new();
    if listed > 0 || moved == 0 {
        what.push(counted(listed, "pin"));
    }
    if moved > 0 {
        what.push(format!("{} moved", counted(moved, "pin")));
    }
    what
}

/// The nets with the same pins and another name or class
fn same_pins(diff: &NetDiff, open: Option<&OnBoard<'_>>) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut classes: HashMap<&str, (&str, &str)> = HashMap::new();
    for (name, was, now) in &diff.classes {
        classes.insert(name, (was, now));
    }
    for (was, now) in &diff.renamed {
        let mut row = Row {
            what: vec!["name".to_owned()],
            before: vec![was.clone()],
            now: vec![now.clone()],
            ..net_row(now, Change::Renamed, open)
        };
        if let Some(class) = classes.remove(was.as_str()) {
            add_class(&mut row, class);
        }
        rows.push(row);
    }
    // What is left kept its name
    for (name, ..) in &diff.classes {
        if let Some(class) = classes.remove(name.as_str()) {
            let mut row = net_row(name, Change::Changed, open);
            add_class(&mut row, class);
            rows.push(row);
        }
    }
    rows
}

fn add_class(row: &mut Row, (was, now): (&str, &str)) {
    row.what.push("net class".to_owned());
    row.before.push(format!("class {was}"));
    row.now.push(format!("class {now}"));
}

fn net_row(name: &str, change: Change, open: Option<&OnBoard<'_>>) -> Row {
    let found = match change {
        Change::Removed => None,
        _ => open.and_then(|o| o.net(name)),
    };
    Row {
        found,
        ..Row::new(CompareFilter::Nets, name, change)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(nets: &[(&str, &[&str])]) -> Vec<(String, PinSet)> {
        let pins = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        nets.iter()
            .map(|(name, of)| ((*name).to_owned(), pins(of)))
            .collect()
    }

    fn compared(was: &[(&str, &[&str])], now: &[(&str, &[&str])]) -> Vec<Row> {
        let diff = NetDiff {
            only_a: side(was),
            only_b: side(now),
            ..NetDiff::default()
        };
        rows(&diff, None)
    }

    fn row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
        let mut named = rows.iter().filter(|r| r.name == name);
        let row = named.next().expect("a row of the name");
        assert!(named.next().is_none(), "{name} has one row");
        row
    }

    #[test]
    fn a_pin_that_moved_is_one_row() {
        let rows = compared(
            &[("SDA", &["R1.2", "U1.9"]), ("SCL", &["R2.2", "U1.10"])],
            &[("SDA", &["U1.9"]), ("SCL", &["R1.2", "R2.2", "U1.10"])],
        );
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].change, Change::Moved);
        assert_eq!(rows[0].name, "SCL");
        assert_eq!(rows[0].what, ["1 pin: R1.2"]);
        assert_eq!(rows[0].before, ["SDA"]);
        assert_eq!(rows[0].now, ["SCL"]);
    }

    #[test]
    fn pins_that_came_and_went_did_not_move() {
        let rows = compared(
            &[("SDA", &["R1.2", "U1.10", "U1.9"])],
            &[("SDA", &["U1.9", "U2.1"])],
        );
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].change, Change::Changed);
        assert_eq!(rows[0].what, ["2 pins gone", "1 pin new"]);
        assert_eq!(rows[0].before, ["R1.2", "U1.10"]);
        assert_eq!(rows[0].now, ["U2.1"]);
    }

    #[test]
    fn a_pin_that_moved_is_not_in_the_row_of_its_net() {
        let rows = compared(
            &[("SDA", &["R1.2", "R9.1", "U1.9"]), ("SCL", &["U1.10"])],
            &[("SDA", &["U1.9"]), ("SCL", &["R1.2", "U1.10"])],
        );
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(row(&rows, "SDA").before, ["R9.1"]);
        assert_eq!(row(&rows, "SDA").what, ["1 pin gone"]);
        assert_eq!(row(&rows, "SCL").what, ["1 pin: R1.2"]);
    }

    #[test]
    fn a_net_cut_in_two_is_one_move() {
        let rows = compared(
            &[("SDA", &["R1.2", "U1.9", "U2.9"])],
            &[("SDA", &["U1.9", "U2.9"]), ("NEW", &["R1.2"])],
        );
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].what, ["1 pin: R1.2", "NEW is new"]);
    }

    #[test]
    fn a_net_joined_to_another_is_one_move() {
        let rows = compared(
            &[("OLD", &["R1.2", "R3.1"]), ("SDA", &["U1.9"])],
            &[("SDA", &["R1.2", "R3.1", "U1.9"])],
        );
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].what, ["2 pins: R1.2, R3.1", "OLD is gone"]);
    }

    #[test]
    fn a_net_whose_pins_went_to_two_others_is_gone_once() {
        let rows = compared(
            &[
                ("OLD", &["R1.1", "R2.1", "R3.1"]),
                ("A", &["U1.1"]),
                ("B", &["U1.2"]),
            ],
            &[("A", &["R1.1", "U1.1"]), ("B", &["R2.1", "U1.2"])],
        );
        assert_eq!(rows.len(), 3, "{rows:?}");
        let old = row(&rows, "OLD");
        assert_eq!(old.change, Change::Removed);
        assert_eq!(old.what, ["1 pin", "2 pins moved"]);
        assert_eq!(old.before, ["R3.1"]);
        assert_eq!(row(&rows, "A").what, ["1 pin: R1.1"]);
        assert_eq!(row(&rows, "B").what, ["1 pin: R2.1"]);
    }

    #[test]
    fn nets_without_a_common_pin_are_gone_and_new() {
        let rows = compared(&[("OLD", &["R9.1"])], &[("NEW", &["R8.1", "R8.2"])]);
        assert_eq!(rows.len(), 2, "{rows:?}");
        let (old, new) = (row(&rows, "OLD"), row(&rows, "NEW"));
        assert_eq!((old.change, new.change), (Change::Removed, Change::Added));
        assert_eq!(old.before, ["R9.1"]);
        assert_eq!(new.now, ["R8.1", "R8.2"]);
        assert_eq!(new.what, ["2 pins"]);
    }

    #[test]
    fn a_net_with_another_name_and_one_more_pin_is_renamed() {
        let rows = compared(
            &[("OLD", &["R1.1", "R2.1"])],
            &[("NEW", &["R1.1", "R2.1", "TP1.1"])],
        );
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].change, Change::Renamed);
        assert_eq!(rows[0].what, ["name", "1 pin new"]);
        assert_eq!(rows[0].before, ["OLD"]);
        assert_eq!(rows[0].now, ["NEW", "TP1.1"]);
    }

    #[test]
    fn a_net_that_shares_half_its_pins_is_another_one() {
        let rows = compared(&[("OLD", &["R1.1", "R2.1"])], &[("NEW", &["R1.1", "R8.1"])]);
        assert!(rows.iter().all(|r| r.change != Change::Renamed), "{rows:?}");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].before, ["R2.1"]);
        assert_eq!(rows[1].now, ["R8.1"]);
        assert_eq!(rows[2].what, ["1 pin: R1.1"]);
    }

    /// Parts without an annotation: which of the two pins of the name went where is not known
    #[test]
    fn a_pin_name_that_is_there_twice_does_not_move() {
        let rows = compared(
            &[("A", &["R?.1", "U1.1"]), ("B", &["R?.1", "U1.2"])],
            &[("A", &["U1.1"]), ("C", &["R?.1", "U1.2", "U1.3", "U1.4"])],
        );
        assert!(rows.iter().all(|r| r.what[0] != "1 pin: R?.1"), "{rows:?}");
        assert_eq!(row(&rows, "A").before, ["R?.1"]);
    }

    #[test]
    fn a_name_and_a_class_are_one_row() {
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
        let rows = rows(&diff, None);
        assert_eq!(rows.len(), 2, "{rows:?}");
        let renamed = row(&rows, "B");
        assert_eq!(renamed.change, Change::Renamed);
        assert_eq!(renamed.before, ["A", "class Default"]);
        assert_eq!(renamed.now, ["B", "class Power"]);
        let class = row(&rows, "C");
        assert_eq!(class.change, Change::Changed);
        assert_eq!(class.now, ["class Default"]);
    }
}
