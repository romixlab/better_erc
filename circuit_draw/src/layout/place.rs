//! From rows and channels to millimetres. Each row has a band of its own height, each channel its own width, so nothing
//! has to be moved out of the way of something else.

use super::block::Block;
use super::gather::{Element, Gathered, Role};
use super::order::{Plan, Row, Tap, Taps};
use super::pen::Pen;
use super::{FONT, LINE, Layout, Side, Symbol, TextRole, widest, width_of};
use paint_list::Align;
use paint_list::kurbo::{Point, Rect, Size};
use std::collections::BTreeMap;

/// Half the length of a symbol
pub(super) const REACH: f64 = 3.81;
/// Half its width, with a diode beside a contact and a question mark on the other side
pub(super) const HALF: f64 = 3.5;
/// From a line to what hangs on it, and from an element to its sign
pub(super) const LEAD: f64 = 1.27;
/// A sign with its name
pub(super) const SIGN: f64 = 4.0;
/// Between two lines of a box or a channel
pub(super) const PITCH: f64 = 2.54;
/// Between things in a row and between rows
pub(super) const GAP: f64 = 1.27;
/// From the frame to what is in it
const MARGIN: f64 = 5.08;
/// A pin that nothing joins, and one at a supply
const STUB: f64 = 2.54;
/// From the top of a box to its first line, and from its last one to the bottom
pub(super) const BOX_TOP: f64 = 3.81;
/// Left of the text of a header, for its arrow
pub(super) const ARROW: f64 = 2.5;

/// Texts of an element, those above it first
fn beside(element: &Element) -> Vec<(String, TextRole)> {
    let names = element.names.iter().map(|t| (t.clone(), TextRole::Name));
    let notes = element.notes.iter().map(|t| (t.clone(), TextRole::Note));
    names.chain(notes).collect()
}

/// The room of an element that stands upright, with its texts right of it
struct Upright {
    /// From its left edge to its middle
    left: f64,
    right: f64,
    /// From one lead to the other
    height: f64,
}

/// The line of a net in a row, from left to right
struct Span {
    net: usize,
    row: usize,
    line: usize,
    from: f64,
    to: f64,
}

struct Placer<'a> {
    of: &'a Gathered,
    plan: &'a Plan,
    pen: Pen<'a>,
    /// The line of each row
    lines: Vec<f64>,
    channels: Vec<Channel>,
    /// The track of each net in its channel
    tracks: Vec<usize>,
    size: Size,
}

/// The places across of a channel and the column of elements right of it
#[derive(Clone, Copy, Default)]
struct Channel {
    /// Where things hang on lines from the left
    before: f64,
    /// Where lines run from row to row
    track: f64,
    /// Where things hang on lines to the right
    after: f64,
    column: f64,
    column_width: f64,
}

pub(super) fn place(of: &Gathered, plan: &Plan) -> Layout {
    let mut placer = Placer {
        of,
        plan,
        pen: Pen::new(of),
        lines: Vec::new(),
        channels: Vec::new(),
        tracks: Vec::new(),
        size: Size::ZERO,
    };
    placer.find_tracks();
    placer.find_widths();
    placer.find_heights();
    placer.pen.out.frame = placer.size.to_rect();
    placer.rows();
    placer.taps();
    placer.nets();
    placer.rail_pins(Side::Top);
    placer.rail_pins(Side::Bottom);
    placer.pen.finish()
}

/// The track of each net in its channel, from the rows and lines on which each one is, from the top. Nets of a channel
/// that are in the same row get tracks of their own, also where they need no line from row to row: the end of one may
/// not touch the line of another.
pub(super) fn tracks(
    lines: &[Vec<(usize, usize)>],
    levels: &[usize],
    levels_max: usize,
) -> Vec<usize> {
    let mut out = vec![0; lines.len()];
    let mut nets: Vec<usize> = (0..lines.len()).filter(|n| !lines[*n].is_empty()).collect();
    nets.sort_by_key(|n| (lines[*n][0].0, *n));
    // The last row in which each track of a channel is taken
    let mut taken: Vec<Vec<usize>> = vec![Vec::new(); levels_max + 1];
    for net in nets {
        let own = &lines[net];
        let (first, last) = (own[0].0, own[own.len() - 1].0);
        let tracks = &mut taken[levels[net]];
        let free = tracks.iter().position(|until| *until < first);
        let track = free.unwrap_or(tracks.len());
        if track == tracks.len() {
            tracks.push(last);
        } else {
            tracks[track] = last;
        }
        out[net] = track;
    }
    out
}

impl Placer<'_> {
    /// The rows and lines on which each net is, from the top
    fn lines_of(&self) -> Vec<Vec<(usize, usize)>> {
        let mut out = vec![Vec::new(); self.of.nets.len()];
        for (row, what) in self.plan.rows.iter().enumerate() {
            match what {
                Row::Element {
                    element,
                    left,
                    right,
                    ..
                } => {
                    for (line, end) in left.iter().enumerate().chain(right.iter().enumerate()) {
                        out[self.of.elements[*element].ends[*end].net].push((row, line));
                    }
                }
                Row::Line { net } => out[*net].push((row, 0)),
                Row::Header(_) | Row::Stub | Row::Between(_) => {}
            }
        }
        out
    }

    fn find_tracks(&mut self) {
        let (levels, levels_max) = (&self.plan.levels, self.plan.levels_max);
        self.tracks = tracks(&self.lines_of(), levels, levels_max);
    }

    /// The nets at the far ends of an element that stands upright: above and below
    fn far(&self, element: usize, net: Option<usize>) -> Vec<usize> {
        let pair = self.of.elements[element].pair();
        let own = pair.map(|(a, b)| [a, b]).into_iter().flatten();
        own.filter(|n| Some(*n) != net).collect()
    }

    fn upright(&self, element: usize, net: Option<usize>) -> Upright {
        let own = &self.of.elements[element];
        let texts = beside(own);
        let text = texts.iter().map(|(t, _)| width_of(t)).fold(0.0, f64::max);
        let far = self.far(element, net);
        let sign = far.iter().map(|n| width_of(self.pen.label(*n)) / 2.0);
        let sign = sign.fold(0.0, f64::max);
        Upright {
            left: HALF.max(sign),
            right: (HALF + text).max(sign) + GAP,
            height: (2.0 * REACH).max(texts.len() as f64 * LINE) + 2.0 * LEAD,
        }
    }

    fn tap_width(&self, taps: &Taps, tap: Tap) -> f64 {
        match tap {
            Tap::Name(net) => width_of(self.pen.label(net)) + 2.0 * GAP,
            Tap::Element(element) => {
                let room = self.upright(element, Some(taps.net));
                room.left + room.right
            }
        }
    }

    fn block<'r>(&self, element: &Element, row: &'r Row) -> Block<'r> {
        let ends = match row {
            Row::Element {
                left, right, rails, ..
            } => [left, right, rails].map(Vec::as_slice),
            _ => [&[][..]; 3],
        };
        Block::of(self.of, element, ends, element.names.clone())
    }

    fn find_widths(&mut self) {
        let mut before = vec![0.0_f64; self.plan.levels_max + 1];
        let mut after = before.clone();
        let mut columns = before.clone();
        for taps in &self.plan.taps {
            let own: f64 = taps.taps.iter().map(|t| self.tap_width(taps, *t)).sum();
            let level = self.plan.levels[taps.net];
            let zone = if taps.is_before {
                &mut before[level]
            } else {
                &mut after[level]
            };
            *zone = zone.max(own + GAP);
        }
        for row in &self.plan.rows {
            if let Row::Element {
                element, column, ..
            } = row
            {
                let element = &self.of.elements[*element];
                let own = match element.symbol {
                    Symbol::Block => self.block(element, row).size.width,
                    _ => widest(&element.names)
                        .max(widest(&element.notes))
                        .max(2.0 * REACH),
                };
                let notes = widest(&element.notes);
                columns[*column] = columns[*column].max(own.max(notes) + 2.0 * LEAD);
            }
        }
        let mut tracks = vec![1; self.plan.levels_max + 1];
        for (net, track) in self.tracks.iter().enumerate() {
            let own = &mut tracks[self.plan.levels[net]];
            *own = (*own).max(track + 1);
        }
        let mut x = MARGIN;
        for level in 0..tracks.len() {
            let mut channel = Channel {
                before: x,
                ..Channel::default()
            };
            x += before[level];
            channel.track = x;
            x += tracks[level] as f64 * PITCH;
            channel.after = x;
            x += after[level];
            channel.column = x;
            channel.column_width = columns[level];
            x += columns[level];
            self.channels.push(channel);
        }
        let mut width = x + MARGIN;
        for row in &self.plan.rows {
            let own: f64 = match row {
                Row::Header(repeat) => ARROW + widest(&self.of.repeats[*repeat].header),
                Row::Between(elements) => {
                    let rooms = elements.iter().map(|e| self.upright(*e, None));
                    rooms.map(|r| r.left + r.right).sum()
                }
                Row::Element { .. } | Row::Line { .. } | Row::Stub => 0.0,
            };
            width = width.max(own + 2.0 * MARGIN);
        }
        for is_below in [false, true] {
            let own: f64 = self.rails(is_below).map(|n| self.rail_width(n)).sum();
            width = width.max(own + 2.0 * GAP);
        }
        self.size.width = width;
    }

    /// What has a sign and a pin, at the top or at the bottom
    fn rails(&self, is_below: bool) -> impl Iterator<Item = usize> {
        let nets = self.of.nets.iter().enumerate();
        nets.filter(move |(_, n)| {
            n.role != Role::Signal && n.role.is_below() == is_below && !n.pins.is_empty()
        })
        .map(|(i, _)| i)
    }

    fn rail_width(&self, net: usize) -> f64 {
        width_of(self.pen.label(net)).max(PITCH) + GAP
    }

    /// How far a row goes above and below its line
    fn room(&self, row: &Row) -> (f64, f64) {
        match row {
            Row::Header(repeat) => {
                let lines = self.of.repeats[*repeat].header.len();
                (FONT + GAP, (lines - 1) as f64 * LINE + GAP / 2.0)
            }
            Row::Element { element, .. } => {
                let own = &self.of.elements[*element];
                let notes = own.notes.len() as f64 * LINE;
                if own.symbol != Symbol::Block {
                    return (HALF + own.names.len() as f64 * LINE, HALF + notes);
                }
                let (above, below) = self.block(own, row).room(&self.pen, own);
                (above, below + notes)
            }
            Row::Line { .. } | Row::Stub => (GAP, GAP),
            Row::Between(elements) => {
                let heights = elements.iter().map(|e| self.upright(*e, None).height);
                let half = heights.fold(0.0, f64::max) / 2.0 + SIGN;
                (half, half)
            }
        }
    }

    fn find_heights(&mut self) {
        let mut rooms: Vec<(f64, f64)> = self.plan.rows.iter().map(|r| self.room(r)).collect();
        for taps in &self.plan.taps {
            let own = &mut rooms[taps.row];
            for tap in &taps.taps {
                match tap {
                    Tap::Name(_) => own.0 = own.0.max(LINE),
                    Tap::Element(element) => {
                        let height = self.upright(*element, Some(taps.net)).height + SIGN;
                        let far = self.far(*element, Some(taps.net));
                        if far.iter().any(|n| self.pen.is_below(*n)) {
                            own.1 = own.1.max(height + taps.line as f64 * PITCH);
                        } else {
                            own.0 = own.0.max(height);
                        }
                    }
                }
            }
        }
        let mut y = MARGIN;
        for (above, below) in rooms {
            self.lines.push(y + above);
            y += above + below + GAP;
        }
        self.size.height = y + MARGIN - GAP;
    }

    fn y(&self, row: usize, line: usize) -> f64 {
        self.lines[row] + line as f64 * PITCH
    }

    fn track(&self, net: usize) -> f64 {
        let channel = &self.channels[self.plan.levels[net]];
        channel.track + (self.tracks[net] as f64 + 0.5) * PITCH
    }

    fn rows(&mut self) {
        for (i, row) in self.plan.rows.iter().enumerate() {
            let y = self.y(i, 0);
            match row {
                Row::Header(repeat) => {
                    let own = &self.of.repeats[*repeat];
                    self.pen.header(own, &own.header, Point::new(MARGIN, y));
                }
                Row::Element {
                    element,
                    column,
                    left,
                    ..
                } => {
                    let channel = self.channels[*column];
                    let middle = channel.column + channel.column_width / 2.0;
                    let own = &self.of.elements[*element];
                    if own.symbol == Symbol::Block {
                        let block = self.block(own, row);
                        let below = block.draw(&mut self.pen, own, Point::new(middle, y));
                        self.notes(own, Point::new(middle, below));
                    } else {
                        self.lying(own, Point::new(middle, y), left.first() == Some(&0));
                    }
                }
                Row::Between(elements) => {
                    let mut x = MARGIN;
                    for element in elements {
                        let room = self.upright(*element, None);
                        let ends = self.far(*element, None);
                        let is_turned = self.pen.is_below(ends[0]) && !self.pen.is_below(ends[1]);
                        let (top, bottom) = match is_turned {
                            true => (ends[1], ends[0]),
                            false => (ends[0], ends[1]),
                        };
                        let half = room.height / 2.0;
                        let at = Point::new(x + room.left, y);
                        self.standing(*element, at, !is_turned);
                        let edge = |d: f64| Point::new(at.x, y + d);
                        self.pen.wire(top, edge(-half), edge(-REACH));
                        self.pen.wire(bottom, edge(REACH), edge(half));
                        self.pen.sign(top, edge(-half), at.x, true);
                        self.pen.sign(bottom, edge(half), at.x, false);
                        x += room.left + room.right;
                    }
                }
                Row::Line { .. } | Row::Stub => {}
            }
        }
    }

    /// An element that lies in its row, with its names above and its notes below
    fn lying(&mut self, element: &Element, at: Point, is_first_left: bool) {
        self.pen.lying(element, at, is_first_left);
        let top = at.y - HALF - (element.names.len() as f64 - 1.0) * LINE - 0.25 * FONT;
        for (i, name) in element.names.iter().enumerate() {
            let y = top + i as f64 * LINE;
            self.pen
                .text(name, (at.x, y), Align::Middle, TextRole::Name);
        }
        self.notes(element, Point::new(at.x, at.y + HALF));
    }

    /// The notes of an element under what is at `at`
    fn notes(&mut self, element: &Element, at: Point) {
        for (i, note) in element.notes.iter().enumerate() {
            let y = at.y + 0.8 * FONT + i as f64 * LINE;
            self.pen
                .text(note, (at.x, y), Align::Middle, TextRole::Note);
        }
    }

    /// An element that stands upright, with its texts right of it
    fn standing(&mut self, index: usize, at: Point, is_first_up: bool) {
        let element = &self.of.elements[index];
        let (top, bottom) = (
            Point::new(at.x, at.y - REACH),
            Point::new(at.x, at.y + REACH),
        );
        let ends = if is_first_up {
            (top, bottom)
        } else {
            (bottom, top)
        };
        let rect = Rect::from_center_size(at, (2.0 * HALF, 2.0 * REACH));
        self.pen.element(element, rect, ends);
        let texts = beside(element);
        let first = at.y - texts.len() as f64 * LINE / 2.0 + 0.8 * FONT;
        for (i, (text, role)) in texts.iter().enumerate() {
            let y = first + i as f64 * LINE;
            self.pen.text(text, (at.x + HALF, y), Align::Start, *role);
        }
    }

    /// What hangs on the lines
    fn taps(&mut self) {
        for taps in &self.plan.taps {
            let channel = self.channels[self.plan.levels[taps.net]];
            let mut x = if taps.is_before {
                channel.before
            } else {
                channel.after
            };
            let y = self.y(taps.row, taps.line);
            for tap in &taps.taps {
                match tap {
                    Tap::Name(net) => {
                        let label = self.pen.label(*net).to_owned();
                        self.pen
                            .text(&label, (x + GAP, y - 0.5), Align::Start, TextRole::Name);
                    }
                    Tap::Element(element) => {
                        let room = self.upright(*element, Some(taps.net));
                        let Some(far) = self.far(*element, Some(taps.net)).pop() else {
                            continue;
                        };
                        let is_down = self.pen.is_below(far);
                        let sign = if is_down { 1.0 } else { -1.0 };
                        let edge = |d: f64| Point::new(x + room.left, y + sign * d);
                        let half = room.height / 2.0;
                        let pair = self.of.elements[*element].pair();
                        let is_first_near = pair.is_some_and(|(a, _)| a == taps.net);
                        self.standing(*element, edge(half), is_first_near == is_down);
                        self.pen.wire(taps.net, edge(0.0), edge(half - REACH));
                        self.pen.wire(far, edge(half + REACH), edge(room.height));
                        self.pen
                            .sign(far, edge(room.height), x + room.left, !is_down);
                    }
                }
                x += self.tap_width(taps, *tap);
            }
        }
    }

    /// The lines in the rows, from a net's place in its channel to its element, to its pin and to what hangs on it
    fn spans(&self) -> Vec<Span> {
        let mut spans = Vec::new();
        for (i, row) in self.plan.rows.iter().enumerate() {
            match row {
                Row::Element {
                    element,
                    column,
                    left,
                    right,
                    ..
                } => {
                    let own = &self.of.elements[*element];
                    let channel = self.channels[*column];
                    let middle = channel.column + channel.column_width / 2.0;
                    let half = match own.symbol {
                        Symbol::Block => self.block(own, row).size.width / 2.0,
                        _ => REACH,
                    };
                    for (line, end) in left.iter().enumerate() {
                        let net = own.ends[*end].net;
                        let (from, to) = (self.track(net), middle - half);
                        spans.push(Span {
                            net,
                            row: i,
                            line,
                            from,
                            to,
                        });
                    }
                    for (line, end) in right.iter().enumerate() {
                        let net = own.ends[*end].net;
                        let (from, to) = (middle + half, self.track(net));
                        spans.push(Span {
                            net,
                            row: i,
                            line,
                            from,
                            to,
                        });
                    }
                }
                Row::Line { net } => {
                    let at = self.track(*net);
                    spans.push(Span {
                        net: *net,
                        row: i,
                        line: 0,
                        from: at,
                        to: at,
                    });
                }
                Row::Header(_) | Row::Stub | Row::Between(_) => {}
            }
        }
        for span in &mut spans {
            let is_here = |net, row, line| (net, row, line) == (span.net, span.row, span.line);
            let exit = self.plan.exits.get(&span.net);
            let side = exit.filter(|(row, line, _)| is_here(span.net, *row, *line));
            let taps = self.plan.taps.iter();
            let own: Vec<&Taps> = taps.filter(|t| is_here(t.net, t.row, t.line)).collect();
            match side {
                Some((_, _, Side::Right)) => span.to = self.size.width,
                Some(_) => span.from = 0.0,
                None => {}
            }
            for taps in own {
                let (first, last) = self.reach(taps);
                span.from = span.from.min(first);
                span.to = span.to.max(last);
            }
        }
        spans
    }

    /// The lines of the nets, and the pins at their ends
    fn nets(&mut self) {
        let mut joints: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        for span in self.spans() {
            let y = self.y(span.row, span.line);
            // In two parts where it goes across the line from row to row: a join there, not a crossing
            let track = self.track(span.net);
            if span.from < track && track < span.to {
                self.pen.wire(span.net, (span.from, y), (track, y));
                self.pen.wire(span.net, (track, y), (span.to, y));
            } else {
                self.pen.wire(span.net, (span.from, y), (span.to, y));
            }
            joints.entry(span.net).or_default().push(y);
        }
        for (net, ys) in joints {
            let x = self.track(net);
            let from = ys.iter().copied().fold(f64::INFINITY, f64::min);
            let to = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            self.pen.wire(net, (x, from), (x, to));
        }
        for (net, (row, line, side)) in &self.plan.exits {
            let y = self.y(*row, *line);
            let (x, inside, away, align) = match side {
                Side::Right => (self.size.width, -STUB, 1.0, Align::Start),
                _ => (0.0, STUB, -1.0, Align::End),
            };
            if matches!(self.plan.rows[*row], Row::Stub) {
                self.pen.wire(*net, (x, y), (x + inside, y));
            }
            let label = self.pen.label(*net).to_owned();
            self.pen
                .text(&label, (x + away, y + 0.3 * FONT), align, TextRole::Name);
            self.pen.pins(*net, *side, Point::new(x, y));
        }
    }

    /// From where to where a line has to go for what hangs on it
    fn reach(&self, taps: &Taps) -> (f64, f64) {
        let channel = &self.channels[self.plan.levels[taps.net]];
        let mut x = if taps.is_before {
            channel.before
        } else {
            channel.after
        };
        let (mut first, mut last) = (f64::INFINITY, f64::NEG_INFINITY);
        for tap in &taps.taps {
            let width = self.tap_width(taps, *tap);
            let (from, to) = match tap {
                Tap::Name(_) => (x + GAP, x + width - GAP),
                Tap::Element(element) => {
                    let at = x + self.upright(*element, Some(taps.net)).left;
                    (at, at)
                }
            };
            first = first.min(from);
            last = last.max(to);
            x += width;
        }
        (first, last)
    }

    /// The supplies along the top of the frame, or the grounds and the negative supplies along the bottom
    fn rail_pins(&mut self, side: Side) {
        let (is_below, y, inside, text_y) = match side {
            Side::Top => (false, 0.0, STUB, -1.0),
            _ => {
                let bottom = self.size.height;
                (true, bottom, -STUB, bottom + 0.4 + FONT)
            }
        };
        let nets: Vec<usize> = self.rails(is_below).collect();
        let mut x = GAP;
        for net in nets {
            let width = self.rail_width(net);
            let at = Point::new(x + width / 2.0, y);
            self.pen.wire(net, at, (at.x, y + inside));
            let label = self.pen.label(net).to_owned();
            self.pen
                .text(&label, (at.x, text_y), Align::Middle, TextRole::Name);
            self.pen.pins(net, side, at);
            x += width;
        }
    }
}
