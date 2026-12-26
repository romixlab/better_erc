//! The layout for a narrow place. Every element lies in a row of its own, a rung: one between two pins as well as a pull
//! or a clamp, which has its sign at the far end. The lines that join rungs stand left and right of them. Texts are
//! above and below their element and break into lines; the names of the pins are inside the frame, over their lines.

mod across;
mod draw;

use super::gather::{Gathered, Role};
use super::order::{Arranged, Ends, Group, headers};
use super::place::tracks;
use super::{Layout, Side};
use std::collections::BTreeMap;

/// What a rung holds
pub(super) enum Rung {
    /// The header of a repeat, by index
    Header(usize),
    /// An element between lines
    Element { element: usize, ends: Ends },
    /// An element between the line of `net` and the sign of `far`, left (`is_before`) or right of that line
    Hanging {
        element: usize,
        net: usize,
        far: usize,
        is_before: bool,
    },
    /// An element between two signs
    Between {
        element: usize,
        nets: (usize, usize),
    },
    /// The name of a node inside the chip
    Name { net: usize },
    /// A pin that leaves where no element is
    Pin,
}

/// Where the pins of a net leave the frame
#[derive(Clone, Copy)]
struct Exit {
    rung: usize,
    line: usize,
    is_left: bool,
}

/// A line of a net at a rung: its place, and whether what it joins is right of the net
struct Touch {
    at: (usize, usize),
    is_left: bool,
}

struct Ladder<'a> {
    of: &'a Gathered,
    rungs: Vec<Rung>,
    /// The channel of each net
    levels: Vec<usize>,
    levels_max: usize,
    /// The track of each net in its channel
    tracks: Vec<usize>,
    exits: BTreeMap<usize, Exit>,
    /// The rungs and lines on which each net is, from the top
    lines: Vec<Vec<(usize, usize)>>,
}

/// Places a circuit in a frame of `width`, which is wider only where the elements between two pins need it
pub(super) fn place(of: &Gathered, arranged: Arranged, width: f64) -> Layout {
    let mut ladder = Ladder::new(of, arranged);
    ladder.tracks = tracks(&ladder.lines, &ladder.levels, ladder.levels_max);
    let across = ladder.across(width);
    ladder.draw(&across)
}

impl<'a> Ladder<'a> {
    fn new(of: &'a Gathered, arranged: Arranged) -> Ladder<'a> {
        let Arranged {
            mut levels,
            mut levels_max,
            sides,
            is_single,
            groups,
            between,
        } = arranged;
        // What hangs on a pin at the right is left of it, so there has to be a column
        let is_right = |net: usize| is_single[net] && sides[net] == Some(Side::Right);
        if levels_max == 0 && (0..levels.len()).any(is_right) {
            levels_max = 1;
            for (net, level) in levels.iter_mut().enumerate() {
                *level = usize::from(is_right(net));
            }
        }
        let mut ladder = Ladder {
            of,
            rungs: Vec::new(),
            tracks: Vec::new(),
            exits: BTreeMap::new(),
            lines: vec![Vec::new(); levels.len()],
            levels,
            levels_max,
        };
        let mut headed = vec![false; of.repeats.len()];
        for group in &groups {
            let own = headers(of, &group.elements, &mut headed);
            ladder.rungs.extend(own.into_iter().map(Rung::Header));
            ladder.group(group, &sides);
        }
        let own = headers(of, &between, &mut headed);
        ladder.rungs.extend(own.into_iter().map(Rung::Header));
        for element in between {
            let rung = match of.elements[element].pair() {
                Some((a, b)) if of.nets[a].role.is_below() && !of.nets[b].role.is_below() => {
                    let nets = (b, a);
                    Rung::Between { element, nets }
                }
                Some(nets) => Rung::Between { element, nets },
                None => Rung::Element {
                    element,
                    ends: Ends::of(of, &ladder.levels, &of.elements[element]),
                },
            };
            ladder.rungs.push(rung);
        }
        ladder
    }

    fn group(&mut self, group: &Group, sides: &[Option<Side>]) {
        let of = self.of;
        let is_signal = |net: usize| of.nets[net].role == Role::Signal;
        let mut touches: BTreeMap<usize, Vec<Touch>> = BTreeMap::new();
        let mut hanging: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        let mut between = Vec::new();
        // How many elements between lines each net still has below: with the last one comes what hangs on the net, so
        // that its line is short
        let mut left: BTreeMap<usize, usize> = BTreeMap::new();
        for index in group.elements.iter().copied() {
            match of.elements[index].pair() {
                Some((a, b)) if !is_signal(b) => hanging.entry(a).or_default().push((index, b)),
                Some((a, b)) if !is_signal(a) => hanging.entry(b).or_default().push((index, a)),
                _ => {
                    let ends = Ends::of(of, &self.levels, &of.elements[index]);
                    for end in ends.left.iter().chain(&ends.right) {
                        *left.entry(of.elements[index].ends[*end].net).or_default() += 1;
                    }
                    between.push((index, ends));
                }
            }
        }
        for (element, ends) in between {
            let rung = self.rungs.len();
            let mut done = Vec::new();
            for (list, is_left) in [(&ends.left, true), (&ends.right, false)] {
                for (line, end) in list.iter().enumerate() {
                    let net = of.elements[element].ends[*end].net;
                    let at = (rung, line);
                    touches.entry(net).or_default().push(Touch { at, is_left });
                    let left = left.entry(net).or_default();
                    *left -= 1;
                    if *left == 0 {
                        done.push(net);
                    }
                }
            }
            self.rungs.push(Rung::Element { element, ends });
            for net in done {
                let own = touches.remove(&net).unwrap_or_default();
                let hanging = hanging.remove(&net).unwrap_or_default();
                self.net(net, own, hanging, sides[net]);
            }
        }
        // Those that no element joins with another
        for net in group.nets.iter().copied().filter(|n| !left.contains_key(n)) {
            let hanging = hanging.remove(&net).unwrap_or_default();
            self.net(net, Vec::new(), hanging, sides[net]);
        }
    }

    /// Gives a rung to everything that hangs on a net. Then finds where its pin leaves the frame, or gives a node inside
    /// a rung for its name.
    fn net(
        &mut self,
        net: usize,
        mut touches: Vec<Touch>,
        hanging: Vec<(usize, usize)>,
        side: Option<Side>,
    ) {
        let level = self.levels[net];
        let is_last = level == self.levels_max;
        let is_before = level > 0 && (is_last || side == Some(Side::Right));
        for (element, far) in hanging {
            touches.push(Touch {
                at: (self.rungs.len(), 0),
                is_left: !is_before,
            });
            self.rungs.push(Rung::Hanging {
                element,
                net,
                far,
                is_before,
            });
        }
        let next = (self.rungs.len(), 0);
        match side {
            Some(side) => {
                let is_left = side == Side::Left;
                let found = touches.iter().find(|t| t.is_left == is_left);
                let at = found.map(|t| t.at).unwrap_or_else(|| {
                    self.rungs.push(Rung::Pin);
                    touches.push(Touch { at: next, is_left });
                    next
                });
                let (rung, line) = at;
                let exit = Exit {
                    rung,
                    line,
                    is_left,
                };
                self.exits.insert(net, exit);
            }
            None if !touches.is_empty() && !self.of.nets[net].label.is_empty() => {
                self.rungs.push(Rung::Name { net });
                touches.push(Touch {
                    at: next,
                    is_left: true,
                });
            }
            None => {}
        }
        let mut lines: Vec<(usize, usize)> = touches.iter().map(|t| t.at).collect();
        lines.sort_unstable();
        self.lines[net] = lines;
    }
}
