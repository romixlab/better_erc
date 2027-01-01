//! Boards joined through connectors as one board (NET-13): the flattened system the electrical checks run on.
//!
//! [`flatten`] copies every board of a [`Design`] into one [`Board`]. The first board is the host: its parts, nets
//! and sheets keep their names. The others are prefixed with their board's name (`bluepill@A/U1`,
//! `bluepill@A/+3V3`, `#bluepill@A/PWR01` for a virtual part), and each one's root sheet becomes a sheet of the
//! host's root named after the board. Nets join only where a [`crate::BoardLink`] pairs two pins, never by name; a
//! joined net is named after its members, the host's first (`/3V3_EXT = bluepill@A/+3V3`). [`SystemMap`] leads
//! each item of the flattened board back to the board and item it came from.

use crate::design::{
    Board, BoardId, BoardLink, Design, LabelId, Net, NetId, NetKind, PartId, PinId, SheetId,
    Subject, SymbolId, VariantId,
};
use crate::geometry::SheetGeometry;
use crate::internals::{Internals, Join};
use std::collections::{BTreeMap, BTreeSet};

/// What separates the names of a joined net's members
pub const JOIN: &str = " = ";

/// The name a net goes by on its own board: the first member of a joined net's name, the name itself otherwise
pub fn primary_name(name: &str) -> &str {
    name.split_once(JOIN).map_or(name, |(first, _)| first)
}

/// The flattened system and the way back to its boards
#[derive(Clone, Debug)]
pub struct System {
    /// One board, with the links between its parts
    pub design: Design,
    pub map: SystemMap,
}

/// Where each item of the flattened board came from
#[derive(Clone, Debug, Default)]
pub struct SystemMap {
    parts: Vec<(BoardId, PartId)>,
    pins: Vec<(BoardId, PinId)>,
    /// The boards' nets each net joins, the one that names it first
    nets: Vec<Vec<(BoardId, NetId)>>,
    sheets: Vec<(BoardId, SheetId)>,
    labels: Vec<(BoardId, LabelId)>,
}

impl SystemMap {
    /// The original board and item of a subject on the flattened board; a joined net maps to the member that names
    /// it, the board and a pad to the host
    pub fn subject(&self, s: Subject) -> Subject {
        match s {
            Subject::Board(_) => Subject::Board(BoardId(0)),
            Subject::Part(_, p) => {
                let (b, p) = self.parts[p.index()];
                Subject::Part(b, p)
            }
            Subject::Pin(_, p) => {
                let (b, p) = self.pins[p.index()];
                Subject::Pin(b, p)
            }
            Subject::Net(_, n) => {
                let (b, n) = self.nets[n.index()][0];
                Subject::Net(b, n)
            }
            Subject::Sheet(_, s) => {
                let (b, s) = self.sheets[s.index()];
                Subject::Sheet(b, s)
            }
            Subject::Label(_, l) => {
                let (b, l) = self.labels[l.index()];
                Subject::Label(b, l)
            }
            Subject::Pad(_, p) => Subject::Pad(BoardId(0), p),
        }
    }

    /// The nets of the flattened board
    pub fn nets(&self) -> impl Iterator<Item = NetId> + use<> {
        (0..self.nets.len()).map(NetId::from_index)
    }

    /// The parts of the flattened board
    pub fn parts(&self) -> impl Iterator<Item = PartId> + use<> {
        (0..self.parts.len()).map(PartId::from_index)
    }

    /// The boards' nets that a net of the flattened board joins: the one that names it, then the others by board
    pub fn members(&self, net: NetId) -> &[(BoardId, NetId)] {
        &self.nets[net.index()]
    }
}

/// A designator on the flattened board: the host's as it is, another board's behind its name (`bluepill@A/U1`), a
/// virtual part's keeping its `#` in front (`#bluepill@A/PWR01`)
pub fn designator(board: &str, host: bool, designator: &str) -> String {
    if host {
        designator.to_owned()
    } else if let Some(rest) = designator.strip_prefix('#') {
        format!("#{board}/{rest}")
    } else {
        format!("{board}/{designator}")
    }
}

/// A net name on the flattened board: the host's as it is, another board's behind its name (`bluepill@A/+3V3`,
/// `bluepill@A/MCU/SDA`)
pub fn net_name(board: &str, host: bool, name: &str) -> String {
    if host {
        name.to_owned()
    } else {
        format!("{board}/{}", name.trim_start_matches('/'))
    }
}

/// A sheet as drawn, on the flattened board: another board's says which board it is of, and its parts go by their
/// flattened designators
fn drawn_sheet(board: &str, host: bool, sheet: &SheetGeometry) -> SheetGeometry {
    let mut sheet = sheet.clone();
    if !host {
        board.clone_into(&mut sheet.linked_board);
        for s in &mut sheet.symbols {
            s.reference = designator(board, host, &s.reference);
        }
    }
    sheet
}

/// Union-find over the flattened nets
struct Sets(Vec<usize>);

impl Sets {
    fn find(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        // The lower index stays the root, so the host's net leads
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        self.0[hi] = lo;
    }
}

/// Where each board's items start in the flattened arenas
#[derive(Clone, Copy, Default)]
struct Offsets {
    sheets: usize,
    symbols: usize,
    parts: usize,
    pins: usize,
    nets: usize,
    labels: usize,
}

/// A net name that is a name someone gave, not one a tool made up for an unnamed net
fn named(kind: NetKind) -> bool {
    matches!(kind, NetKind::Named | NetKind::Power)
}

/// The nets of all boards after the links joined them
struct Joined {
    /// Each pin's net before the join, by flattened index; a pin on no net has its partner's
    pin_net: Vec<Option<usize>>,
    /// The joined net each net went into
    flat_net: Vec<usize>,
    nets: Vec<Net>,
    /// The members of each joined net, the one that names it first
    members: Vec<Vec<(BoardId, NetId)>>,
    /// The contacts the links join, both of each pair
    mated: BTreeSet<PinId>,
}

/// Each board's offsets, and the sizes of the flattened arenas
fn offsets(design: &Design) -> (Vec<Offsets>, Offsets) {
    let mut offsets = Vec::with_capacity(design.boards.len());
    let mut at = Offsets::default();
    for b in &design.boards {
        offsets.push(at);
        at.sheets += b.sheets.len();
        at.symbols += b.symbols.len();
        at.parts += b.parts.len();
        at.pins += b.pins.len();
        at.nets += b.nets.len();
        at.labels += b.labels.len();
    }
    (offsets, at)
}

/// The nets joined through the links' pins, each link mated in its orientation of `orientations`
fn join(design: &Design, orientations: &[usize], offsets: &[Offsets], total: Offsets) -> Joined {
    let pin_of = |b: BoardId, p: PinId| offsets[b.index()].pins + p.index();
    let mut sets = Sets((0..total.nets).collect());
    let mut pin_net: Vec<Option<usize>> = Vec::with_capacity(total.pins);
    let mut members: Vec<(BoardId, NetId)> = Vec::with_capacity(total.nets);
    for (bi, b) in design.boards.iter().enumerate() {
        let o = offsets[bi];
        pin_net.extend(b.pins.iter().map(|p| p.net.map(|n| o.nets + n.index())));
        members.extend((0..b.nets.len()).map(|n| (BoardId::from_index(bi), NetId::from_index(n))));
    }
    let mut adopt: Vec<(usize, usize)> = Vec::new();
    let mut mated = BTreeSet::new();
    for (link, &orientation) in design.links.iter().zip(orientations) {
        for (pa, pb) in link.pairs_in(design, orientation) {
            let (fa, fb) = (pin_of(link.a.0, pa), pin_of(link.b.0, pb));
            mated.extend([fa, fb].map(PinId::from_index));
            match (pin_net[fa], pin_net[fb]) {
                (Some(na), Some(nb)) => sets.union(na, nb),
                (None, Some(_)) => adopt.push((fa, fb)),
                (Some(_), None) => adopt.push((fb, fa)),
                (None, None) => {}
            }
        }
    }
    for (pin, partner) in adopt {
        pin_net[pin] = pin_net[partner];
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..total.nets {
        groups.entry(sets.find(i)).or_default().push(i);
    }
    let mut joined = Joined {
        pin_net,
        flat_net: vec![0; total.nets],
        nets: Vec::with_capacity(groups.len()),
        members: Vec::with_capacity(groups.len()),
        mated,
    };
    for group in groups.values() {
        for &i in group {
            joined.flat_net[i] = joined.nets.len();
        }
        let (net, primary) = merged(design, offsets, &members, group);
        joined.nets.push(net);
        let others = group.iter().filter(|&&i| i != primary);
        let ordered = std::iter::once(&primary).chain(others);
        joined.members.push(ordered.map(|&i| members[i]).collect());
    }
    joined
}

/// One net of the members `group` (flattened net indices), and the index of the member that names it
fn merged(
    design: &Design,
    offsets: &[Offsets],
    members: &[(BoardId, NetId)],
    group: &[usize],
) -> (Net, usize) {
    let net = |i: usize| -> (&Board, &Net, bool) {
        let (b, n) = members[i];
        let board = design.board(b);
        (board, board.net(n), b.index() == 0)
    };
    let qualified = |i: usize| {
        let (b, n, host) = net(i);
        net_name(&b.name, host, &n.name)
    };
    // A given name before a made-up one, the host's first, a power net before a labelled one
    let primary = *group
        .iter()
        .min_by_key(|&&i| {
            let (_, n, _) = net(i);
            (!named(n.kind), members[i].0, n.kind != NetKind::Power, i)
        })
        .expect("a group has a member");
    let mut name = qualified(primary);
    let mut listed = vec![name.clone()];
    for &i in group
        .iter()
        .filter(|&&i| i != primary && named(net(i).1.kind))
    {
        let q = qualified(i);
        if !listed.contains(&q) {
            name.push_str(JOIN);
            name.push_str(&q);
            listed.push(q);
        }
    }
    let kinds: Vec<NetKind> = group.iter().map(|&i| net(i).1.kind).collect();
    let kind = if kinds.contains(&NetKind::Power) {
        NetKind::Power
    } else if kinds.contains(&NetKind::Named) {
        NetKind::Named
    } else if group.len() > 1 {
        NetKind::Auto
    } else {
        kinds[0]
    };
    let (_, p, _) = net(primary);
    let class = if p.class.is_empty() {
        group
            .iter()
            .map(|&i| &net(i).1.class)
            .find(|c| !c.is_empty())
            .unwrap_or(&p.class)
            .clone()
    } else {
        p.class.clone()
    };
    let mut labels = Vec::new();
    for &i in group {
        let o = offsets[members[i].0.index()];
        labels.extend(
            net(i)
                .1
                .labels
                .iter()
                .map(|l| LabelId::from_index(o.labels + l.index())),
        );
    }
    labels.sort();
    let net = Net {
        name,
        kind,
        class,
        pins: Vec::new(),
        labels,
    };
    (net, primary)
}

/// The flattened board as it is built: the board, its internals and the way back
struct Builder<'a> {
    design: &'a Design,
    offsets: Vec<Offsets>,
    joined: Joined,
    flat: Board,
    internals: Internals,
    map: SystemMap,
}

impl Builder<'_> {
    /// Board `bi`'s items appended to the flattened board, `variants` its variants' flattened ids
    fn copy(&mut self, bi: usize, variants: &[VariantId]) {
        let b = self.design.board(BoardId::from_index(bi));
        let id = BoardId::from_index(bi);
        let o = self.offsets[bi];
        let host = bi == 0;
        let sheet = |s: SheetId| SheetId::from_index(o.sheets + s.index());
        let flat_net = &self.joined.flat_net;
        let net_id = |n: NetId| NetId::from_index(flat_net[o.nets + n.index()]);
        let pin = |p: PinId| PinId::from_index(o.pins + p.index());
        for (si, s) in b.sheets.iter().enumerate() {
            let mut s = s.clone();
            match s.parent {
                Some(p) => s.parent = Some(sheet(p)),
                // Another board's root hangs under the host's root, named after its board
                None if !host => {
                    s.name.clone_from(&b.name);
                    s.parent = Some(SheetId(0));
                }
                None => {}
            }
            self.flat.sheets.push(s);
            self.map.sheets.push((id, SheetId::from_index(si)));
        }
        self.flat.symbols.extend(b.symbols.iter().cloned());
        for (pi, p) in b.parts.iter().enumerate() {
            let mut p = p.clone();
            p.designator = designator(&b.name, host, &p.designator);
            p.symbol = p
                .symbol
                .map(|s| SymbolId::from_index(o.symbols + s.index()));
            p.sheet = sheet(p.sheet);
            for u in &mut p.units {
                u.sheet = sheet(u.sheet);
            }
            for v in &mut p.variants {
                v.variant = variants[v.variant.index()];
                v.symbol = v
                    .symbol
                    .map(|s| SymbolId::from_index(o.symbols + s.index()));
            }
            p.pins = p.pins.iter().map(|q| pin(*q)).collect();
            self.flat.parts.push(p);
            self.map.parts.push((id, PartId::from_index(pi)));
        }
        for (qi, q) in b.pins.iter().enumerate() {
            let mut q = q.clone();
            q.part = PartId::from_index(o.parts + q.part.index());
            q.net = self.joined.pin_net[o.pins + qi].map(|n| NetId::from_index(flat_net[n]));
            self.flat.pins.push(q);
            self.map.pins.push((id, PinId::from_index(qi)));
        }
        let open = b.open.iter();
        self.flat
            .open
            .extend(open.map(|(p, name)| (PartId::from_index(o.parts + p.index()), name.clone())));
        for (li, l) in b.labels.iter().enumerate() {
            let mut l = l.clone();
            l.sheet = sheet(l.sheet);
            l.child = l.child.map(sheet);
            l.net = l.net.map(net_id);
            self.flat.labels.push(l);
            self.map.labels.push((id, LabelId::from_index(li)));
        }
        for nc in &b.no_connects {
            let mut nc = nc.clone();
            nc.sheet = sheet(nc.sheet);
            nc.pin = nc.pin.map(pin);
            self.flat.no_connects.push(nc);
        }
        if let Some(drawn) = &b.geometry {
            let sheets = drawn.sheets.iter().map(|s| drawn_sheet(&b.name, host, s));
            let flat = self.flat.geometry.get_or_insert_default();
            flat.sheets.extend(sheets);
        }
        for (p, facts) in &b.internals.roles {
            self.internals.roles.insert(pin(*p), facts.clone());
        }
        self.internals
            .joins
            .extend(b.internals.joins.iter().map(|j| Join {
                name: net_name(&b.name, host, &j.name),
                pins: j.pins.iter().map(|p| pin(*p)).collect(),
                source: j.source.clone(),
            }));
    }

    /// The board's variants and net classes added to the flattened board's, united by name; the flattened ids of
    /// its variants
    fn unite(&mut self, b: &Board) -> Vec<VariantId> {
        for c in &b.net_classes {
            if !self.flat.net_classes.iter().any(|f| f.name == c.name) {
                self.flat.net_classes.push(c.clone());
            }
        }
        b.variants
            .iter()
            .map(
                |v| match self.flat.variants.iter().position(|f| f.name == v.name) {
                    Some(i) => VariantId::from_index(i),
                    None => {
                        self.flat.variants.push(v.clone());
                        VariantId::from_index(self.flat.variants.len() - 1)
                    }
                },
            )
            .collect()
    }
}

/// The boards of `design` as one board, with the links' pins joined as drawn
pub fn flatten(design: &Design) -> System {
    flatten_oriented(design, &vec![0; design.links.len()])
}

/// [`flatten`] with each link mated in its orientation of `orientations` ([`BoardLink::pairs_in`]), one per link
///
/// # Panics
///
/// When `orientations` does not hold one orientation per link, or one is not an orientation of its link.
pub fn flatten_oriented(design: &Design, orientations: &[usize]) -> System {
    assert_eq!(
        orientations.len(),
        design.links.len(),
        "one orientation per link"
    );
    let (offsets, total) = offsets(design);
    let mut joined = join(design, orientations, &offsets, total);
    let host = design.boards.first();
    let flat = Board {
        name: host.map(|b| b.name.clone()).unwrap_or_default(),
        source: host.map(|b| b.source.clone()).unwrap_or_default(),
        settings: host.map(|b| b.settings.clone()).unwrap_or_default(),
        nets: std::mem::take(&mut joined.nets),
        mated: std::mem::take(&mut joined.mated),
        ..Board::default()
    };
    let map = SystemMap {
        nets: std::mem::take(&mut joined.members),
        ..SystemMap::default()
    };
    let mut builder = Builder {
        design,
        offsets,
        joined,
        flat,
        internals: Internals::default(),
        map,
    };
    for (bi, b) in design.boards.iter().enumerate() {
        let variants = builder.unite(b);
        builder.copy(bi, &variants);
    }
    let Builder {
        offsets,
        mut flat,
        internals,
        map,
        ..
    } = builder;
    for (i, p) in flat.pins.iter().enumerate() {
        if let Some(n) = p.net {
            flat.nets[n.index()].pins.push(PinId::from_index(i));
        }
    }
    flat.internals = internals;
    let part_of =
        |(b, p): (BoardId, PartId)| PartId::from_index(offsets[b.index()].parts + p.index());
    let links = design
        .links
        .iter()
        .map(|l| BoardLink {
            a: (BoardId(0), part_of(l.a)),
            b: (BoardId(0), part_of(l.b)),
            map: l.map.clone(),
            source: l.source.clone(),
        })
        .collect();
    System {
        design: Design {
            boards: vec![flat],
            links,
        },
        map,
    }
}

mod detach;
#[cfg(test)]
mod tests;

pub use detach::{detach, gone_with};
