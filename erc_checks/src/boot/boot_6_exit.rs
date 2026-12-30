//! Whether the lines of an MCU's interface leave the board while its firmware does not run, for `BOOT-6` and
//! `LOGIC-5`: the connectors, test points and other controllers they reach, and the parts on the way that only that
//! firmware wakes or configures

use super::boot_6_supply::{Unsupplied, unsupplied};
use super::boot_8;
use super::boot_pins::{Level, level};
use crate::Ctx;
use crate::io::io_levels::{control, level_name, on_level, reset_level};
use crate::text::{designators, pin_list};
use crate::usb::connected;
use erc_analysis::conduction::inner::When;
use erc_analysis::conduction::{Edge, Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// Most parts between two places of a line: series resistors, a switch, a translator
const PARTS_MAX: usize = 4;

/// Most USB hubs in a row
const HUBS_MAX: usize = 3;

/// An enable, output enable, shutdown or reset pin that keeps its part off until a controller drives it, or a select pin
/// that keeps one throw of a switch open
#[derive(Clone)]
pub(crate) struct HeldOff {
    pub pin: PinId,
    /// The level it is held at, `true` for high
    pub high: bool,
    /// The controller pins that can wake the part, all there are
    pub drivers: Vec<PinId>,
    /// The resistors that hold it; none for the part's own pull
    pub pulls: BTreeSet<PartId>,
}

impl HeldOff {
    /// `R5 holds U3.26 (RESET_N) low until U1.1 (PC13) drives it`
    pub(crate) fn text(&self, cx: &Ctx) -> String {
        let by = if self.pulls.is_empty() {
            "its own pull".to_owned()
        } else {
            designators(cx, self.pulls.iter().copied())
        };
        format!(
            "{by} {} {} {} until {} drives it",
            if self.pulls.len() > 1 {
                "hold"
            } else {
                "holds"
            },
            pin_list(cx, &[self.pin]),
            level_name(self.high),
            pin_list(cx, &self.drivers),
        )
    }

    /// The part all of the drivers are pins of
    pub(crate) fn driver_part(&self, cx: &Ctx) -> Option<PartId> {
        let mut parts = self.drivers.iter().map(|p| cx.board().pin(*p).part);
        let first = parts.next()?;
        parts.all(|p| p == first).then_some(first)
    }
}

/// What holds a pin at the level that keeps its part off. `None` when it is on, may be on, or when anything but ports
/// that wait for firmware or an enable can drive it.
pub(crate) fn held_off(cx: &Ctx, pin: PinId) -> Option<HeldOff> {
    held_against(cx, pin, on_level(cx, pin)?)
}

/// What holds a pin at the level opposite to `on` until a port drives it, as [`held_off`] does for an enable
fn held_against(cx: &Ctx, pin: PinId, on: bool) -> Option<HeldOff> {
    let net = connected(cx, pin)?;
    let levels = control(cx, net, &[pin]);
    if levels.held || levels.loose.is_empty() {
        return None;
    }
    let inside = || {
        let pull = cx.pins().get(pin)?.pull.as_ref()?;
        Some(pull.value.side == PullSide::Up)
    };
    let high = match (levels.up, levels.down) {
        (true, false) => true,
        (false, true) => false,
        (false, false) => inside()?,
        (true, true) => return None,
    };
    let on_inside = inside() == Some(on);
    if high == on || on_inside || reset_level(cx, &levels.loose).is_some_and(|l| l.value == on) {
        return None;
    }
    let ties = level(cx, net);
    let ties = if high { &ties.up } else { &ties.down };
    let pulls = Level::strongest(ties)
        .map(|tie| tie.parts.iter().copied().collect())
        .unwrap_or_default();
    Some(HeldOff {
        pin,
        high,
        drivers: levels.loose,
        pulls,
    })
}

/// A reason why a part does not work until the firmware of an MCU runs
pub(crate) enum Cause {
    HeldOff(HeldOff),
    /// Strapped, by these pins, to wait for its configuration
    Unconfigured(Vec<PinId>),
    /// All its supplies are switched off
    Unsupplied(Unsupplied),
    /// A select pin leads the common pin of a switch to another throw
    OtherThrow(HeldOff),
}

impl Cause {
    /// The reason in words, for a part that waits for `mcu`
    pub(crate) fn text(&self, cx: &Ctx, part: PartId, mcu: PartId) -> String {
        match self {
            Cause::HeldOff(held) => held.text(cx),
            Cause::OtherThrow(held) => format!("{}, which selects another throw", held.text(cx)),
            Cause::Unsupplied(off) => format!("{} {}", designators(cx, [part]), off.text(cx)),
            Cause::Unconfigured(_) => format!(
                "{} waits for {} to write its configuration",
                designators(cx, [part]),
                designators(cx, [mcu])
            ),
        }
    }

    /// The pins that the reason rests on
    pub(crate) fn pins(&self) -> Vec<PinId> {
        match self {
            Cause::HeldOff(held) | Cause::OtherThrow(held) => {
                let mut pins = held.drivers.clone();
                pins.push(held.pin);
                pins
            }
            Cause::Unconfigured(straps) => straps.clone(),
            Cause::Unsupplied(off) => off.pins(),
        }
    }

    /// The parts that the reason rests on, but for the one that does not work
    pub(crate) fn parts(&self) -> BTreeSet<PartId> {
        match self {
            Cause::HeldOff(held) | Cause::OtherThrow(held) => held.pulls.clone(),
            Cause::Unconfigured(_) => BTreeSet::new(),
            Cause::Unsupplied(off) => off.parts.clone(),
        }
    }
}

/// Why a part does not work until the firmware of `mcu` runs; empty for one that may work. For a switch that works, the
/// select pins that keep one of its throws open.
pub(crate) fn causes(cx: &Ctx, part: PartId, mcu: PartId) -> Vec<Cause> {
    let whole = Asleep::of(cx, mcu).causes(part);
    if whole.is_empty() {
        open_throws(cx, part, mcu)
    } else {
        whole
    }
}

/// The parts that do not work while the firmware of an MCU does not run
struct Asleep<'c, 'a> {
    cx: &'c Ctx<'a>,
    mcu: PartId,
    unsupplied: BTreeMap<PartId, Unsupplied>,
}

impl<'c, 'a> Asleep<'c, 'a> {
    fn of(cx: &'c Ctx<'a>, mcu: PartId) -> Asleep<'c, 'a> {
        Asleep {
            cx,
            mcu,
            unsupplied: unsupplied(cx, mcu),
        }
    }

    /// Why the whole part does not work; empty for one that may work
    fn causes(&self, part: PartId) -> Vec<Cause> {
        let Asleep { cx, mcu, .. } = *self;
        if part == mcu || cx.classes().get(part).is_programmable() {
            return Vec::new();
        }
        let mut out: Vec<Cause> = cx
            .pins()
            .of_part(cx.view(), part, |what| what.runs_high().is_some())
            .filter_map(|pin| held_off(cx, pin))
            .filter(|held| held.driver_part(cx) == Some(mcu))
            .map(Cause::HeldOff)
            .collect();
        if let Some((straps, controllers)) = boot_8::waits_for(cx, part)
            && controllers == BTreeSet::from([mcu])
        {
            out.push(Cause::Unconfigured(straps));
        }
        if let Some(off) = self.unsupplied.get(&part) {
            out.push(Cause::Unsupplied(off.clone()));
        }
        out
    }

    /// Whether a line does not get through a channel of a part
    fn blocks(&self, edge: &Edge) -> bool {
        !self.causes(edge.part).is_empty() || !opened(self.cx, edge, self.mcu).is_empty()
    }
}

/// The levels that a channel needs at pins of its part to conduct, all of them. Empty for one without data, and where
/// one of several conditions is enough.
fn needed(cx: &Ctx, edge: &Edge) -> Vec<(PinId, bool)> {
    fn add(when: &When, out: &mut Vec<(PinId, bool)>) {
        match when {
            When::High(pin) => out.push((*pin, true)),
            When::Low(pin) => out.push((*pin, false)),
            When::All(terms) => terms.iter().for_each(|term| add(term, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    if edge.element == Element::PassGate
        && let Some((_, inner)) = cx.conduction().inner_of(edge)
    {
        add(&inner.when, &mut out);
    }
    out
}

/// The pins that keep a channel of a switch open until the firmware of `mcu` drives them
fn opened(cx: &Ctx, edge: &Edge, mcu: PartId) -> Vec<HeldOff> {
    needed(cx, edge)
        .into_iter()
        .filter_map(|(pin, on)| held_against(cx, pin, on))
        .filter(|held| held.driver_part(cx) == Some(mcu))
        .collect()
}

/// The pins that keep a throw of a part open, each once
fn open_throws(cx: &Ctx, part: PartId, mcu: PartId) -> Vec<Cause> {
    let edges = || cx.conduction().edges.iter().filter(move |e| e.part == part);
    let closed_by = |held: &HeldOff| {
        edges().any(|edge| needed(cx, edge).contains(&(held.pin, held.high)))
    };
    let held: BTreeMap<PinId, HeldOff> = edges()
        .flat_map(|edge| opened(cx, edge, mcu))
        .map(|held| (held.pin, held))
        .collect();
    held.into_values()
        .map(|held| {
            if closed_by(&held) {
                Cause::OtherThrow(held)
            } else {
                Cause::HeldOff(held)
            }
        })
        .collect()
}

/// Where the lines of an interface go with the firmware of its MCU not running
pub(crate) enum Exit {
    /// Out of the board, or to another controller
    Open,
    /// Out of the board only through these parts, which do not work then
    Blocked(BTreeSet<PartId>),
    /// Nowhere all together
    Nowhere,
}

/// The connectors, controllers, transceivers and test points a line reaches, each with the parts on the way that do
/// not work
type Ends = BTreeMap<PartId, BTreeSet<PartId>>;

/// Where the interface on `lines`, pins of `mcu`, goes: all lines to one part, or each to a test point
pub(crate) fn exit(cx: &Ctx, mcu: PartId, lines: &[PinId]) -> Exit {
    let asleep = Asleep::of(cx, mcu);
    let ends: Vec<Ends> = lines
        .iter()
        .map(|pin| {
            let mut out = Ends::new();
            if let Some(net) = connected(cx, *pin) {
                follow(&asleep, net, &BTreeSet::new(), HUBS_MAX, &mut out);
            }
            out
        })
        .collect();
    let probed = |ends: &Ends| {
        ends.iter().any(|(part, blocks)| {
            blocks.is_empty() && cx.classes().get(*part) == PartClass::TestPoint
        })
    };
    let Some(first) = ends.first() else {
        return Exit::Nowhere;
    };
    if ends.iter().all(probed) {
        return Exit::Open;
    }
    let best = first
        .keys()
        .filter_map(|part| {
            let blocks = ends
                .iter()
                .map(|line| line.get(part))
                .collect::<Option<Vec<&BTreeSet<PartId>>>>()?;
            Some(blocks.into_iter().flatten().copied().collect())
        })
        .min_by_key(|blocks: &BTreeSet<PartId>| blocks.len());
    match best {
        None => Exit::Nowhere,
        Some(blocks) if blocks.is_empty() => Exit::Open,
        Some(blocks) => Exit::Blocked(blocks),
    }
}

/// Adds the ends of a line that has reached `net` through the parts `blocks` that do not work
fn follow(
    asleep: &Asleep<'_, '_>,
    net: NetId,
    blocks: &BTreeSet<PartId>,
    hubs_left: usize,
    out: &mut Ends,
) {
    let Asleep { cx, mcu, .. } = *asleep;
    let b = cx.board();
    let power = cx.power();
    if power.is_power_net(net) {
        return;
    }
    let limits = Limits {
        parts_max: PARTS_MAX,
        stop_at_power: true,
    };
    let mut places = vec![(net, blocks.clone())];
    for path in cx.conduction().reach(power, net, Mode::Logic, limits) {
        if power.is_power_net(path.end) {
            continue;
        }
        let mut blocks = blocks.clone();
        blocks.extend(
            path.edges
                .iter()
                .map(|i| &cx.conduction().edges[*i])
                .filter(|edge| asleep.blocks(edge))
                .map(|edge| edge.part),
        );
        places.push((path.end, blocks));
    }
    for (net, blocks) in places {
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            if part == mcu || !cx.fitted(part) {
                continue;
            }
            let upstream = to_host(cx, pin);
            if !upstream.is_empty() {
                let mut blocks = blocks.clone();
                if !asleep.causes(part).is_empty() {
                    blocks.insert(part);
                }
                if hubs_left > 0 {
                    for net in upstream {
                        follow(asleep, net, &blocks, hubs_left - 1, out);
                    }
                }
            } else if is_end(asleep, part) {
                let shortest = out.entry(part).or_insert_with(|| blocks.clone());
                if blocks.len() < shortest.len() {
                    shortest.clone_from(&blocks);
                }
            }
        }
    }
}

/// The nets of a USB hub's lines to the host, for a pin of one of its ports; none for any other pin
fn to_host(cx: &Ctx, pin: PinId) -> Vec<NetId> {
    let part = cx.board().pin(pin).part;
    let Some(hub) = cx
        .part_data()
        .get(part)
        .and_then(|entry| entry.data.usb_hub.as_ref())
    else {
        return Vec::new();
    };
    let on_port = hub
        .ports
        .iter()
        .flatten()
        .any(|name| named_pins(cx.view(), part, std::slice::from_ref(name)).contains(&pin));
    if !on_port {
        return Vec::new();
    }
    hub.upstream
        .iter()
        .flat_map(|name| named_pins(cx.view(), part, std::slice::from_ref(name)))
        .filter_map(|p| connected(cx, p))
        .collect()
}

/// Whether a host may be at the part: a connector, a test point, another controller, or a transceiver that works. A
/// transceiver in standby until its controller wakes it is no end, nor a mistake (`SER-15`). Nor is a mated connector: what
/// the other board has behind it is on the same net.
fn is_end(asleep: &Asleep<'_, '_>, part: PartId) -> bool {
    let class = asleep.cx.classes().get(part);
    match class {
        PartClass::TestPoint => true,
        PartClass::Transceiver { .. } => asleep.causes(part).is_empty(),
        _ => class.is_connector() || class.is_programmable(),
    }
}
