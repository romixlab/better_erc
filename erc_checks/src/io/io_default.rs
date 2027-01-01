//! What goes wrong while every port is in its default state, for `IO-4` and `IO-5`: two supplies switched onto one
//! rail, and two tri-state outputs that both drive one line. [`super::io_joined`] adds half bridges and bus switches.
//!
//! The outputs of a shift register are random from power-up until firmware loads it, by its part data. Such an output
//! may be at either level, so it can switch on whatever it controls.
//!
//! A fault that rests on the state of a port that nothing states is `IO-4`'s, one where the project or the part data
//! states all of them is `IO-5`'s, so no fault is in both. A line whose level is not known gives no finding: `IO-3`,
//! `IO-11` and `IO-12` ask for the pull that is missing there.

use super::io_joined;
use super::io_levels::{control, level_name, on_level, ports};
use crate::conn::circuit_protect::graph;
use crate::finding::FindingBuilder;
use crate::meta::CheckMeta;
use crate::pin_data::pin_data;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::conduction::Element;
use erc_analysis::default_state::{DefaultPower, Settled, line_level};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::power_states::{ALL_ON, Cause, Control, Feed, OFF};
use erc_analysis::power_tree::ConverterKind;
use erc_analysis::value::format_si;
use erc_model::part_data::{PullSide, ResetState};
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// Supplies whose voltages differ by less than this share count as equal: either may feed the other
const EQUAL_VOLTS: f64 = 0.05;

/// What a pin that decides a fault does until firmware sets it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Start {
    Port(ResetState),
    /// High or low by chance; the fault needs this level, `true` for high
    Random(bool),
}

/// The pins that decide a fault, each with what it does by default
pub(super) type Deciding = BTreeMap<PinId, Fact<Start>>;

/// All pins that decide a fault together; `None` when one output would have to be high and low at once
pub(super) fn together<'d>(sets: impl IntoIterator<Item = &'d Deciding>) -> Option<Deciding> {
    let mut out = Deciding::new();
    for (pin, start) in sets.into_iter().flatten() {
        let known = out.entry(*pin).or_insert_with(|| start.clone());
        if known.value != start.value {
            return None;
        }
    }
    Some(out)
}

/// Which faults a check takes
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rests {
    /// Those that rest on a state nothing states
    Assumed,
    /// Those whose ports all have a stated state
    Known,
}

impl Rests {
    pub(super) fn of(ports: &Deciding, is_estimate: bool) -> Rests {
        if is_estimate || ports.values().any(|state| state.source.is_estimate()) {
            Rests::Assumed
        } else {
            Rests::Known
        }
    }
}

/// The faults of the board with its ports in their default state
pub(super) fn faults(cx: &Ctx, meta: &'static CheckMeta, wanted: Rests) -> Vec<Finding> {
    let mut out = joined_supplies(cx, meta, wanted);
    out.extend(opposed_outputs(cx, meta, wanted));
    out.extend(io_joined::bridges(cx, meta, wanted));
    out.extend(io_joined::closed_switches(cx, meta, wanted));
    out
}

/// A supply that reaches a rail
pub(crate) struct Supply {
    /// The net it comes from, before the switches on the way
    pub origin: NetId,
    /// The feeds from the origin to the rail, by index, the last one first
    pub way: Vec<usize>,
    /// Whether current surely passes the way from the rail to the origin too
    passes_back: bool,
}

/// What passes power at one moment
pub(crate) struct Live {
    /// The feeds that surely do, by index
    pub feeds: BTreeSet<usize>,
    /// Those of them that a line switches on
    pub switched: BTreeSet<usize>,
    /// The nets that surely have power
    pub nets: BTreeSet<NetId>,
}

impl Live {
    /// With `on`, the feeds that pass power by default and the pins that decide it
    fn by_default(cx: &Ctx, power: &DefaultPower, on: &BTreeMap<usize, Deciding>) -> Live {
        let switched = on.iter().filter(|(_, pins)| !pins.is_empty());
        let nets = (0..cx.board().nets.len()).map(NetId::from_index);
        Live {
            feeds: on.keys().copied().collect(),
            switched: switched.map(|(i, _)| *i).collect(),
            nets: nets.filter(|net| power.is_on(*net)).collect(),
        }
    }
}

/// The feeds that pass power by default, and those that a random output may switch on, with the pins that decide it
fn feeds_on(cx: &Ctx, power: &DefaultPower) -> BTreeMap<usize, Deciding> {
    let feeds = &cx.power_states().feeds;
    let pins = |settled: &Settled| -> Deciding {
        let ports = settled.ports.iter().cloned();
        ports
            .map(|(pin, state)| (pin, state.map(Start::Port)))
            .collect()
    };
    let on = |(i, settled): (usize, &Option<Settled>)| match settled {
        Some(settled) => settled.is_on.then(|| (i, pins(settled))),
        None => Some((i, by_chance(cx, &feeds[i])?)),
    };
    power.feeds.iter().enumerate().filter_map(on).collect()
}

/// The random output that may switch a feed on, when it alone drives the control of the feed
fn by_chance(cx: &Ctx, feed: &Feed) -> Option<Deciding> {
    let Control::Driven {
        driver,
        high,
        others,
        ..
    } = &feed.control.value
    else {
        return None;
    };
    (feed.terms.is_none() && others.is_empty())
        .then(|| random_output(cx, *driver, *high))
        .flatten()
}

/// The rails that two supplies are switched onto, in the first of the listed states that has it
fn joined_supplies(cx: &Ctx, meta: &'static CheckMeta, wanted: Rests) -> Vec<Finding> {
    let states = cx.power_states();
    // No firmware runs, so what a listed state has switched off by a pin is not
    let mut changes: Vec<(&str, BTreeSet<Cause>)> = Vec::new();
    for state in states.states.iter().filter(|s| s.name != OFF) {
        let causes = state.causes.iter().copied();
        let causes: BTreeSet<Cause> = causes
            .filter(|cause| matches!(cause, Cause::Absent(_) | Cause::Stated(_)))
            .collect();
        if !changes.iter().any(|(_, known)| *known == causes) {
            changes.push((&state.name, causes));
        }
    }
    let mut out = Vec::new();
    let mut reported: BTreeSet<NetId> = BTreeSet::new();
    for (state, causes) in changes {
        let tree = cx.power_tree();
        let Some(power) = DefaultPower::of(ports(cx), states, tree, graph(cx), &causes) else {
            continue;
        };
        let on = feeds_on(cx, &power);
        let live = Live::by_default(cx, &power, &on);
        for feed in live.switched.iter().map(|i| &states.feeds[*i]) {
            if reported.contains(&feed.to) {
                continue;
            }
            let rail = one_rail(cx, feed.to);
            let supplies = clashing(cx, supplies(cx, &live, &rail));
            if supplies.is_empty() {
                continue;
            }
            let ways = supplies.iter().flat_map(|s| &s.way);
            let Some(deciding) = together(ways.filter_map(|i| on.get(i))) else {
                continue;
            };
            let on_way = |i: &usize| states.feeds[*i].control.source.is_estimate();
            let is_estimate = supplies.iter().flat_map(|s| &s.way).any(on_way);
            if deciding.is_empty() {
                continue;
            }
            reported.extend(&rail);
            if Rests::of(&deciding, is_estimate) == wanted {
                out.push(joined(cx, meta, state, (feed.to, &supplies[..]), &deciding));
            }
        }
    }
    out
}

/// The nets one with a rail through parts that switch nothing; a jumper may be open
pub(crate) fn one_rail(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let passes = |l: &Link| match l.kind {
        LinkKind::Ferrite | LinkKind::Fuse | LinkKind::Inductor => true,
        LinkKind::Resistor => l.ohms.is_some_and(|ohms| ohms <= MAX_FEED_OHMS),
        LinkKind::Jumper => false,
        _ => l.transparent(),
    };
    cx.feeds().region([net], &passes).into_keys().collect()
}

/// The supplies that surely reach a rail
pub(crate) fn supplies(cx: &Ctx, live: &Live, rail: &BTreeSet<NetId>) -> Vec<Supply> {
    let states = cx.power_states();
    let mut out = Vec::new();
    for (i, feed) in states.feeds.iter().enumerate() {
        if rail.contains(&feed.to)
            && !rail.contains(&feed.from)
            && live.feeds.contains(&i)
            && live.nets.contains(&feed.from)
        {
            out.push(supply(cx, live, i));
        }
    }
    // A connector that only hands the rail out is no supply: one that brings power has something behind it
    let is_input = || {
        let mut feeds = states.feeds.iter();
        feeds.any(|f| rail.contains(&f.from) && !rail.contains(&f.to))
    };
    let mut brought = states.sources.iter().flat_map(|s| s.nets.iter());
    if let Some(origin) = brought.find(|net| rail.contains(net) && live.nets.contains(net))
        && is_input()
    {
        out.push(Supply {
            origin: *origin,
            way: Vec::new(),
            passes_back: true,
        });
    }
    out
}

/// The supply that a feed brings, followed back over the switches in front of it to a net of known voltage
fn supply(cx: &Ctx, live: &Live, feed: usize) -> Supply {
    let states = cx.power_states();
    let mut way = vec![feed];
    let mut origin = states.feeds[feed].from;
    while cx.power_tree().volts(origin).is_none() {
        let into = states.feeds.iter().enumerate();
        let mut into = into.filter(|(i, f)| f.to == origin && !way.contains(i));
        let (Some((i, before)), None) = (into.next(), into.next()) else {
            break;
        };
        if !live.feeds.contains(&i) || !carries_on(cx, before) {
            break;
        }
        way.push(i);
        origin = before.from;
    }
    let passes_back = way
        .iter()
        .all(|i| passes_back(cx, live, &states.feeds[*i], &way));
    Supply {
        origin,
        way,
        passes_back,
    }
}

/// Whether a feed gives its output the voltage of its input: a switch, a transistor or a link, no regulator
fn carries_on(cx: &Ctx, feed: &Feed) -> bool {
    let mut own = cx.power_tree().of_part(feed.part);
    own.all(|c| c.kind == ConverterKind::LoadSwitch)
        && !cx.classes().get(feed.part).is_diode()
        && cx.classes().get(feed.part) != PartClass::Transformer
}

/// Whether a feed that is on surely lets current pass from its output to its input
fn passes_back(cx: &Ctx, live: &Live, feed: &Feed, way: &[usize]) -> bool {
    let class = cx.classes().get(feed.part);
    if class.is_mosfet() {
        // Along its body diode a transistor feeds with its channel open too. The channel is closed when the gate is
        // that of a transistor which a line switches on
        let mut diodes = cx.conduction().edges_at(feed.from);
        let is_along = diodes.any(|e| {
            e.part == feed.part
                && e.element == Element::BodyDiode
                && (e.a, e.b) == (feed.from, feed.to)
        });
        let gate = |feed: &Feed| cx.board().pin(feed.enable?).net;
        let states = cx.power_states();
        let is_partner = |i: &usize| {
            let other = &states.feeds[*i];
            (other.from, other.to) != (feed.from, feed.to)
                && live.switched.contains(i)
                && gate(other).is_some()
                && gate(other) == gate(feed)
                && cx.classes().get(other.part) == class
        };
        return !is_along || way.iter().any(is_partner);
    }
    if class.is_resistor() || class.is_fuse() || class == PartClass::FerriteBead {
        return true;
    }
    // Of a load switch only its data says that it lets current back
    let data = cx.part_data().get(feed.part);
    let blocked = data.and_then(|entry| entry.data.reverse_blocked.as_ref());
    let mut own = cx.power_tree().of_part(feed.part);
    own.any(|c| c.kind == ConverterKind::LoadSwitch) && blocked.is_some_and(|b| !b.is)
}

/// Those of the supplies of one rail that drive current into another one, or get it
pub(crate) fn clashing(cx: &Ctx, supplies: Vec<Supply>) -> Vec<Supply> {
    let mut found: BTreeSet<usize> = BTreeSet::new();
    for (i, one) in supplies.iter().enumerate() {
        for (k, other) in supplies.iter().enumerate().skip(i + 1) {
            if clash(cx, one, other) {
                found.extend([i, k]);
            }
        }
    }
    let supplies = supplies.into_iter().enumerate();
    supplies
        .filter(|(i, _)| found.contains(i))
        .map(|(_, supply)| supply)
        .collect()
}

/// Whether two supplies on one rail work against each other: the lower one takes current from the higher one
fn clash(cx: &Ctx, one: &Supply, other: &Supply) -> bool {
    if one_rail(cx, one.origin).contains(&other.origin) {
        return false;
    }
    let states = cx.power_states();
    let is_made =
        || states.needs(one.origin, other.origin) || states.needs(other.origin, one.origin);
    let volts = |s: &Supply| cx.power_tree().volts(s.origin);
    match (volts(one), volts(other)) {
        (Some(a), Some(b)) if (a - b).abs() > EQUAL_VOLTS * a.abs().max(b.abs()) => {
            let lower = if a < b { one } else { other };
            lower.passes_back
        }
        // Two rails of one voltage may be one supply behind different switches
        (Some(_), Some(_)) => (one.passes_back || other.passes_back) && !is_made(),
        _ => one.passes_back && other.passes_back && !is_made(),
    }
}

/// `U1.3 (PA0) and U1.4 (PA1) are high-Z`: the ports by what they do
pub(super) fn ports_text(cx: &Ctx, deciding: &Deciding) -> String {
    let mut by_state: BTreeMap<&str, Vec<PinId>> = BTreeMap::new();
    for (pin, state) in deciding {
        by_state
            .entry(start_name(state.value))
            .or_default()
            .push(*pin);
    }
    let texts: Vec<String> = by_state
        .into_iter()
        .map(|(state, pins)| {
            let verb = if pins.len() == 1 { "is" } else { "are" };
            format!("{} {verb} {state}", pin_list(cx, &pins))
        })
        .collect();
    and_list(&texts)
}

/// Whether a random output takes part in a fault, which then only may happen
fn may_differ(deciding: &Deciding) -> bool {
    let is_random = |start: &Fact<Start>| matches!(start.value, Start::Random(_));
    deciding.values().any(is_random)
}

/// `which leaves`, or `which can leave` where chance decides
pub(super) fn leaves(deciding: &Deciding) -> &'static str {
    if may_differ(deciding) {
        "which can leave"
    } else {
        "which leaves"
    }
}

fn start_name(start: Start) -> &'static str {
    match start {
        Start::Port(state) => state_name(state),
        Start::Random(_) => "high or low by chance",
    }
}

fn state_name(state: ResetState) -> &'static str {
    match state {
        ResetState::HighZ => "high-Z",
        ResetState::Low => "low",
        ResetState::High => "high",
        ResetState::PullUp => "pulled up inside",
        ResetState::PullDown => "pulled down inside",
        ResetState::Analog => "analog and high-Z",
    }
}

/// The finding on the supplies that meet on a rail
fn joined(
    cx: &Ctx,
    meta: &'static CheckMeta,
    state: &str,
    (rail, supplies): (NetId, &[Supply]),
    deciding: &Deciding,
) -> Finding {
    let b = cx.board();
    let states = cx.power_states();
    let parts =
        |s: &Supply| -> BTreeSet<PartId> { s.way.iter().map(|i| states.feeds[*i].part).collect() };
    let names: Vec<String> = supplies
        .iter()
        .map(|s| {
            let volts = cx.power_tree().volts(s.origin);
            let volts = volts.map(|v| format!(" ({})", format_si(v, Unit::Volt)));
            let name = format!("{}{}", b.net(s.origin).name, volts.unwrap_or_default());
            match parts(s) {
                way if way.is_empty() => name,
                way => format!("{name} through {}", designators(cx, way)),
            }
        })
        .collect();
    let when = if state == ALL_ON {
        String::new()
    } else {
        format!(" in the state `{state}`")
    };
    let f = cx
        .finding(meta)
        .net(rail)
        .parts(supplies.iter().flat_map(parts))
        .related_nets(supplies.iter().map(|s| s.origin))
        .related_pins(deciding.keys().copied())
        .message(format!(
            "{}: before firmware runs, {}, which {} {} onto it{when}: one supply drives current into the other",
            b.net(rail).name,
            ports_text(cx, deciding),
            if may_differ(deciding) { "can switch" } else { "switches" },
            and_list(&names),
        ))
        .fix("pulls that leave at most one of the switches on while nothing drives the lines, or switches that block reverse current");
    with_states(cx, f, deciding).build()
}

/// The default state of each port as a fact
pub(super) fn with_states<'c, 'a>(
    cx: &Ctx,
    f: FindingBuilder<'c, 'a>,
    deciding: &Deciding,
) -> FindingBuilder<'c, 'a> {
    deciding.iter().fold(f, |f, (pin, state)| {
        f.fact(
            format!("{} until firmware runs", cx.board().pin_name(*pin)),
            start_name(state.value),
            state.source.clone(),
        )
    })
}

/// A tri-state output that is on in the default state
struct Output {
    pin: PinId,
    enable: PinId,
    ports: Deciding,
}

/// The lines that tri-state outputs of several parts drive at once, one finding for the lines of the same enables
fn opposed_outputs(cx: &Ctx, meta: &'static CheckMeta, wanted: Rests) -> Vec<Finding> {
    let b = cx.board();
    let mut by_enables: BTreeMap<BTreeSet<PinId>, (Vec<NetId>, Vec<Output>)> = BTreeMap::new();
    for net in (0..b.nets.len()).map(NetId::from_index) {
        if cx.power().is_power_net(net) {
            continue;
        }
        let pins: Vec<PinId> = net_pins(b, net).filter(|pin| is_output(cx, *pin)).collect();
        if pins.len() < 2 {
            continue;
        }
        let on: Vec<Output> = pins
            .into_iter()
            .filter_map(|pin| driving(cx, pin))
            .collect();
        let parts: BTreeSet<PartId> = on.iter().map(|o| b.pin(o.pin).part).collect();
        // Outputs that nothing ever turns off are no matter of the default state
        if parts.len() < 2 || on.iter().all(|o| o.ports.is_empty()) {
            continue;
        }
        // Outputs with one enable line are always on together, as buffers in parallel are: no pull changes that
        let lines: BTreeSet<Option<NetId>> = on.iter().map(|o| b.pin(o.enable).net).collect();
        if lines.len() < 2 {
            continue;
        }
        let enables = on.iter().map(|o| o.enable).collect();
        let (nets, outputs) = by_enables.entry(enables).or_default();
        nets.push(net);
        outputs.extend(on);
    }
    let found = by_enables.into_iter().filter_map(|(enables, (nets, on))| {
        let deciding = together(on.iter().map(|o| &o.ports))?;
        (Rests::of(&deciding, false) == wanted)
            .then(|| opposed(cx, meta, (&nets[..], &on[..]), &enables, &deciding))
    });
    found.collect()
}

/// Whether a pin is a tri-state output of a logic part, whose output enable alone decides whether it drives
fn is_output(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    let has_stage = match cx.pins().drive(pin) {
        Some(Drive::Tristate) => !class.is_programmable() && !class.is_translator(),
        // Many symbols have the output of a tri-state buffer as a plain one
        Some(Drive::PushPull) => matches!(class, PartClass::Logic { .. }),
        _ => false,
    };
    // The output for the next part of a chain has no tri-state stage: QH' and Q7S of a shift register
    has_stage && !p.name.ends_with('\'') && !p.name.eq_ignore_ascii_case("Q7S")
}

/// An output that its enable, and the chip selects of its part, surely have on in the default state
fn driving(cx: &Ctx, pin: PinId) -> Option<Output> {
    let enable = enable_of(cx, pin)?;
    let enabling = at_level(cx, enable, on_level(cx, enable)?)?;
    let ports = together([&enabling, &selecting(cx, cx.board().pin(pin).part)?])?;
    Some(Output { pin, enable, ports })
}

/// The ports that leave a tri-state output on in the default state
pub(super) fn drives_by_default(cx: &Ctx, pin: PinId) -> Option<Deciding> {
    is_output(cx, pin)
        .then(|| driving(cx, pin))?
        .map(|o| o.ports)
}

/// The pins that have a control input at a level, `true` for high, in the default state: for sure, or by chance where
/// a random output drives it
pub(super) fn at_level(cx: &Ctx, input: PinId, high: bool) -> Option<Deciding> {
    match enable_level(cx, input) {
        Some((level, ports)) => (level == high).then_some(ports),
        None => driven_by_chance(cx, input, high),
    }
}

/// The random output that alone drives the line of a control input
fn driven_by_chance(cx: &Ctx, input: PinId, high: bool) -> Option<Deciding> {
    let b = cx.board();
    let net = b.pin(input).net?;
    if cx.power().is_power_net(net) {
        return None;
    }
    let far = series_neighbours(cx.view(), cx.classes(), cx.power(), net);
    let nets: BTreeSet<NetId> = far.into_iter().map(|(_, far)| far).chain([net]).collect();
    let outputs: Vec<(PinId, Deciding)> = nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .filter_map(|pin| Some((pin, random_output(cx, pin, high)?)))
        .collect();
    let [(output, deciding)] = &outputs[..] else {
        return None;
    };
    let line = control(cx, net, &[input, *output]);
    (!line.held && line.loose.is_empty()).then(|| deciding.clone())
}

/// An output that is random from power-up on and surely drives its line, with what has its output enable on
fn random_output(cx: &Ctx, pin: PinId, high: bool) -> Option<Deciding> {
    if !cx.fitted(cx.board().pin(pin).part) {
        return None;
    }
    let (_, source) = pin_data(cx, pin, |data| data.random_at_power_up == Some(true))?;
    let enable = enable_of(cx, pin)?;
    let (level, mut ports) = enable_level(cx, enable)?;
    ports.insert(pin, Fact::new(Start::Random(high), source));
    (level == on_level(cx, enable)?).then_some(ports)
}

/// The ports that leave each chip select of a part active in the default state; `None` when one is not surely active
fn selecting(cx: &Ctx, part: PartId) -> Option<Deciding> {
    let is_select = |u: PinUse| matches!(u, PinUse::ChipSelect { .. });
    let mut out = Deciding::new();
    for pin in cx.pins().of_part(cx.view(), part, is_select) {
        let Some(PinUse::ChipSelect { active_low }) = cx.pins().what(pin) else {
            return None;
        };
        out = together([&out, &at_level(cx, pin, !active_low)?])?;
    }
    Some(out)
}

/// The output enable of an output: the only one of the part, or that of its channel where the channels of all outputs
/// and enables have the same numbers (`1OE` for `1Y`)
fn enable_of(cx: &Ctx, output: PinId) -> Option<PinId> {
    let b = cx.board();
    let part = b.pin(output).part;
    let is_enable = |u: PinUse| matches!(u, PinUse::OutputEnable { .. });
    let enables: Vec<PinId> = cx.pins().of_part(cx.view(), part, is_enable).collect();
    if let [one] = enables[..] {
        return Some(one);
    }
    let channel = |pin: PinId| b.pin(pin).name.chars().find(char::is_ascii_digit);
    let pins = b.part(part).pins.iter().copied();
    let outputs: BTreeSet<Option<char>> = pins
        .filter(|pin| is_output(cx, *pin))
        .map(channel)
        .collect();
    let numbers: BTreeSet<Option<char>> = enables.iter().copied().map(channel).collect();
    if outputs != numbers || numbers.len() != enables.len() {
        return None;
    }
    let own = channel(output)?;
    enables.into_iter().find(|pin| channel(*pin) == Some(own))
}

/// The level of an output enable or chip select in the default state, `true` for high, with the ports that leave it
/// there
fn enable_level(cx: &Ctx, enable: PinId) -> Option<(bool, Deciding)> {
    let net = cx.board().pin(enable).net?;
    if cx.power().is_ground(net) {
        return Some((false, Deciding::new()));
    }
    if cx.power().is_rail(net) {
        return Some((true, Deciding::new()));
    }
    let line = control(cx, net, &[enable]);
    if line.held {
        return None;
    }
    let ports: Deciding = line
        .loose
        .iter()
        .map(|pin| Some((*pin, ports(cx).default_state(*pin)?.map(Start::Port))))
        .collect::<Option<_>>()?;
    let inner = cx.pins().get(enable).and_then(|p| p.pull.as_ref());
    let inner = inner.map(|pull| pull.value.side == PullSide::Up);
    let up = line.up.then_some(true);
    let down = line.down.then_some(false);
    let pulls: BTreeSet<bool> = [up, down, inner].into_iter().flatten().collect();
    let states = ports.values().filter_map(|start| match start.value {
        Start::Port(state) => Some(state),
        Start::Random(_) => None,
    });
    let level = line_level(states, Some(pulls))?;
    Some((level, ports))
}

/// The finding on lines that several outputs drive
fn opposed(
    cx: &Ctx,
    meta: &'static CheckMeta,
    (nets, on): (&[NetId], &[Output]),
    enables: &BTreeSet<PinId>,
    deciding: &Deciding,
) -> Finding {
    let b = cx.board();
    let names: Vec<&str> = nets.iter().map(|net| b.net(*net).name.as_str()).collect();
    let levels: Vec<String> = enables
        .iter()
        .filter_map(|pin| {
            let high = on_level(cx, *pin)?;
            Some(format!("{} {}", pin_list(cx, &[*pin]), level_name(high)))
        })
        .collect();
    let outputs: Vec<PinId> = on.iter().map(|o| o.pin).collect();
    let f = cx
        .finding(meta)
        .nets(nets.iter().copied())
        .pins(enables.iter().copied())
        .related_pins(outputs.iter().copied())
        .related_pins(deciding.keys().copied())
        .message(format!(
            "{}: before firmware runs, {}, {} {}: {} may drive against each other",
            and_list(&names),
            ports_text(cx, deciding),
            leaves(deciding),
            and_list(&levels),
            pin_list(cx, &outputs),
        ))
        .fix("pulls that leave at most one of the output enables on while nothing drives them");
    let f = on.iter().filter(|o| o.ports.is_empty()).fold(f, |f, o| {
        let source = Provenance::Derived {
            rule: "tied or pulled there, with no port on the line".to_owned(),
        };
        f.fact(b.pin_name(o.enable), "on", source)
    });
    with_states(cx, f, deciding).build()
}
