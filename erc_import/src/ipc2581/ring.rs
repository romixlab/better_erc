//! Closed outlines: arcs turned into corners, and the holes of an area joined to its outer edge, as the layout keeps
//! the fills of zones

use super::plane::P;
use erc_model::layout::Pt;
use std::f64::consts::TAU;

/// How far the edges that stand for an arc may lie inside it, nm
const SAG_NM: f64 = 1_000.0;
/// The most edges for a full turn
const TURN_EDGES_MAX: f64 = 4_096.0;
/// Two places closer than this are one, nm
const SAME_NM: f64 = 1.0;
/// Corners per row of the rows that a hole looks for the edge beside it in
const CORNERS_PER_ROW: usize = 8;
const ROWS_MAX: usize = 4_096;

/// An arc around a centre
#[derive(Clone, Copy)]
pub(super) struct Arc {
    pub from: P,
    pub to: P,
    pub center: P,
    /// Seen with y upwards, as the file means it
    pub clockwise: bool,
}

impl Arc {
    /// The angle it turns, radians, negative for clockwise. One that ends where it begins is a full turn.
    fn sweep(&self) -> f64 {
        let angle = |p: P| (p.y - self.center.y).atan2(p.x - self.center.x);
        let turn = (angle(self.to) - angle(self.from)).rem_euclid(TAU);
        let is_full = self.from.distance(self.to) < SAME_NM;
        match (is_full, self.clockwise) {
            (true, true) => -TAU,
            (true, false) => TAU,
            (false, true) => turn - TAU,
            (false, false) => turn,
        }
    }

    /// The place at a share of its way
    pub fn at(&self, share: f64) -> P {
        let (from, to) = (self.from.minus(self.center), self.to.minus(self.center));
        // The two ends are rounded in the file, so their radii differ a little
        let (r, last) = (from.x.hypot(from.y), to.x.hypot(to.y));
        let radius = r + (last - r) * share;
        let angle = from.y.atan2(from.x) + self.sweep() * share;
        let (s, c) = angle.sin_cos();
        self.center.plus(P::new(radius * c, radius * s))
    }

    /// Whether it is a full circle
    pub fn is_full(&self) -> bool {
        self.sweep().abs() >= TAU
    }

    pub fn radius(&self) -> f64 {
        self.from.distance(self.center)
    }

    /// How many edges stand for it
    fn edges(&self) -> u32 {
        let radius = self.radius();
        if radius <= SAG_NM {
            return 1;
        }
        let step = 2.0 * (1.0 - SAG_NM / radius).acos();
        let turn = (TAU / step).min(TURN_EDGES_MAX);
        (turn * self.sweep().abs() / TAU).ceil().max(1.0) as u32
    }

    /// Adds its corners after the first
    pub fn corners(&self, out: &mut Vec<P>) {
        let edges = self.edges();
        out.extend((1..edges).map(|i| self.at(f64::from(i) / f64::from(edges))));
        out.push(self.to);
    }
}

/// The corners of a circle
pub(super) fn circle(center: P, radius: f64) -> Vec<P> {
    let start = center.plus(P::new(radius, 0.0));
    let mut out = Vec::new();
    Arc {
        from: start,
        to: start,
        center,
        clockwise: false,
    }
    .corners(&mut out);
    out
}

/// The corners of an outline on the board, without one that repeats the corner before it or the first at the end
pub(super) fn on_board(ring: &[P]) -> Vec<Pt> {
    let mut out: Vec<Pt> = ring.iter().map(|p| p.on_board()).collect();
    tidy(&mut out);
    out
}

fn tidy(ring: &mut Vec<Pt>) {
    ring.dedup();
    while ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
}

/// Twice the area inside an outline, nm²
fn twice_area(ring: &[Pt]) -> f64 {
    signed(ring).abs()
}

/// Twice the area inside an outline, nm², negative for one that turns from y to x
fn signed(ring: &[Pt]) -> f64 {
    let next = ring.iter().cycle().skip(1);
    let turn = |(a, b): (&Pt, &Pt)| a.x as f64 * b.y as f64 - b.x as f64 * a.y as f64;
    ring.iter().zip(next).map(turn).sum()
}

/// Whether an outline turns from x to y
fn turns_right(ring: &[Pt]) -> bool {
    signed(ring) > 0.0
}

/// The area inside an outline, nm²
pub(super) fn area(ring: &[P]) -> f64 {
    // From a corner of its own, so that the products keep their digits
    let Some(from) = ring.first() else {
        return 0.0;
    };
    let next = ring.iter().cycle().skip(1);
    let turn = |(a, b): (&P, &P)| {
        let (a, b) = (a.minus(*from), b.minus(*from));
        a.x * b.y - b.x * a.y
    };
    ring.iter().zip(next).map(turn).sum::<f64>().abs() / 2.0
}

/// Whether a place is inside an outline
pub(super) fn holds(ring: &[P], at: P) -> bool {
    let next = ring.iter().cycle().skip(1);
    let right = |(a, b): &(&P, &P)| {
        (a.y > at.y) != (b.y > at.y) && at.x < a.x + (at.y - a.y) / (b.y - a.y) * (b.x - a.x)
    };
    ring.iter().zip(next).filter(right).count() % 2 == 1
}

/// How far a place is from a straight line between two others, nm
pub(super) fn off_line(a: P, b: P, at: P) -> f64 {
    let along = b.minus(a);
    let length = along.x * along.x + along.y * along.y;
    let of = at.minus(a);
    let share = if length > 0.0 {
        ((of.x * along.x + of.y * along.y) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    at.distance(a.plus(P::new(along.x * share, along.y * share)))
}

/// How far a place is from the edge of an outline, nm
pub(super) fn off_edge(ring: &[P], at: P) -> f64 {
    let next = ring.iter().cycle().skip(1);
    let edges = ring.iter().zip(next).map(|(a, b)| off_line(*a, *b, at));
    edges.fold(f64::INFINITY, f64::min)
}

/// An outline whose holes are joined to it one after another, each by a slit without width
struct Joined {
    corners: Vec<Pt>,
    /// The corner after each
    next: Vec<usize>,
    /// By row across the outline: the corners whose edge to the next one runs through it
    rows: Vec<Vec<usize>>,
    top: i64,
    pitch: i64,
}

impl Joined {
    fn new(outer: &[Pt], holes: usize) -> Joined {
        let ys = || outer.iter().map(|p| p.y);
        let (top, bottom) = (ys().min().unwrap_or(0), ys().max().unwrap_or(0));
        let rows = ((outer.len() + holes) / CORNERS_PER_ROW).clamp(1, ROWS_MAX);
        let mut out = Joined {
            corners: Vec::new(),
            next: Vec::new(),
            rows: vec![Vec::new(); rows],
            top,
            pitch: (bottom - top) / rows as i64 + 1,
        };
        out.ring(outer);
        out
    }

    fn row(&self, y: i64) -> usize {
        ((y - self.top) / self.pitch).clamp(0, self.rows.len() as i64 - 1) as usize
    }

    /// Notes the edge from a corner to the next in the rows it runs through
    fn edge(&mut self, from: usize) {
        let (a, b) = (self.corners[from].y, self.corners[self.next[from]].y);
        let across = self.row(a.min(b))..=self.row(a.max(b));
        for row in &mut self.rows[across] {
            row.push(from);
        }
    }

    /// Adds a closed outline on its own, and gives its first corner
    fn ring(&mut self, corners: &[Pt]) -> usize {
        let first = self.corners.len();
        let count = corners.len();
        self.corners.extend(corners);
        self.next
            .extend((0..count).map(|i| first + (i + 1) % count));
        for corner in first..first + count {
            self.edge(corner);
        }
        first
    }

    /// The nearest edge to the left of a place at the same height, by its first corner, and where it is
    fn left_of(&self, at: Pt) -> Option<(usize, Pt)> {
        let mut best: Option<(usize, i64)> = None;
        for from in &self.rows[self.row(at.y)] {
            let (a, b) = (self.corners[*from], self.corners[self.next[*from]]);
            if at.y < a.y.min(b.y) || at.y > a.y.max(b.y) {
                continue;
            }
            let x = if a.y == b.y {
                // Along the way to the hole: its nearer end, or the hole's corner when it reaches there
                a.x.max(b.x).min(at.x).max(a.x.min(b.x))
            } else {
                let along = (at.y - a.y) as f64 / (b.y - a.y) as f64;
                a.x + ((b.x - a.x) as f64 * along).round() as i64
            };
            if x <= at.x && best.is_none_or(|(_, found)| x > found) {
                best = Some((*from, x));
            }
        }
        best.map(|(from, x)| (from, Pt::new(x, at.y)))
    }

    /// Joins a hole by a slit from its leftmost corner to the edge on the left of it. A hole without one lies outside
    /// the outline and takes nothing from it.
    fn join(&mut self, hole: &[Pt]) {
        let leftmost = (0..hole.len()).min_by_key(|i| (hole[*i].x, hole[*i].y));
        let Some(leftmost) = leftmost else {
            return;
        };
        let Some((from, slit)) = self.left_of(hole[leftmost]) else {
            return;
        };
        let corner = self.ring(hole) + leftmost;
        let before = self.ring_before(corner, hole.len());
        // from -> slit -> corner -> ... -> before -> corner again -> slit again -> what came after `from`
        let after = self.next[from];
        let start = self.corners.len();
        self.corners.extend([slit, hole[leftmost], slit]);
        self.next.extend([corner, start + 2, after]);
        self.next[from] = start;
        self.next[before] = start + 1;
        self.edge(start + 2);
    }

    /// The corner before one in an outline that was just added
    fn ring_before(&self, corner: usize, count: usize) -> usize {
        let first = self.corners.len() - count;
        first + (corner - first + count - 1) % count
    }

    fn corners(&self) -> Vec<Pt> {
        let mut out = Vec::with_capacity(self.corners.len());
        let mut at = 0;
        loop {
            out.push(self.corners[at]);
            at = self.next[at];
            if at == 0 {
                break;
            }
        }
        tidy(&mut out);
        out
    }
}

/// An area and its holes as one outline; `None` when nothing is inside
pub(super) fn join(outer: &[P], holes: &[Vec<P>]) -> Option<Vec<Pt>> {
    let outer = on_board(outer);
    if twice_area(&outer) < 1.0 {
        return None;
    }
    let mut holes: Vec<Vec<Pt>> = holes
        .iter()
        .map(|h| on_board(h))
        .filter(|h| twice_area(h) >= 1.0)
        .collect();
    if holes.is_empty() {
        return Some(outer);
    }
    // A hole runs against its outline, so that the area of the whole is what is left: a file may have both run alike
    for hole in &mut holes {
        if turns_right(hole) == turns_right(&outer) {
            hole.reverse();
        }
    }
    // From the left: what lies to the left of a hole is joined before it
    holes.sort_by_key(|h| h.iter().map(|p| (p.x, p.y)).min());
    let count = holes.iter().map(Vec::len).sum();
    let mut joined = Joined::new(&outer, count);
    for hole in &holes {
        joined.join(hole);
    }
    Some(joined.corners())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, half: f64) -> Vec<P> {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(a, b)| P::new(x + a * half, y + b * half))
            .to_vec()
    }

    #[test]
    fn arcs_turn_the_way_the_file_says() {
        let quarter = |clockwise| Arc {
            from: P::new(1e6, 0.0),
            to: P::new(0.0, 1e6),
            center: P::default(),
            clockwise,
        };
        let near = |p: P, x: f64, y: f64| p.distance(P::new(x, y)) < 1.0;
        let half = 1e6 * 0.5_f64.sqrt();
        assert!(near(quarter(false).at(0.5), half, half));
        assert!(near(quarter(true).at(0.5), -half, -half));
        let mut corners = Vec::new();
        quarter(true).corners(&mut corners);
        assert_eq!(corners.last(), Some(&P::new(0.0, 1e6)));
        let sag =
            |a: P, b: P| 1e6 - P::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0).distance(P::default());
        assert!(corners.windows(2).all(|p| sag(p[0], p[1]) <= SAG_NM * 1.01));
    }

    #[test]
    fn a_circle_is_a_full_turn() {
        let corners = on_board(&circle(P::new(5e6, 0.0), 1e6));
        let area = twice_area(&corners) / 2.0;
        assert!((area / (TAU / 2.0 * 1e12) - 1.0).abs() < 0.002);
    }

    /// The area is that of the outline less its holes, and every slit is there once each way
    #[test]
    fn holes_are_cut_by_slits() {
        let outer = square(0.0, 0.0, 10e6);
        let holes = [
            square(5e6, 0.0, 1e6),
            square(-5e6, 0.0, 1e6),
            square(0.0, 5e6, 2e6),
            circle(P::new(5e6, 5e6), 1e6),
            // Outside: takes nothing
            square(-30e6, 0.0, 1e6),
        ];
        let corners = join(&outer, &holes).unwrap();
        let circle = twice_area(&on_board(&holes[3]));
        let wanted = 2.0 * (400e12 - 4e12 - 4e12 - 16e12) - circle;
        assert!((twice_area(&corners) - wanted).abs() < 1.0, "{corners:?}");
        let edges: Vec<(Pt, Pt)> = corners
            .iter()
            .zip(corners.iter().cycle().skip(1))
            .map(|(a, b)| (*a, *b))
            .collect();
        let slits = edges.iter().filter(|(a, b)| edges.contains(&(*b, *a)));
        assert_eq!(slits.count(), 8);
    }

    #[test]
    fn outlines_without_an_inside_are_none() {
        assert_eq!(join(&[], &[]), None);
        assert_eq!(join(&[P::default(), P::new(1e6, 0.0)], &[]), None);
    }

    #[test]
    fn inside_an_outline() {
        let ring = square(5e6, 5e6, 1e6);
        assert!((area(&ring) - 4e12).abs() < 1.0);
        assert!(holds(&ring, P::new(5.9e6, 4.1e6)));
        for outside in [P::new(6.1e6, 5e6), P::new(5e6, 3.9e6), P::new(3.9e6, 5e6)] {
            assert!(!holds(&ring, outside), "{outside:?}");
        }
        assert_eq!(area(&[]), 0.0);
    }
}
