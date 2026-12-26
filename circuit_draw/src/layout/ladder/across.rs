//! What stands where from left to right, and how the texts of each rung break into lines there.

use super::{Ladder, Rung};
use crate::layout::block::Block;
use crate::layout::gather::{Element, Role};
use crate::layout::place::{ARROW, GAP, LEAD, PITCH, REACH};
use crate::layout::{Symbol, lines_of, widest, widest_word, width_of};

/// From the frame to a text
const EDGE: f64 = 0.6;
/// From a line or a symbol to a text beside it
const AIR: f64 = 0.4;
/// From an element to its sign, and to the end of the sign's bar
pub(super) const REST: f64 = 2.0;
const FAR: f64 = REST + 1.4;
/// How often the columns get wider for a text before it is set smaller instead
const ROUNDS_MAX: usize = 16;

/// The places from left to right
pub(super) struct Across {
    /// Of the frame
    pub width: f64,
    /// Where the line of each net stands
    pub tracks: Vec<f64>,
    /// The left end and the width of each column of elements
    pub columns: Vec<(f64, f64)>,
}

/// What the parts need from left to right
struct Needs {
    left: f64,
    columns: Vec<f64>,
    right: f64,
    /// Of the frame
    width: f64,
}

/// The free room in a rung, from left to right
#[derive(Clone, Copy)]
pub(super) struct Room {
    pub from: f64,
    pub to: f64,
}

impl Room {
    fn width(self) -> f64 {
        (self.to - self.from).max(0.0)
    }

    /// Where the middle of something as wide as `width` is, as near to `x` as the room lets it
    pub(super) fn middle(self, x: f64, width: f64) -> f64 {
        let (first, last) = (self.from + width / 2.0, self.to - width / 2.0);
        match first <= last {
            true => x.clamp(first, last),
            false => (self.from + self.to) / 2.0,
        }
    }
}

/// Where in a rung something is
#[derive(Clone, Copy)]
pub(super) enum Part {
    Above,
    /// Below the line of this number
    Below(usize),
}

/// A sign at the end of an element that lies
pub(super) struct Sign {
    pub x: f64,
    pub label_x: f64,
    /// Above or below the symbol and not beside it, where the name has more room
    pub is_far: bool,
}

/// The name of a pin at the edge of the frame
pub(super) struct PinLabel {
    pub net: usize,
    pub is_left: bool,
    pub line: usize,
    pub lines: Vec<String>,
}

/// Lines of text with their common middle
pub(super) struct Lines {
    pub lines: Vec<String>,
    pub x: f64,
}

impl Ladder<'_> {
    pub(super) fn across(&self, width: f64) -> Across {
        let mut needs = self.least(width);
        for _ in 0..ROUNDS_MAX {
            let across = self.spread(&needs);
            if !self.widen(&across, &mut needs) {
                return across;
            }
        }
        self.spread(&needs)
    }

    /// What the elements need without their texts
    fn least(&self, width: f64) -> Needs {
        let mut columns = vec![0.0_f64; self.levels_max + 1];
        for rung in &self.rungs {
            let (column, own) = match rung {
                Rung::Element { element, ends } => {
                    let element = &self.of.elements[*element];
                    let own = match element.symbol {
                        Symbol::Block => self.block(rung, 0.0).map_or(0.0, |b| b.size.width),
                        _ => 2.0 * REACH,
                    };
                    (ends.column, own + 2.0 * LEAD)
                }
                Rung::Hanging { net, is_before, .. } => {
                    (self.beside(*net, *is_before), LEAD + 2.0 * REACH + FAR)
                }
                Rung::Header(_) | Rung::Between { .. } | Rung::Name { .. } | Rung::Pin => continue,
            };
            columns[column] = columns[column].max(own);
        }
        let rails = [false, true].map(|is_below| {
            let labels = self.rail_labels(is_below, width);
            labels.iter().map(|(_, l)| rail_width(l)).sum::<f64>() + 2.0 * GAP
        });
        Needs {
            left: GAP,
            columns,
            right: GAP,
            width: width.max(rails[0]).max(rails[1]),
        }
    }

    /// The column left or right of a net
    fn beside(&self, net: usize, is_before: bool) -> usize {
        self.levels[net] - usize::from(is_before)
    }

    /// Gives each part what it needs, and the columns what is left of the width
    fn spread(&self, needs: &Needs) -> Across {
        let mut counts = vec![0_usize; self.levels_max + 1];
        for (net, _) in self.lines.iter().enumerate().filter(|(_, l)| !l.is_empty()) {
            let own = &mut counts[self.levels[net]];
            *own = (*own).max(self.tracks[net] + 1);
        }
        let lines = counts.iter().sum::<usize>() as f64 * PITCH;
        let least = needs.left + lines + needs.columns.iter().sum::<f64>() + needs.right;
        let used = needs.columns.iter().filter(|c| **c > 0.0).count();
        let more = (needs.width - least).max(0.0) / used.max(1) as f64;
        let mut x = needs.left;
        let mut starts = Vec::new();
        let mut columns = Vec::new();
        for (count, column) in counts.iter().zip(&needs.columns) {
            starts.push(x);
            x += *count as f64 * PITCH;
            let own = if *column > 0.0 { column + more } else { 0.0 };
            columns.push((x, own));
            x += own;
        }
        let tracks = self.levels.iter().zip(&self.tracks);
        Across {
            width: needs.width.max(least),
            tracks: tracks
                .map(|(level, track)| starts[*level] + (*track as f64 + 0.5) * PITCH)
                .collect(),
            columns,
        }
    }

    /// Gives more room where a word does not fit; whether there was one
    fn widen(&self, across: &Across, needs: &mut Needs) -> bool {
        let mut is_wider = false;
        let mut more = |need: &mut f64, now: f64, by: f64| {
            if by > 1e-6 {
                *need = need.max(now + by);
                is_wider = true;
            }
        };
        for (i, rung) in self.rungs.iter().enumerate() {
            for label in self.pin_labels(across, i) {
                let by = widest(&label.lines) - self.pin_room(across, i, &label).width();
                let need = match label.is_left {
                    true => &mut needs.left,
                    false => &mut needs.right,
                };
                let now = *need;
                more(need, now, by);
            }
            let Some((column, x)) = self.middle(across, rung) else {
                // It has the whole frame
                let by = self.lack(across, i);
                more(&mut needs.width, across.width, by);
                continue;
            };
            let mut by = self.lack(across, i);
            if let Some(element) = self.element(rung) {
                let last = self.last_line(rung);
                for (texts, part) in [
                    (&element.names, Part::Above),
                    (&element.notes, Part::Below(last)),
                ] {
                    let is_inside = matches!(part, Part::Above) && element.symbol == Symbol::Block;
                    let room = self.room(across, i, part, x).width();
                    let words = texts.iter().map(|t| widest_word(t));
                    if !is_inside {
                        by = by.max(words.fold(0.0, f64::max) - room);
                    }
                }
            }
            more(&mut needs.columns[column], across.columns[column].1, by);
        }
        is_wider
    }

    /// How much room the sign, the header or the name of a rung lacks
    fn lack(&self, across: &Across, rung: usize) -> f64 {
        match &self.rungs[rung] {
            Rung::Header(repeat) => {
                let words = self.of.repeats[*repeat]
                    .header
                    .iter()
                    .map(|t| widest_word(t));
                words.fold(0.0, f64::max) + ARROW - self.header_room(across, rung).width()
            }
            Rung::Hanging { far, .. } => {
                let (part, x) = (self.part_of(*far), self.x(across, rung));
                width_of(&self.of.nets[*far].label) - self.room(across, rung, part, x).width()
            }
            Rung::Between { nets, .. } => {
                let of = |net: usize| width_of(&self.of.nets[net].label);
                let both = of(nets.0) + of(nets.1) + 2.0 * AIR;
                both.max(2.0 * (REACH + FAR)) - self.frame(across).width()
            }
            Rung::Name { net } => {
                let name = width_of(&self.of.nets[*net].label);
                name - self.name_room(across, rung, *net).0.width()
            }
            Rung::Element { .. } | Rung::Pin => 0.0,
        }
    }

    fn frame(&self, across: &Across) -> Room {
        Room {
            from: EDGE,
            to: across.width - EDGE,
        }
    }

    pub(super) fn element(&self, rung: &Rung) -> Option<&Element> {
        match rung {
            Rung::Element { element, .. }
            | Rung::Hanging { element, .. }
            | Rung::Between { element, .. } => Some(&self.of.elements[*element]),
            Rung::Header(_) | Rung::Name { .. } | Rung::Pin => None,
        }
    }

    /// The last line of a rung: a box has several
    pub(super) fn last_line(&self, rung: &Rung) -> usize {
        match rung {
            Rung::Element { ends, .. } => ends.left.len().max(ends.right.len()).max(1) - 1,
            _ => 0,
        }
    }

    /// The column of what is in a rung, and the middle of it; `None` for what is in no column
    fn middle(&self, across: &Across, rung: &Rung) -> Option<(usize, f64)> {
        let centre = |column: usize| across.columns[column].0 + across.columns[column].1 / 2.0;
        match rung {
            Rung::Element { ends, .. } => Some((ends.column, centre(ends.column))),
            Rung::Hanging { net, is_before, .. } => {
                let column = self.beside(*net, *is_before);
                // Nearer to its line where the sign needs the room
                let by = (FAR + REACH - across.columns[column].1 / 2.0).max(0.0);
                let by = if *is_before { by } else { -by };
                Some((column, centre(column) + by))
            }
            Rung::Name { net } => {
                let level = self.levels[*net];
                let has_width = |c: &usize| across.columns[*c].1 > 0.0;
                let near = [Some(level), level.checked_sub(1)];
                let column = near.into_iter().flatten().find(has_width)?;
                Some((column, centre(column)))
            }
            Rung::Header(_) | Rung::Between { .. } | Rung::Pin => None,
        }
    }

    /// The middle of the element of a rung
    pub(super) fn x(&self, across: &Across, rung: usize) -> f64 {
        let own = self.middle(across, &self.rungs[rung]);
        own.map_or(across.width / 2.0, |(_, x)| x)
    }

    /// Where the lines from rung to rung are that pass `part` of a rung
    fn passing(&self, across: &Across, rung: usize, part: Part) -> impl Iterator<Item = f64> {
        let nets = self.lines.iter().zip(&across.tracks);
        nets.filter_map(move |(lines, x)| {
            let (first, last) = (lines.first()?, lines.last()?);
            let passes = match part {
                Part::Above => *first < (rung, 0) && *last >= (rung, 0),
                Part::Below(line) => *first <= (rung, line) && *last > (rung, line),
            };
            passes.then_some(*x)
        })
    }

    /// The free room around `x`
    pub(super) fn room(&self, across: &Across, rung: usize, part: Part, x: f64) -> Room {
        let mut room = self.frame(across);
        for track in self.passing(across, rung, part) {
            if track <= x {
                room.from = room.from.max(track + AIR);
            } else {
                room.to = room.to.min(track - AIR);
            }
        }
        room
    }

    /// The widest free room between lines, of which `own` is one if it is there
    fn widest_room(&self, across: &Across, rung: usize, own: Option<f64>) -> Room {
        let passing = self.passing(across, rung, Part::Above);
        let mut tracks: Vec<f64> = passing.chain(own).collect();
        tracks.sort_by(f64::total_cmp);
        let frame = self.frame(across);
        let mut best = Room {
            from: frame.from,
            to: frame.from,
        };
        let mut from = frame.from;
        for to in tracks.into_iter().map(|t| t - AIR).chain([frame.to]) {
            let room = Room { from, to };
            if room.width() > best.width() {
                best = room;
            }
            from = to + 2.0 * AIR;
        }
        best
    }

    pub(super) fn header_room(&self, across: &Across, rung: usize) -> Room {
        self.widest_room(across, rung, None)
    }

    /// The room for the name of a node inside, and whether it is right of the node's line
    pub(super) fn name_room(&self, across: &Across, rung: usize, net: usize) -> (Room, bool) {
        let track = across.tracks[net];
        let room = self.widest_room(across, rung, Some(track));
        (room, room.from > track)
    }

    /// Where the sign of a net is
    pub(super) fn part_of(&self, net: usize) -> Part {
        match self.of.nets[net].role.is_below() {
            true => Part::Below(0),
            false => Part::Above,
        }
    }

    /// The sign of `net` at the left or the right end of the element that lies with its middle at `x`
    pub(super) fn sign(
        &self,
        across: &Across,
        (rung, x): (usize, f64),
        (net, is_left): (usize, bool),
    ) -> Sign {
        let label = width_of(&self.of.nets[net].label);
        let room = self.room(across, rung, self.part_of(net), x);
        let away = if is_left { -1.0 } else { 1.0 };
        let end = x + away * REACH;
        let beside = match is_left {
            true => end - AIR - room.from,
            false => room.to - end - AIR,
        };
        let is_far = label > beside;
        if is_far {
            let at = end + away * REST;
            return Sign {
                x: at,
                label_x: room.middle(at, label),
                is_far,
            };
        }
        let at = end + away * REST.max(AIR + label / 2.0);
        Sign {
            x: at,
            label_x: at,
            is_far,
        }
    }

    /// The box of a rung, its name broken for a column of `width`; `None` for another symbol
    pub(super) fn block<'r>(&self, rung: &'r Rung, width: f64) -> Option<Block<'r>> {
        let Rung::Element { element, ends } = rung else {
            return None;
        };
        let element = &self.of.elements[*element];
        if element.symbol != Symbol::Block {
            return None;
        }
        let ends = [&ends.left, &ends.right, &ends.rails].map(Vec::as_slice);
        let of = |names: Vec<String>| Block::of(self.of, element, ends, names);
        let room = width - 2.0 * LEAD - of(Vec::new()).inside();
        let names = element.names.iter().flat_map(|n| lines_of(n, room));
        Some(of(names.collect()))
    }

    /// The names of the pins that leave at a rung. Over its first line a name may have several lines.
    pub(super) fn pin_labels(&self, across: &Across, rung: usize) -> Vec<PinLabel> {
        let own = self.exits.iter().filter(|(_, e)| e.rung == rung);
        own.map(|(net, exit)| {
            let mut label = PinLabel {
                net: *net,
                is_left: exit.is_left,
                line: exit.line,
                lines: vec![self.of.nets[*net].label.clone()],
            };
            if exit.line == 0 {
                let room = self.pin_room(across, rung, &label).width();
                label.lines = lines_of(&label.lines[0], room);
                // The header of the repeat says which pins these are
                if let Some(short) = &self.of.nets[*net].short
                    && label.lines.len() > 1
                {
                    label.lines = vec![short.clone()];
                }
            }
            label
        })
        .collect()
    }

    /// The room of a pin's name, from the frame to the first thing
    fn pin_room(&self, across: &Across, rung: usize, label: &PinLabel) -> Room {
        let frame = self.frame(across);
        let part = match label.line.checked_sub(1) {
            None => Part::Above,
            Some(line) => Part::Below(line),
        };
        let x = if label.is_left { frame.from } else { frame.to };
        let mut room = self.room(across, rung, part, x);
        let own = &self.rungs[rung];
        if self.element(own).is_some() {
            let x = self.x(across, rung);
            let column = self.middle(across, own).map_or(0, |(column, _)| column);
            let half = match self.block(own, across.columns[column].1) {
                Some(block) => block.size.width / 2.0,
                None => REACH,
            };
            match label.is_left {
                true => room.to = room.to.min(x - half - AIR),
                false => room.from = room.from.max(x + half + AIR),
            }
        }
        room
    }

    /// Texts broken for the room at a part of a rung, with their middle as near to `x` as it goes
    pub(super) fn texts(
        &self,
        across: &Across,
        (rung, x): (usize, f64),
        part: Part,
        texts: &[String],
    ) -> Lines {
        let room = self.room(across, rung, part, x);
        let lines: Vec<String> = texts
            .iter()
            .flat_map(|t| lines_of(t, room.width()))
            .collect();
        Lines {
            x: room.middle(x, widest(&lines)),
            lines,
        }
    }

    /// The lines of a header: its lists stay under each other
    pub(super) fn header_lines(&self, across: &Across, rung: usize, repeat: usize) -> Vec<String> {
        let room = self.header_room(across, rung).width() - ARROW;
        let own = self.of.repeats[repeat].header.iter();
        own.flat_map(|line| lines_of(line, room)).collect()
    }

    /// The supplies with a pin at the top, or the grounds and negative supplies with one at the bottom, each with its
    /// name in lines: whole where all of them fit side by side in `width`
    pub(super) fn rail_labels(&self, is_below: bool, width: f64) -> Vec<(usize, Vec<String>)> {
        let nets = self.of.nets.iter().enumerate();
        let own = nets.filter(|(_, n)| {
            n.role != Role::Signal && n.role.is_below() == is_below && !n.pins.is_empty()
        });
        let whole: Vec<_> = own.map(|(net, n)| (net, vec![n.label.clone()])).collect();
        let all: f64 = whole.iter().map(|(_, l)| rail_width(l)).sum();
        if all + 2.0 * GAP <= width {
            return whole;
        }
        let broken = whole
            .into_iter()
            .map(|(net, l)| (net, lines_of(&l[0], 0.0)));
        broken.collect()
    }
}

/// The room of a supply or a ground at the edge of the frame
pub(super) fn rail_width(label: &[String]) -> f64 {
    widest(label).max(PITCH) + GAP
}
