//! The marks of buses and of the entries that join wires to them.
//!
//! A bus counts as a wire does: where it joins other things than before, and only the pieces without an older bus under
//! them. An entry is known by the wire on it and by its bus, so one that moved along its bus has no mark.

use super::drawn::{Bus, Drawn, End, Ends, uncovered};
use super::links::Links;
use super::model::{Both, plain};
use super::{Kind, Place, SheetMarks};
use better_erc::model::Pt;
use better_erc::model::geometry::{DrawnWire, Segment};
use std::collections::BTreeSet;

/// An entry with what it joins
struct Entry {
    line: Segment,
    /// What the wire on it is called, else all that the wire joins
    wire: Ends,
    /// What the bus on it is called
    bus: Ends,
    name: String,
}

impl Both<'_> {
    pub(super) fn buses(&self, now: &Drawn<'_>, was: Option<&Drawn<'_>>, marks: &mut SheetMarks) {
        for (bus, pieces) in self.bus_pieces(now, was) {
            let places = pieces.into_iter().map(|(_, piece)| Place::Along(piece));
            marks.changes.push(plain(Kind::New, bus, places));
        }
        let Some(was) = was else { return };
        for (bus, pieces) in self.bus_pieces(was, Some(now)) {
            let places = pieces.iter().map(|(_, piece)| Place::Along(*piece));
            marks.changes.push(plain(Kind::Gone, bus, places));
            let lines = pieces.iter().map(|(line, piece)| DrawnWire {
                a: piece.a,
                b: piece.b,
                ..was.geometry.buses[*line].clone()
            });
            marks.gone.buses.extend(lines);
        }
    }

    /// The buses of `on` that `other` does not have, by name, with the places of their lines
    fn bus_pieces(
        &self,
        on: &Drawn<'_>,
        other: Option<&Drawn<'_>>,
    ) -> Vec<(String, Vec<(usize, Segment)>)> {
        let known = self.bus_ends(other);
        let buses = self.buses_of(on).into_iter();
        let buses = buses.filter(|bus| !known.contains(&bus.ends)).map(|bus| {
            let pieces = bus.lines.iter().flat_map(|line| {
                let others = other.into_iter().flat_map(|o| &o.geometry.buses);
                let whole = on.geometry.buses[*line].segment();
                let pieces = uncovered(whole, others.map(DrawnWire::segment));
                pieces.into_iter().map(move |piece| (*line, piece))
            });
            (bus_name(&bus.ends), pieces.collect())
        });
        buses
            .filter(|(_, pieces): &(_, Vec<_>)| !pieces.is_empty())
            .collect()
    }

    fn buses_of(&self, on: &Drawn<'_>) -> Vec<Bus> {
        on.buses((&self.parts, &self.sheets))
    }

    fn bus_ends(&self, on: Option<&Drawn<'_>>) -> BTreeSet<Ends> {
        let buses = on.into_iter().flat_map(|on| self.buses_of(on));
        buses.map(|bus| bus.ends).collect()
    }

    /// Whether the bus at a place joins other things than any bus of `other`
    pub(super) fn is_other_bus(&self, on: &Drawn<'_>, other: &Drawn<'_>, at: Pt) -> bool {
        let is_at = |bus: &Bus| {
            let mut lines = bus.lines.iter();
            lines.any(|line| on.geometry.buses[*line].segment().contains(at))
        };
        let bus = self.buses_of(on).into_iter().find(is_at);
        bus.is_some_and(|bus| !self.bus_ends(Some(other)).contains(&bus.ends))
    }

    pub(super) fn bus_entries(
        &self,
        now: &Drawn<'_>,
        was: Option<&Drawn<'_>>,
        marks: &mut SheetMarks,
    ) {
        let new = self.entries_of(now);
        let old = was.map(|was| self.entries_of(was)).unwrap_or_default();
        let mut links = Links::new(old.len(), new.len());
        // What else is on the wire or the bus there now has a mark of its own
        let place = |e: &Entry| Some((e.line.a.min(e.line.b), e.line.a.max(e.line.b)));
        links.pair_each(|i| place(&old[i]), |i| place(&new[i]));
        links.pair_each(
            |i| Some((&old[i].wire, &old[i].bus)),
            |i| Some((&new[i].wire, &new[i].bus)),
        );
        for (entry, _) in new.iter().zip(&links.was).filter(|(_, was)| was.is_none()) {
            let place = [Place::Along(entry.line)];
            marks
                .changes
                .push(plain(Kind::New, entry.name.clone(), place));
        }
        for (i, entry) in old.iter().enumerate() {
            if links.now[i].is_none() {
                let place = [Place::Along(entry.line)];
                marks
                    .changes
                    .push(plain(Kind::Gone, entry.name.clone(), place));
                let drawn = was.map(|was| was.geometry.bus_entries[i].clone());
                marks.gone.bus_entries.extend(drawn);
            }
        }
    }

    fn entries_of(&self, on: &Drawn<'_>) -> Vec<Entry> {
        let buses = self.buses_of(on);
        let entry = |entry: &DrawnWire| {
            let line = entry.segment();
            let tie = [line.a, line.b].into_iter().find_map(|at| on.tie_at(at));
            let ends = tie.map(|tie| on.ends(tie, (&self.parts, &self.sheets)));
            let ends = ends.unwrap_or_default();
            let bus = buses.iter().find(|bus| {
                let mut lines = bus.lines.iter().map(|l| on.geometry.buses[*l].segment());
                lines.any(|l| l.contains(line.a) || l.contains(line.b))
            });
            let net = tie.and_then(|tie| on.net(tie));
            Entry {
                line,
                wire: match labels(&ends) {
                    named if named.is_empty() => ends,
                    named => named,
                },
                bus: bus.map(|bus| labels(&bus.ends)).unwrap_or_default(),
                name: match net {
                    Some(net) => format!("bus entry of {}", on.board.net(net).name),
                    None => "bus entry without a net".to_owned(),
                },
            }
        };
        on.geometry.bus_entries.iter().map(entry).collect()
    }
}

/// The labels among what is joined
fn labels(ends: &Ends) -> Ends {
    let labels = ends.iter().filter(|e| matches!(e, End::Label(..)));
    labels.cloned().collect()
}

/// `bus D[0..7]`, by its label, else by its sheet pin
fn bus_name(ends: &Ends) -> String {
    let label = ends.iter().find_map(|end| match end {
        End::Label(_, name) => Some(name),
        _ => None,
    });
    let sheet_pin = || {
        ends.iter().find_map(|end| match end {
            End::SheetPin(_, name) => Some(name),
            _ => None,
        })
    };
    match label.or_else(sheet_pin) {
        Some(name) => format!("bus {name}"),
        None => "bus without a name".to_owned(),
    }
}
