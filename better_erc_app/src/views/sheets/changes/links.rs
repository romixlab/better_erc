//! Which sheets, parts and nets of an older board are those of the open one.

use better_erc::model::{Board, NetId, PartId, SheetId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Pairs of an older and an open list, by place
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Links {
    /// For each open one, the older
    pub(super) was: Vec<Option<usize>>,
    /// For each older one, the open
    pub(super) now: Vec<Option<usize>>,
}

impl Links {
    pub(super) fn new(was: usize, now: usize) -> Self {
        Self {
            was: vec![None; now],
            now: vec![None; was],
        }
    }

    pub(super) fn join(&mut self, was: usize, now: usize) {
        self.was[now] = Some(was);
        self.now[was] = Some(now);
    }

    /// Pairs those left that have the same key. A key that several of one side have says nothing.
    pub(super) fn pair<K: Ord>(
        &mut self,
        was: impl Fn(usize) -> Option<K>,
        now: impl Fn(usize) -> Option<K>,
    ) {
        let of_was = single(&self.now, was);
        let of_now = single(&self.was, now);
        for (key, i) in of_now {
            if let (Some(now), Some(Some(was))) = (i, of_was.get(&key)) {
                self.join(*was, now);
            }
        }
    }

    /// Pairs those left that have the same key, the first of one side with the first of the other
    pub(super) fn pair_each<K: Ord>(
        &mut self,
        was: impl Fn(usize) -> Option<K>,
        now: impl Fn(usize) -> Option<K>,
    ) {
        let mut left: BTreeMap<K, VecDeque<usize>> = BTreeMap::new();
        for i in without_partner(&self.now) {
            if let Some(key) = was(i) {
                left.entry(key).or_default().push_back(i);
            }
        }
        for i in without_partner(&self.was) {
            let same = now(i).and_then(|key| left.get_mut(&key)?.pop_front());
            if let Some(was) = same {
                self.join(was, i);
            }
        }
    }
}

/// The places of those left
fn without_partner(partners: &[Option<usize>]) -> Vec<usize> {
    let places = partners.iter().enumerate();
    let left = places.filter(|(_, partner)| partner.is_none());
    left.map(|(i, _)| i).collect()
}

/// The place of each key among those without a partner, `None` when several have it
fn single<K: Ord>(
    partners: &[Option<usize>],
    key: impl Fn(usize) -> Option<K>,
) -> BTreeMap<K, Option<usize>> {
    let mut places = BTreeMap::new();
    let left = without_partner(partners).into_iter();
    for (key, i) in left.filter_map(|i| Some((key(i)?, i))) {
        places
            .entry(key)
            .and_modify(|place| *place = None)
            .or_insert(Some(i));
    }
    places
}

/// The sheets: by where they are in the hierarchy, which stays when a sheet gets another name, then by their names
pub(super) fn sheets(was: &Board, now: &Board) -> Links {
    let mut links = Links::new(was.sheets.len(), now.sheets.len());
    let by_uuid = |b: &Board, i: usize| {
        let path = &b.sheets[i].uuid_path;
        (!path.is_empty()).then(|| path.clone())
    };
    links.pair(|i| by_uuid(was, i), |i| by_uuid(now, i));
    // A design saved under another name has another root
    links.pair(|i| below_root(was, i), |i| below_root(now, i));
    let by_name = |b: &Board, i: usize| Some(b.sheet_path(SheetId::from_index(i)));
    links.pair(|i| by_name(was, i), |i| by_name(now, i));
    links
}

/// The UUIDs of the sheet symbols down to a sheet, none for the root
fn below_root(b: &Board, sheet: usize) -> Option<Vec<&str>> {
    let mut path = Vec::new();
    let mut at = &b.sheets[sheet];
    while let Some(parent) = at.parent {
        let last = at.uuid_path.rsplit('/').next();
        path.push(last.filter(|uuid| !uuid.is_empty())?);
        at = b.sheet(parent);
    }
    Some(path)
}

/// Whether a part is no virtual one (`#PWR01`)
pub(super) fn is_real(b: &Board, part: usize) -> bool {
    !b.parts[part].designator.starts_with('#')
}

/// The parts: by designator as the Compare page has them, then by their symbols, for those with another designator
pub(super) fn parts(was: &Board, now: &Board, sheets: &Links) -> Links {
    let mut links = Links::new(was.parts.len(), now.parts.len());
    let name = |b: &Board, i: usize| is_real(b, i).then(|| b.parts[i].designator.clone());
    let symbol = |b: &Board, i: usize| {
        let unit = b.parts[i].units.first().filter(|u| !u.uuid.is_empty())?;
        is_real(b, i).then(|| (unit.sheet.index(), unit.uuid.clone()))
    };
    // Two parts with one designator are told apart by their symbols
    let both = |b: &Board, i: usize| Some((name(b, i)?, symbol(b, i)?.1));
    links.pair(|i| both(was, i), |i| both(now, i));
    links.pair(|i| name(was, i), |i| name(now, i));
    let open_sheet = |i: usize| {
        let (sheet, uuid) = symbol(was, i)?;
        Some((sheets.now[sheet]?, uuid))
    };
    links.pair(open_sheet, |i| symbol(now, i));
    links
}

/// The nets of both boards
pub(super) struct Nets {
    /// The pairs: nets of the same pins, else the one of the same name, else the one with the most pins in common
    pub(super) links: Links,
    /// For each older net, whether an open one has the same pins; and the other way round
    is_same_was: Vec<bool>,
    is_same_now: Vec<bool>,
}

/// A pin with the part it is of: the open one when both have it
type Pin<'a> = (bool, usize, &'a str);

impl Nets {
    pub(super) fn new(was: &Board, now: &Board, parts: &Links) -> Self {
        let old_part = |p: usize| parts.now[p].map_or((true, p), |now| (false, now));
        let old = pins(was, old_part);
        let new = pins(now, |p| (false, p));
        let mut links = Links::new(old.len(), new.len());
        // Two nets without a part, such as two labels on one wire, are the same by name only
        links.pair(
            |i| Some((&old[i], &was.nets[i].name)),
            |i| Some((&new[i], &now.nets[i].name)),
        );
        let some = |pins: &[BTreeSet<Pin<'_>>], i: usize| !pins[i].is_empty();
        links.pair(
            |i| some(&old, i).then_some(&old[i]),
            |i| some(&new, i).then_some(&new[i]),
        );
        let is_same_was = links.now.iter().map(Option::is_some).collect();
        let is_same_now = links.was.iter().map(Option::is_some).collect();
        links.pair(|i| Some(&was.nets[i].name), |i| Some(&now.nets[i].name));
        for (_, i, j) in in_common(&old, &new) {
            if links.now[i].is_none() && links.was[j].is_none() {
                links.join(i, j);
            }
        }
        Self {
            links,
            is_same_was,
            is_same_now,
        }
    }

    /// Whether a net connects the same pins and has the same name on both sides
    pub(super) fn is_untouched(
        &self,
        (was, now): (&Board, &Board),
        net: NetId,
        side: Side,
    ) -> bool {
        let i = net.index();
        let other = match side {
            Side::Was => self.links.now[i].map(|j| (i, j)),
            Side::Now => self.links.was[i].map(|j| (j, i)),
        };
        let has_same_name = other.is_some_and(|(i, j)| was.nets[i].name == now.nets[j].name);
        let is_same = match side {
            Side::Was => self.is_same_was[i],
            Side::Now => self.is_same_now[i],
        };
        has_same_name && is_same
    }
}

/// One of the two revisions
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Side {
    Was,
    Now,
}

/// The pins of each net, without those of virtual parts
fn pins(b: &Board, part: impl Fn(usize) -> (bool, usize)) -> Vec<BTreeSet<Pin<'_>>> {
    let of = |net: &better_erc::model::Net| {
        let pins = net.pins.iter().map(|p| b.pin(*p));
        let real = pins.filter(|p| is_real(b, p.part.index()));
        let named = real.map(|p| {
            let (is_old_only, i) = part(p.part.index());
            (is_old_only, i, p.number.as_str())
        });
        named.collect()
    };
    b.nets.iter().map(of).collect()
}

/// The older and open nets that share pins, with the most pins first
fn in_common(was: &[BTreeSet<Pin<'_>>], now: &[BTreeSet<Pin<'_>>]) -> Vec<(usize, usize, usize)> {
    let mut nets: BTreeMap<Pin<'_>, usize> = BTreeMap::new();
    for (i, pins) in was.iter().enumerate() {
        nets.extend(pins.iter().map(|p| (*p, i)));
    }
    let mut shared: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (j, pins) in now.iter().enumerate() {
        for i in pins.iter().filter_map(|p| nets.get(p)) {
            *shared.entry((*i, j)).or_default() += 1;
        }
    }
    let mut all: Vec<_> = shared.into_iter().map(|((i, j), n)| (n, i, j)).collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    all
}

/// The older part of an open one
pub(super) fn older_part(parts: &Links, now: PartId) -> Option<PartId> {
    parts.was[now.index()].map(PartId::from_index)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pairs two lists of keys
    fn paired(was: &[&str], now: &[&str]) -> Vec<Option<usize>> {
        let mut links = Links::new(was.len(), now.len());
        links.pair(|i| Some(was[i]), |i| Some(now[i]));
        links.was
    }

    #[test]
    fn a_key_pairs_when_each_side_has_it_once() {
        assert_eq!(
            paired(&["a", "b"], &["b", "c", "a"]),
            [Some(1), None, Some(0)]
        );
        assert_eq!(paired(&["a", "a", "b"], &["a", "b"]), [None, Some(2)]);
        assert_eq!(paired(&["a"], &["a", "a"]), [None, None]);
    }

    #[test]
    fn keys_that_several_have_pair_in_their_order() {
        let mut links = Links::new(2, 3);
        links.pair_each(|_| Some("a"), |i| Some(["a", "b", "a"][i]));
        assert_eq!(links.was, [Some(0), None, Some(1)]);
        assert_eq!(links.now, [Some(0), Some(2)]);
        // Fewer than before leave the last one over
        let mut links = Links::new(2, 1);
        links.pair_each(|_| Some("a"), |_| Some("a"));
        assert_eq!(links.now, [Some(0), None]);
    }

    #[test]
    fn a_later_round_leaves_the_pairs_of_an_earlier_one() {
        let mut links = Links::new(2, 2);
        links.pair(|i| (i == 0).then_some(0), |i| (i == 1).then_some(0));
        links.pair(|_| Some(0), |_| Some(0));
        assert_eq!(links.was, [Some(1), Some(0)]);
        assert_eq!(links.now, [Some(1), Some(0)]);
    }

    #[test]
    fn nets_with_the_most_pins_in_common_come_first() {
        let pins = |numbers: &[&'static str]| -> BTreeSet<Pin<'static>> {
            numbers.iter().map(|n| (false, 0, *n)).collect()
        };
        let was = [pins(&["1", "2", "3"])];
        let now = [pins(&["1"]), pins(&["2", "3"]), pins(&["4"])];
        assert_eq!(in_common(&was, &now), [(2, 0, 1), (1, 0, 0)]);
    }
}
