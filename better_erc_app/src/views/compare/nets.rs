//! The net changes as rows: how each change that [`NetChanges`] tells reads on the page.

use super::open::OnBoard;
use super::panel::CompareFilter;
use super::rows::{Change, Row, counted};
use better_erc::diff::net_changes::{NetChange, NetChanges, NetEdit};
use better_erc::model::netcmp::{NetDiff, PinSet};

/// The rows of the nets, each change in one of them. The pins of parts that are new or gone are listed too: the rows
/// of the parts do not say what they are connected to.
pub(super) fn rows(diff: &NetDiff, open: Option<&OnBoard<'_>>) -> Vec<Row> {
    let changes = NetChanges::of(diff, &PinSet::new(), &PinSet::new()).changes;
    changes.into_iter().map(|c| net_row(c, open)).collect()
}

fn net_row(change: NetChange, open: Option<&OnBoard<'_>>) -> Row {
    match change {
        NetChange::Renamed { was, now, with } => {
            let mut row = named(&now, Change::Renamed, open);
            row.what.push("name".to_owned());
            row.before.push(was);
            row.now.push(now);
            add_edit(&mut row, with);
            row
        }
        NetChange::Moved {
            pins,
            from,
            to,
            from_is_gone,
            to_is_new,
        } => {
            let mut row = named(&to, Change::Moved, open);
            let count = counted(pins.len(), "pin");
            row.what.push(format!("{count}: {}", pins.join(", ")));
            if from_is_gone {
                row.what.push(format!("{from} is gone"));
            }
            if to_is_new {
                row.what.push(format!("{to} is new"));
            }
            row.before.push(from);
            row.now.push(to);
            row
        }
        NetChange::Added { net, pins, moved } => Row {
            what: pins_and_moved(pins.len(), moved),
            now: pins,
            ..named(&net, Change::Added, open)
        },
        NetChange::Removed { net, pins, moved } => Row {
            what: pins_and_moved(pins.len(), moved),
            before: pins,
            ..named(&net, Change::Removed, open)
        },
        NetChange::Changed { net, with } => {
            let mut row = named(&net, Change::Changed, open);
            add_edit(&mut row, with);
            row
        }
    }
}

fn add_edit(row: &mut Row, edit: NetEdit) {
    let (gone, new) = (edit.pins_gone, edit.pins_new);
    if !gone.is_empty() {
        row.what
            .push(format!("{} gone", counted(gone.len(), "pin")));
    }
    if !new.is_empty() {
        row.what.push(format!("{} new", counted(new.len(), "pin")));
    }
    row.before.extend(gone);
    row.now.extend(new);
    if let Some((was, now)) = edit.class {
        row.what.push("net class".to_owned());
        row.before.push(format!("class {was}"));
        row.now.push(format!("class {now}"));
    }
}

/// What to say of a net that only one revision has: the pins listed, and how many the rows of the moves list
fn pins_and_moved(listed: usize, moved: usize) -> Vec<String> {
    let mut what = Vec::new();
    if listed > 0 || moved == 0 {
        what.push(counted(listed, "pin"));
    }
    if moved > 0 {
        what.push(format!("{} moved", counted(moved, "pin")));
    }
    what
}

/// A row that names a net, with the open design's net to select
fn named(name: &str, change: Change, open: Option<&OnBoard<'_>>) -> Row {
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
    fn nets_that_are_the_same_have_no_row() {
        let diff = NetDiff {
            same: 4,
            ..NetDiff::default()
        };
        assert!(rows(&diff, None).is_empty());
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
    fn a_move_says_which_net_came_or_went_with_it() {
        let cut = compared(
            &[("SDA", &["R1.2", "U1.9", "U2.9"])],
            &[("SDA", &["U1.9", "U2.9"]), ("NEW", &["R1.2"])],
        );
        assert_eq!(cut.len(), 1, "{cut:?}");
        assert_eq!(cut[0].what, ["1 pin: R1.2", "NEW is new"]);
        let joined = compared(
            &[("OLD", &["R1.2", "R3.1"]), ("SDA", &["U1.9"])],
            &[("SDA", &["R1.2", "R3.1", "U1.9"])],
        );
        assert_eq!(joined.len(), 1, "{joined:?}");
        assert_eq!(joined[0].what, ["2 pins: R1.2, R3.1", "OLD is gone"]);
    }

    #[test]
    fn a_net_that_kept_its_name_lists_the_pins_that_came_and_went() {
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
    fn a_net_that_is_gone_lists_only_the_pins_that_did_not_move() {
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
    }

    /// Also when all its pins are of new parts: no other row says what those are connected to
    #[test]
    fn a_new_net_lists_its_pins() {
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
    fn a_name_and_a_class_are_one_row() {
        let text = str::to_owned;
        let diff = NetDiff {
            renamed: vec![(text("A"), text("B"))],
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
        assert_eq!(renamed.what, ["name", "net class"]);
        assert_eq!(renamed.before, ["A", "class Default"]);
        assert_eq!(renamed.now, ["B", "class Power"]);
        let class = row(&rows, "C");
        assert_eq!(class.change, Change::Changed);
        assert_eq!(class.now, ["class Default"]);
    }
}
