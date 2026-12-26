//! What stands left and right of what, and in which row. Nodes are put in an order from the left pins to the right ones;
//! an element stands between its nodes, so every node of it is on one side of it for certain.

use super::Side;
use super::gather::{Element, Gathered, Key, Role};
use std::collections::{BTreeMap, VecDeque};

/// What hangs on a line
#[derive(Clone, Copy, Debug)]
pub(super) enum Tap {
    /// An element to a supply or a ground, by index
    Element(usize),
    /// The name of a node inside the chip
    Name(usize),
}

/// What a row holds
#[derive(Debug)]
pub(super) enum Row {
    /// The header of a repeat, by index
    Header(usize),
    /// An element between the channels `column` and `column + 1`, with the ends that go left and right, each on a line
    /// of its own, and those at a supply or a ground
    Element {
        element: usize,
        column: usize,
        left: Vec<usize>,
        right: Vec<usize>,
        rails: Vec<usize>,
    },
    /// A line of one node for its pin or for what hangs on it
    Line { net: usize },
    /// A pin that no element joins
    Stub,
    /// Elements between two signs
    Between(Vec<usize>),
}

/// Elements that hang on the line `line` of the row `row`, in the channel left (`is_before`) or right of the lines that
/// join rows
#[derive(Debug)]
pub(super) struct Taps {
    pub row: usize,
    pub line: usize,
    pub net: usize,
    pub is_before: bool,
    pub taps: Vec<Tap>,
}

pub(super) struct Plan {
    pub rows: Vec<Row>,
    /// The channel of each net
    pub levels: Vec<usize>,
    pub levels_max: usize,
    pub taps: Vec<Taps>,
    /// Row, line and side of the pin of each net that has one
    pub exits: BTreeMap<usize, (usize, usize, Side)>,
}

/// Two nets that an element puts left and right of each other
#[derive(Clone, Copy)]
struct Link {
    a: usize,
    b: usize,
    /// Whether both may as well be on the left: terminals of a box that does not say which one is an output
    is_loose: bool,
}

/// The links of an element: from the inputs to the outputs, else from its first net to the others
fn links(element: &Element, is_signal: &dyn Fn(usize) -> bool) -> Vec<Link> {
    if let Some((a, b)) = element.pair() {
        let is_through = is_signal(a) && is_signal(b);
        let link = Link {
            a,
            b,
            is_loose: false,
        };
        return is_through.then_some(link).into_iter().collect();
    }
    let ends = element.ends.iter().filter(|e| is_signal(e.net));
    let (outputs, inputs): (Vec<_>, Vec<_>) = ends.partition(|e| e.is_output);
    let nets = |ends: Vec<&super::gather::End>| ends.iter().map(|e| e.net).collect::<Vec<_>>();
    let (inputs, outputs) = (nets(inputs), nets(outputs));
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let is_loose = inputs.is_empty() || outputs.is_empty();
    if let (Some(first_in), Some(first_out)) = (inputs.first(), outputs.first()) {
        pairs.extend(outputs.iter().map(|o| (*first_in, *o)));
        pairs.extend(inputs.iter().skip(1).map(|i| (*i, *first_out)));
    } else if let Some((first, others)) = [inputs, outputs].concat().split_first() {
        pairs.extend(others.iter().map(|n| (*first, *n)));
    }
    let apart = pairs.into_iter().filter(|(a, b)| a != b);
    apart.map(|(a, b)| Link { a, b, is_loose }).collect()
}

/// The nets that lines join, with the way each one is reached from the pins
struct Order<'a> {
    of: &'a Gathered,
    /// The nets linked with each one, and whether loosely
    next: Vec<Vec<(usize, bool)>>,
    /// The side of the pin of each net
    sides: Vec<Option<Side>>,
}

fn across(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        _ => Side::Left,
    }
}

impl<'a> Order<'a> {
    fn new(of: &'a Gathered, links: &[Link]) -> Order<'a> {
        let mut next = vec![Vec::new(); of.nets.len()];
        for link in links {
            next[link.a].push((link.b, link.is_loose));
            next[link.b].push((link.a, link.is_loose));
        }
        let mut order = Order {
            of,
            next,
            sides: vec![None; of.nets.len()],
        };
        order.find_sides();
        order
    }

    fn is_signal(&self, net: usize) -> bool {
        self.of.nets[net].role == Role::Signal
    }

    /// Each pin goes on its own side, one without a side across from the pin before it
    fn find_sides(&mut self) {
        let count = self.of.nets.len();
        let mut then: Vec<Option<Side>> = vec![None; count];
        let mut queue = VecDeque::new();
        for net in 0..count {
            let mut pins = self.of.nets[net].pins.iter().filter_map(|p| p.side);
            let own = pins.find(|s| matches!(s, Side::Left | Side::Right));
            if let Some(side) = own.filter(|_| self.is_signal(net)) {
                self.sides[net] = Some(side);
                then[net] = Some(across(side));
                queue.push_back(net);
            }
        }
        // Then those that no pin with a side reaches: from the node that most elements join, the common one of a
        // multiplexer
        let mut starts: Vec<usize> = (0..count).filter(|n| self.is_signal(*n)).collect();
        starts.sort_by_key(|n| {
            (
                self.of.nets[*n].pins.is_empty(),
                usize::MAX - self.next[*n].len(),
                *n,
            )
        });
        let mut starts = starts.into_iter();
        loop {
            while let Some(net) = queue.pop_front() {
                let side = then[net].unwrap_or(Side::Right);
                for (to, _) in self.next[net].clone() {
                    if then[to].is_none() {
                        self.reach(to, side, &mut then);
                        queue.push_back(to);
                    }
                }
            }
            let Some(start) = starts.find(|n| then[*n].is_none()) else {
                break;
            };
            self.reach(start, Side::Left, &mut then);
            queue.push_back(start);
        }
    }

    /// Gives a net the side; the pins after it go across from it, or on the same side after a node inside
    fn reach(&mut self, net: usize, side: Side, then: &mut [Option<Side>]) {
        let has_pin = !self.of.nets[net].pins.is_empty();
        self.sides[net] = has_pin.then_some(side);
        then[net] = Some(if has_pin { across(side) } else { side });
    }

    /// The channel of each net: right of every net that is linked with it and comes before it
    fn levels(&self) -> Vec<usize> {
        let count = self.of.nets.len();
        let rank = |net: usize| match self.sides[net] {
            Some(Side::Right) => 2,
            Some(_) => 0,
            None => 1,
        };
        // How far each net is from a left pin, or from the first of nets without one
        let mut far: Vec<Option<usize>> = vec![None; count];
        let mut queue: VecDeque<usize> = (0..count).filter(|n| rank(*n) == 0).collect();
        queue.iter().for_each(|n| far[*n] = Some(0));
        let mut rest = 0..count;
        loop {
            while let Some(net) = queue.pop_front() {
                let steps = far[net].unwrap_or_default() + 1;
                for (to, _) in &self.next[net] {
                    if far[*to].is_none() {
                        far[*to] = Some(steps);
                        queue.push_back(*to);
                    }
                }
            }
            let Some(start) = rest.find(|n| far[*n].is_none()) else {
                break;
            };
            far[start] = Some(0);
            queue.push_back(start);
        }
        let mut sorted: Vec<usize> = (0..count).collect();
        sorted.sort_by_key(|n| (rank(*n), far[*n], *n));
        let mut place = vec![0; count];
        sorted.iter().enumerate().for_each(|(i, n)| place[*n] = i);
        let mut levels = vec![0; count];
        for net in sorted {
            let is_left = |n: usize| self.sides[n] == Some(Side::Left);
            let before = self.next[net].iter().filter(|(n, is_loose)| {
                place[*n] < place[net] && !(*is_loose && is_left(*n) && is_left(net))
            });
            levels[net] = before.map(|(n, _)| levels[*n] + 1).max().unwrap_or(0);
        }
        levels
    }

    /// The number of its group for each net: nets that links join are in one
    fn groups(&self) -> Vec<usize> {
        let mut group = vec![usize::MAX; self.of.nets.len()];
        for start in 0..group.len() {
            let mut open = vec![start];
            while let Some(net) = open.pop() {
                if group[net] == usize::MAX {
                    group[net] = start;
                    open.extend(self.next[net].iter().map(|(to, _)| *to));
                }
            }
        }
        group
    }
}

/// The channel and the side of each net, and which elements belong together
pub(super) struct Arranged {
    /// The channel of each net
    pub levels: Vec<usize>,
    pub levels_max: usize,
    /// The side of the pin of each net
    pub sides: Vec<Option<Side>>,
    /// Nets that no element joins with another
    pub is_single: Vec<bool>,
    pub groups: Vec<Group>,
    /// The elements that join no line
    pub between: Vec<usize>,
}

pub(super) fn arrange(of: &Gathered) -> Arranged {
    let is_signal = |net: usize| of.nets[net].role == Role::Signal;
    let links: Vec<_> = of
        .elements
        .iter()
        .flat_map(|e| links(e, &is_signal))
        .collect();
    let order = Order::new(of, &links);
    let mut levels = order.levels();
    let levels_max = levels.iter().copied().max().unwrap_or(0);
    let mut groups: BTreeMap<usize, Group> = BTreeMap::new();
    let group_of = order.groups();
    for (net, group) in group_of.iter().enumerate().filter(|(n, _)| is_signal(*n)) {
        if order.next[net].is_empty() && order.sides[net] == Some(Side::Right) {
            levels[net] = levels_max;
        }
        groups.entry(*group).or_default().nets.push(net);
    }
    let mut between = Vec::new();
    for (i, element) in of.elements.iter().enumerate() {
        let net = element.ends.iter().map(|e| e.net).find(|n| is_signal(*n));
        match net.and_then(|n| groups.get_mut(&group_of[n])) {
            Some(group) => group.elements.push(i),
            None => between.push(i),
        }
    }
    let mut groups: Vec<Group> = groups.into_values().collect();
    let key = |g: &Group| -> (Key, Option<usize>) {
        let first = g.elements.first().map(|e| of.elements[*e].key);
        let last = (usize::MAX, usize::MAX, usize::MAX);
        (first.unwrap_or(last), g.nets.first().copied())
    };
    groups.sort_by_key(key);
    Arranged {
        levels,
        levels_max,
        is_single: order.next.iter().map(Vec::is_empty).collect(),
        sides: order.sides,
        groups,
        between,
    }
}

/// The repeats whose header goes above `elements`, in order: those of them that are not `headed` yet and have several
/// channels
pub(super) fn headers(of: &Gathered, elements: &[usize], headed: &mut [bool]) -> Vec<usize> {
    let mut out = Vec::new();
    for element in elements {
        let at = of.elements[*element].key.0;
        let found = of.repeats.iter().position(|r| r.at == at);
        if let Some(repeat) = found.filter(|r| !headed[*r]) {
            headed[repeat] = true;
            if of.repeats[repeat].channels > 1 {
                out.push(repeat);
            }
        }
    }
    out
}

/// The ends of an element that go left and right, each on a line of its own, and those at a supply or a ground
#[derive(Debug)]
pub(super) struct Ends {
    /// The element is between the channels `column` and `column + 1`
    pub column: usize,
    pub left: Vec<usize>,
    pub right: Vec<usize>,
    pub rails: Vec<usize>,
}

impl Ends {
    pub(super) fn of(of: &Gathered, levels: &[usize], element: &Element) -> Ends {
        let own = element.ends.iter().map(|e| e.net);
        let signals = own.filter(|n| of.nets[*n].role == Role::Signal);
        let column = signals.map(|n| levels[n]).min().unwrap_or(0);
        let mut ends = Ends {
            column,
            left: Vec::new(),
            right: Vec::new(),
            rails: Vec::new(),
        };
        for (i, end) in element.ends.iter().enumerate() {
            let list = match of.nets[end.net].role {
                Role::Signal if levels[end.net] == column => &mut ends.left,
                Role::Signal => &mut ends.right,
                Role::Supply | Role::Negative | Role::Ground => &mut ends.rails,
            };
            list.push(i);
        }
        ends
    }
}

pub(super) fn order(of: &Gathered, arranged: Arranged) -> Plan {
    let mut rows = Rows {
        of,
        sides: &arranged.sides,
        plan: Plan {
            rows: Vec::new(),
            levels: arranged.levels,
            levels_max: arranged.levels_max,
            taps: Vec::new(),
            exits: BTreeMap::new(),
        },
        headed: vec![false; of.repeats.len()],
    };
    for group in &arranged.groups {
        rows.group(group);
    }
    rows.between(&arranged.between);
    rows.plan
}

/// Nets that lines join, with their elements; both in order
#[derive(Default)]
pub(super) struct Group {
    pub nets: Vec<usize>,
    pub elements: Vec<usize>,
}

/// A line of a net in a row
struct Touch {
    row: usize,
    line: usize,
    /// Whether the element is right of the net
    is_left: bool,
    /// Whether nothing else is on that side of the element, so that something can hang on the line
    is_alone: bool,
}

struct Rows<'a> {
    of: &'a Gathered,
    sides: &'a [Option<Side>],
    plan: Plan,
    /// Whether the header of each repeat is there
    headed: Vec<bool>,
}

impl Rows<'_> {
    fn headers(&mut self, elements: &[usize]) {
        let own = headers(self.of, elements, &mut self.headed);
        self.plan.rows.extend(own.into_iter().map(Row::Header));
    }

    /// The elements that join no line
    fn between(&mut self, elements: &[usize]) {
        self.headers(elements);
        let (pairs, blocks): (Vec<usize>, Vec<usize>) = elements
            .iter()
            .copied()
            .partition(|e| self.of.elements[*e].pair().is_some());
        for element in blocks {
            let count = self.of.elements[element].ends.len();
            self.plan.rows.push(Row::Element {
                element,
                column: 0,
                left: Vec::new(),
                right: Vec::new(),
                rails: (0..count).collect(),
            });
        }
        if !pairs.is_empty() {
            self.plan.rows.push(Row::Between(pairs));
        }
    }

    fn group(&mut self, group: &Group) {
        self.headers(&group.elements);
        let mut touches: BTreeMap<usize, Vec<Touch>> = BTreeMap::new();
        let mut hanging: BTreeMap<usize, Vec<Tap>> = BTreeMap::new();
        for index in &group.elements {
            let element = &self.of.elements[*index];
            let is_signal = |net: usize| self.of.nets[net].role == Role::Signal;
            if let Some((a, b)) = element.pair()
                && !(is_signal(a) && is_signal(b))
            {
                let net = if is_signal(a) { a } else { b };
                hanging.entry(net).or_default().push(Tap::Element(*index));
                continue;
            }
            self.element(*index, &mut touches);
        }
        for net in &group.nets {
            let own = touches.remove(net).unwrap_or_default();
            let taps = hanging.remove(net).unwrap_or_default();
            self.net(*net, &own, taps);
        }
    }

    /// The row of an element between lines
    fn element(&mut self, index: usize, touches: &mut BTreeMap<usize, Vec<Touch>>) {
        let element = &self.of.elements[index];
        let Ends {
            column,
            left,
            right,
            rails,
        } = Ends::of(self.of, &self.plan.levels, element);
        let row = self.plan.rows.len();
        for (side, is_left) in [(&left, true), (&right, false)] {
            for (line, end) in side.iter().enumerate() {
                let net = element.ends[*end].net;
                touches.entry(net).or_default().push(Touch {
                    row,
                    line,
                    is_left,
                    is_alone: side.len() == 1,
                });
            }
        }
        self.plan.rows.push(Row::Element {
            element: index,
            column,
            left,
            right,
            rails,
        });
    }

    /// Finds the lines on which the pin of a net leaves the box and its elements hang; where none is free it gets a row
    fn net(&mut self, net: usize, touches: &[Touch], mut taps: Vec<Tap>) {
        let side = self.sides[net];
        let row = self.plan.rows.len();
        if touches.is_empty() && taps.is_empty() {
            if let Some(side) = side {
                self.plan.rows.push(Row::Stub);
                self.plan.exits.insert(net, (row, 0, side));
            }
            return;
        }
        let is_named = side.is_none() && !self.of.nets[net].label.is_empty();
        if is_named {
            taps.push(Tap::Name(net));
        }
        let has_elements = taps.iter().any(|t| matches!(t, Tap::Element(_)));
        let host = touches.iter().find(|t| t.is_alone || !has_elements);
        let exit = side.and_then(|side| {
            let is_left = side == Side::Left;
            touches.iter().find(|t| t.is_left == is_left)
        });
        if let (Some(side), Some(exit)) = (side, exit) {
            self.plan.exits.insert(net, (exit.row, exit.line, side));
        }
        let needs_exit = side.is_some() && exit.is_none();
        let needs_host = !taps.is_empty() && host.is_none();
        if needs_exit || needs_host {
            self.plan.rows.push(Row::Line { net });
            if let Some(side) = side.filter(|_| needs_exit) {
                self.plan.exits.insert(net, (row, 0, side));
            }
        }
        if taps.is_empty() {
            return;
        }
        let (row, line, is_before) = match host {
            Some(host) => (host.row, host.line, !host.is_left),
            None => (row, 0, side == Some(Side::Right)),
        };
        self.plan.taps.push(Taps {
            row,
            line,
            net,
            is_before,
            taps,
        });
    }
}
