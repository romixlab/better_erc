//! The lines of a bus that have no partner by name, or one partner too many: for `HS-4`

use crate::meta::{CheckMeta, Severity};
use crate::text::pin_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::{can_line, is_high_speed_lane, is_mipi_lane, usb_data};
use erc_analysis::names::{DiffHalf, Half, diff_half, pair_halves};
use erc_model::{LabelKind, NetId, PartId, PinId, SheetId};
use std::collections::{BTreeMap, BTreeSet};

/// Whether a pin name states a line of USB, CAN, MIPI or a multi-gigabit lane. An analog `IN1+` is none: several such
/// inputs may share one reference.
fn is_bus_line(name: &str) -> bool {
    usb_data(name).is_some()
        || can_line(name).is_some()
        || is_high_speed_lane(name)
        || is_mipi_lane(name)
}

/// Whether a fitted part has a pin of such a bus on the net
fn carries_bus(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net).any(|pin| cx.fitted(b.pin(pin).part) && is_bus_line(&b.pin(pin).name))
}

/// The nets of a pair as the labels of one sheet write it
#[derive(Default)]
struct Labelled {
    pos: BTreeSet<NetId>,
    neg: BTreeSet<NetId>,
}

impl Labelled {
    fn of(&self, half: Half) -> &BTreeSet<NetId> {
        if half == Half::Pos {
            &self.pos
        } else {
            &self.neg
        }
    }
}

/// A net that the labels of one sheet make a half of two pairs, whose other halves are two different nets: a line
/// of one pair is connected to a line of the other. Two names of one pair share both nets and are right.
pub(super) fn shared_lines(cx: &Ctx, meta: &'static CheckMeta) -> Vec<Finding> {
    let b = cx.board();
    let nets = (0..b.nets.len()).map(NetId::from_index);
    let mut pairs: BTreeMap<(SheetId, String), Labelled> = BTreeMap::new();
    for net in nets.filter(|net| !cx.power().is_power_net(*net)) {
        for (sheet, half) in labelled_halves(cx, net) {
            let pair = pairs.entry((sheet, half.base)).or_default();
            match half.half {
                Half::Pos => pair.pos.insert(net),
                Half::Neg => pair.neg.insert(net),
            };
        }
    }
    let pairs: Vec<((SheetId, String), Labelled)> = pairs.into_iter().collect();
    let mut found: BTreeMap<NetId, (BTreeSet<&str>, BTreeSet<NetId>)> = BTreeMap::new();
    for (i, ((sheet, base), pair)) in pairs.iter().enumerate() {
        for ((_, other_base), other) in pairs[i + 1..].iter().take_while(|((s, _), _)| s == sheet) {
            for (half, far) in [(Half::Pos, Half::Neg), (Half::Neg, Half::Pos)] {
                let (one, two) = (pair.of(far), other.of(far));
                // A half tied to its own partner is `SHORT-12`
                let apart = !one.is_empty() && !two.is_empty() && one.is_disjoint(two);
                for net in pair.of(half).intersection(other.of(half)) {
                    if apart && !one.contains(net) && !two.contains(net) && carries_bus(cx, *net) {
                        let (bases, partners) = found.entry(*net).or_default();
                        bases.extend([base.as_str(), other_base.as_str()]);
                        partners.extend(one.iter().chain(two).copied());
                    }
                }
            }
        }
    }
    let finding = |(net, (bases, partners)): (NetId, (BTreeSet<&str>, BTreeSet<NetId>))| {
        let bases: Vec<&str> = bases.into_iter().collect();
        let names: Vec<&str> = partners.iter().map(|n| b.net(*n).name.as_str()).collect();
        cx.finding(meta)
            .net(net)
            .related_nets(partners.iter().copied())
            .message(format!(
                "{} is a line of several differential pairs by its labels ({}), and their other lines are separate \
                 nets ({}): one line of each pair is connected to the others",
                b.net(net).name,
                bases.join(", "),
                names.join(", ")
            ))
            .fix("one pair of nets for each pair; rename the label that was copied from the other pair")
            .build()
    };
    found.into_iter().map(finding).collect()
}

/// The halves of pairs that the labels on a net state, each with its sheet
fn labelled_halves(cx: &Ctx, net: NetId) -> Vec<(SheetId, DiffHalf)> {
    let b = cx.board();
    b.net(net)
        .labels
        .iter()
        .map(|id| b.label(*id))
        .filter(|label| label.kind != LabelKind::Directive && !label.kind.is_power())
        .filter_map(|label| Some((label.sheet, diff_half(&label.text)?)))
        .collect()
}

/// The nets that are named as one half of a pair, have no net of the other half, and join pins of that half on two
/// or more parts. The other pins of these parts are open at one of them, or share a net whose name is no half.
/// `paired` are the nets that have a partner by name.
pub(super) fn lone_lines(
    cx: &Ctx,
    meta: &'static CheckMeta,
    nets: &[NetId],
    paired: &BTreeSet<NetId>,
) -> Vec<Finding> {
    let lone = nets.iter().filter(|net| !paired.contains(net));
    lone.filter_map(|net| lone_line(cx, meta, *net)).collect()
}

fn lone_line(cx: &Ctx, meta: &'static CheckMeta, net: NetId) -> Option<Finding> {
    let b = cx.board();
    let name = b.net(net).name.as_str();
    let own = diff_half(name)?;
    let parts: BTreeSet<PartId> = net_pins(b, net)
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part))
        .collect();
    let partners: Vec<Vec<PinId>> = parts
        .into_iter()
        .map(|part| partner_pins(cx, part, net, own.half))
        .filter(|pins| !pins.is_empty())
        .collect();
    if partners.len() < 2 {
        return None;
    }
    let open: Vec<PinId> = partners
        .iter()
        .filter(|pins| pins.iter().all(|pin| connected(cx, *pin).is_none()))
        .flatten()
        .copied()
        .collect();
    if !open.is_empty() {
        return Some(
            cx.finding(meta)
                .net(net)
                .pins(open.iter().copied())
                .message(format!(
                    "{name} is one line of a differential pair whose other line is missing: {} open",
                    if open.len() == 1 {
                        format!("{} is", pin_list(cx, &open))
                    } else {
                        format!("{} are", pin_list(cx, &open))
                    }
                ))
                .fix("connect the other line of the pair as well")
                .build(),
        );
    }
    // The one net on which the other pins of all the parts meet
    let mut ends = partners.iter().map(|pins| {
        let nets = pins.iter().filter_map(|pin| connected(cx, *pin));
        nets.collect::<BTreeSet<NetId>>()
    });
    let first = ends.next()?;
    let common = ends.fold(first, |all, next| {
        all.intersection(&next).copied().collect()
    });
    let other = *common.first()?;
    let other_name = b.net(other).name.as_str();
    // Two halves in two styles are `NAME-2`, a shorted pair is `SHORT-12`, a rail is no line of the pair
    let named_apart = diff_half(other_name).is_some_and(|half| half.key() == own.key());
    // With a label as this partner on a half of another pair, it is a line that two pairs share
    let shared = diff_half(other_name).is_some() && labelled_as_partner(cx, net, other);
    if other == net || cx.power().is_power_net(other) || named_apart || shared {
        return None;
    }
    Some(
        cx.finding(meta)
            .severity(Severity::Suggestion)
            .nets([net, other])
            .message(format!(
                "{name} is named as one line of a differential pair, and the other line is {other_name}: a layout \
                 tool does not pair them"
            ))
            .fix(format!("name {other_name} as the other half of {name}"))
            .build(),
    )
}

/// Whether a label on `other` states the other half of a pair that a label on `net` states, on the same sheet
fn labelled_as_partner(cx: &Ctx, net: NetId, other: NetId) -> bool {
    let halves = labelled_halves(cx, other);
    labelled_halves(cx, net).iter().any(|(sheet, own)| {
        halves
            .iter()
            .any(|(s, half)| s == sheet && half.base == own.base && half.half != own.half)
    })
}

/// The pins of a part that are the other half of its bus pins on `net`; those have to be the half `own`
fn partner_pins(cx: &Ctx, part: PartId, net: NetId, own: Half) -> Vec<PinId> {
    let b = cx.board();
    let pins = &b.part(part).pins;
    let names: Vec<&str> = pins.iter().map(|pin| b.pin(*pin).name.as_str()).collect();
    pair_halves(&names)
        .0
        .iter()
        .map(|pair| match own {
            Half::Pos => (pins[pair.pos], pins[pair.neg]),
            Half::Neg => (pins[pair.neg], pins[pair.pos]),
        })
        .filter(|(near, _)| b.pin(*near).net == Some(net) && is_bus_line(&b.pin(*near).name))
        .map(|(_, far)| far)
        .collect()
}
