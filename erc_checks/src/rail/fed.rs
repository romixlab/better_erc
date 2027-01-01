//! Which nets a source reaches, through every part that brings power on: the links of [`erc_analysis::feed`], shunt
//! regulators, analog selectors, diode bridges, bidirectional load switches and the supplies a chip makes itself

use super::feeds_power;
use crate::Ctx;
use crate::io::net_pulls;
use crate::meta::CheckMeta;
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind, SourceKind};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The nets reached, each with the parts on the way
type Reached = BTreeMap<NetId, Vec<PartId>>;

/// The sources a rail check accepts
const SOURCES: &[SourceKind] = &[
    SourceKind::Regulator,
    SourceKind::LoadSwitch,
    SourceKind::PowerOut,
    SourceKind::Connector,
    SourceKind::Battery,
];

/// A way through a part that is no link of the feeds, from one net to another
struct Passage {
    part: PartId,
    from: NetId,
    to: NetId,
    /// The part's own pin counts as a source on `from`: only another part's source brings power through it
    own_source: bool,
}

/// The nets any source reaches, with the parts on the way.
///
/// - A resistor of any value into a net a zener holds to ground (a shunt regulator) feeds it.
/// - A diode whose anode sits on a rail with a voltage feeds its cathode's net, whether or not a source reaches that
///   rail (a reverse-protection or diode-OR feed): an unfed rail is its own finding, and the nets behind it are not
///   reported again. The cathode's net sits a diode drop below the rail and keeps no voltage of its own.
/// - A jumper with a common pin passes a fed net on to the common pin and from it, never from one throw to another.
/// - An analog switch passes a fed net on to the other end of a channel, never from one throw to another.
/// - A diode bridge with a fed AC input feeds both of its outputs.
/// - A bidirectional load switch passes power either way.
/// - A supply a chip makes itself feeds the net of its pin: an internal regulator's output, a charge pump's
///   reservoir. The nets of a flying capacitor carry the pump's own drive.
pub(crate) fn fed(cx: &Ctx, meta: &CheckMeta) -> Reached {
    fed_without(cx, meta, &BTreeSet::new())
}

/// What [`fed`] gives with some parts taken off the board
pub(super) fn fed_without(cx: &Ctx, meta: &CheckMeta, absent: &BTreeSet<PartId>) -> Reached {
    let feeds_power = feeds_power(cx, meta);
    let pass = |l: &Link| !absent.contains(&l.part) && feeds_power(l);
    let feeds = cx.feeds();
    let starts = feeds.sources.iter().filter(|(_, sources)| {
        sources
            .iter()
            .any(|s| !absent.contains(&s.part) && SOURCES.contains(&s.kind))
    });
    let mut fed = feeds.reach(starts.map(|(net, _)| *net), &pass);
    for (net, path) in from_rails(cx).into_iter().chain(made_inside(cx)) {
        grow(cx, &pass, &mut fed, net, &path);
    }
    let mut passages = selectors(cx);
    passages.extend(bridges(cx).iter().flat_map(Bridge::passages));
    passages.extend(two_way_switches(cx));
    passages.extend(jumpers(cx));
    passages.retain(|p| !absent.contains(&p.part));
    let ground = |net: NetId| cx.power().is_ground(net);
    passages.retain(|p| !ground(p.from) && !ground(p.to));
    loop {
        let mut next: Vec<(NetId, Vec<PartId>)> = shunted(cx, &fed);
        for p in &passages {
            let Some(path) = fed.get(&p.from) else {
                continue;
            };
            if fed.contains_key(&p.to)
                || path.contains(&p.part)
                || (p.own_source && !fed_by_another(cx, &pass, p))
            {
                continue;
            }
            next.push((p.to, path.iter().copied().chain([p.part]).collect()));
        }
        next.extend(pumped(cx, &fed));
        if next.is_empty() {
            return fed;
        }
        for (net, path) in next {
            grow(cx, &pass, &mut fed, net, &path);
        }
    }
}

/// Adds `net`, reached by `path`, and what the links carry on from it
fn grow(cx: &Ctx, pass: &dyn Fn(&Link) -> bool, fed: &mut Reached, net: NetId, path: &[PartId]) {
    for (n, rest) in cx.feeds().reach([net], pass) {
        fed.entry(n)
            .or_insert_with(|| path.iter().copied().chain(rest).collect());
    }
}

/// The cathode nets of diodes from a rail with a voltage
fn from_rails(cx: &Ctx) -> Vec<(NetId, Vec<PartId>)> {
    let power = cx.power();
    cx.feeds()
        .links
        .iter()
        .filter(|l| l.kind == LinkKind::Diode && power.is_rail(l.a) && power.volts(l.a).is_some())
        .filter_map(|l| Some((l.other(l.a)?, vec![l.part])))
        .collect()
}

/// Whether a source other than a chip's own internal supply is on a net, or behind a ferrite or a tie
pub(crate) fn fed_from_outside(cx: &Ctx, net: NetId) -> bool {
    let feeds = cx.feeds();
    let tied = |l: &Link| l.transparent() || l.kind == LinkKind::Ferrite;
    feeds
        .region([net], &tied)
        .keys()
        .flat_map(|n| feeds.sources_on(*n))
        .any(|s| cx.pins().what(s.pin) != Some(PinUse::InternalSupply))
}

/// Whether a strap turns a part's internal regulator off, so its supply has to come from outside: `REGOFF` of a
/// LAN8720A, `BYPASS_REG` of an STM32, on a rail or with a pull-up alone. An open strap leaves the regulator on.
fn regulator_off(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let tied_to_rail = |net: NetId| {
        cx.feeds()
            .region([net], &Link::transparent)
            .keys()
            .any(|n| cx.power().is_rail(*n))
    };
    b.part(part)
        .pins
        .iter()
        .map(|p| b.pin(*p))
        .filter(|p| {
            p.name
                .split('/')
                .any(|n| matches!(n, "REGOFF" | "REG_OFF" | "BYPASS_REG"))
        })
        .filter_map(|p| p.net)
        .any(|net| {
            let pulls = net_pulls(cx, net);
            tied_to_rail(net) || !pulls.up.is_empty() && pulls.down.is_empty()
        })
}

/// The nets on a supply a fitted chip makes itself, its regulator not strapped off
fn made_inside(cx: &Ctx) -> Vec<(NetId, Vec<PartId>)> {
    let b = cx.board();
    let on = cx
        .view()
        .fitted_components()
        .filter(|part| !regulator_off(cx, *part));
    let internal = on.flat_map(|part| {
        cx.pins()
            .of_part(cx.view(), part, |u| u == PinUse::InternalSupply)
            .filter_map(move |p| b.pin(p).net)
            .map(move |net| (net, vec![part]))
    });
    internal
        .filter(|(net, _)| !cx.power().is_ground(*net))
        .collect()
}

/// The nets a resistor feeds from a fed net into a zener's shunt
fn shunted(cx: &Ctx, fed: &Reached) -> Vec<(NetId, Vec<PartId>)> {
    let feeds = cx.feeds();
    feeds
        .links
        .iter()
        .filter(|l| l.kind == LinkKind::Resistor)
        .flat_map(|l| [(l.a, l.b, l.part), (l.b, l.a, l.part)])
        .filter(|(from, to, _)| {
            fed.contains_key(from) && !fed.contains_key(to) && !feeds.shunts_on(*to).is_empty()
        })
        .map(|(from, to, r)| (to, fed[&from].iter().copied().chain([r]).collect()))
        .collect()
}

/// Both ways through each channel of the analog switches; a pass-gate translator carries signals, not a supply
fn selectors(cx: &Ctx) -> Vec<Passage> {
    cx.conduction()
        .edges
        .iter()
        .filter(|e| e.element == Element::PassGate && !cx.classes().get(e.part).is_translator())
        .flat_map(|e| {
            // The output of a load switch is a source of its own, which does not feed its input
            let own_source = cx.classes().get(e.part) == PartClass::LoadSwitch;
            [(e.a, e.b), (e.b, e.a)].map(|(from, to)| Passage {
                part: e.part,
                from,
                to,
                own_source,
            })
        })
        .collect()
}

/// Both ways through each position of the jumpers, those with a common pin among them, which are no links of the feeds
fn jumpers(cx: &Ctx) -> Vec<Passage> {
    cx.conduction()
        .edges
        .iter()
        .filter(|e| cx.classes().get(e.part) == PartClass::Jumper)
        .flat_map(|e| {
            [(e.a, e.b), (e.b, e.a)].map(|(from, to)| Passage {
                part: e.part,
                from,
                to,
                own_source: false,
            })
        })
        .collect()
}

/// A diode bridge
pub(crate) struct Bridge {
    pub part: PartId,
    /// The nets of its two AC inputs
    pub ac: BTreeSet<NetId>,
    pub plus: NetId,
    pub minus: NetId,
}

impl Bridge {
    /// Current that comes in on an AC input leaves on `+` and returns on `-`
    fn passages(&self) -> Vec<Passage> {
        self.ac
            .iter()
            .flat_map(|ac| {
                [self.plus, self.minus].map(|to| Passage {
                    part: self.part,
                    from: *ac,
                    to,
                    own_source: false,
                })
            })
            .collect()
    }
}

/// The fitted diode bridges: diodes in one part from its AC pins to its `+` pin and from its `-` pin to them
pub(crate) fn bridges(cx: &Ctx) -> Vec<Bridge> {
    let b = cx.board();
    let named = |p: PinId, name: &str| b.pin(p).name == name;
    let mut to_plus: BTreeMap<PartId, (NetId, BTreeSet<NetId>)> = BTreeMap::new();
    let mut from_minus: BTreeMap<PartId, NetId> = BTreeMap::new();
    for e in &cx.conduction().edges {
        if e.element != Element::Diode {
            continue;
        }
        if named(e.pins.1, "+") {
            to_plus
                .entry(e.part)
                .or_insert_with(|| (e.b, BTreeSet::new()))
                .1
                .insert(e.a);
        } else if named(e.pins.0, "-") {
            from_minus.insert(e.part, e.a);
        }
    }
    to_plus
        .into_iter()
        .filter_map(|(part, (plus, ac))| {
            Some(Bridge {
                part,
                ac,
                plus,
                minus: *from_minus.get(&part)?,
            })
        })
        .collect()
}

/// The net of a part's first pin of this name
fn net_of(cx: &Ctx, part: PartId, name: &str) -> Option<NetId> {
    let b = cx.board();
    let mut pins = b.part(part).pins.iter().map(|p| b.pin(*p));
    pins.find(|p| p.name == name)?.net
}

/// Both ways through the fitted load switches with a `VINT` and a `VBUS` side, which block and conduct either way
fn two_way_switches(cx: &Ctx) -> Vec<Passage> {
    cx.view()
        .fitted_components()
        .filter(|part| {
            let class = cx.classes().get(*part);
            class == PartClass::LoadSwitch || class.is_switch()
        })
        .filter_map(|part| Some((part, net_of(cx, part, "VINT")?, net_of(cx, part, "VBUS")?)))
        .flat_map(|(part, x, y)| {
            [(x, y), (y, x)].map(|(from, to)| Passage {
                part,
                from,
                to,
                own_source: true,
            })
        })
        .collect()
}

/// Whether a source on a part other than the passage's own reaches the net it starts from
fn fed_by_another(cx: &Ctx, pass: &dyn Fn(&Link) -> bool, p: &Passage) -> bool {
    let feeds = cx.feeds();
    let others = feeds.sources.iter().filter(|(_, sources)| {
        sources
            .iter()
            .any(|s| s.part != p.part && SOURCES.contains(&s.kind))
    });
    feeds
        .reach(others.map(|(net, _)| *net), pass)
        .contains_key(&p.from)
}

/// The panel supplies (`VCC`) that display controllers (a `VCOMH` pin) pump up from a fed `VBAT` with all their
/// flying capacitors fitted: the pin then needs a capacitor only (SSD1306, "charge pump regulator")
fn pumped(cx: &Ctx, fed: &Reached) -> Vec<(NetId, Vec<PartId>)> {
    cx.view()
        .fitted_components()
        .filter_map(|part| {
            let vcc = net_of(cx, part, "VCC").filter(|n| !fed.contains_key(n))?;
            let path = fed.get(&net_of(cx, part, "VBAT")?)?;
            net_of(cx, part, "VCOMH")?;
            pump_complete(cx, part).then(|| (vcc, path.iter().copied().chain([part]).collect()))
        })
        .collect()
}

/// Whether a part has pins for flying capacitors (`C1P` and `C1N`, `C2P` and `C2N`) and a fitted capacitor across
/// every pair
fn pump_complete(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let mut pairs: BTreeMap<&str, BTreeSet<Option<NetId>>> = BTreeMap::new();
    for pin in b.part(part).pins.iter().map(|p| b.pin(*p)) {
        let number = pin
            .name
            .strip_prefix('C')
            .and_then(|rest| rest.strip_suffix(['P', 'N']))
            .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if let Some(number) = number {
            pairs.entry(number).or_default().insert(pin.net);
        }
    }
    let bridged = |nets: &BTreeSet<Option<NetId>>| {
        let nets: BTreeSet<NetId> = nets.iter().copied().flatten().collect();
        nets.len() == 2
            && nets
                .iter()
                .flat_map(|net| net_pins(b, *net))
                .map(|p| b.pin(p).part)
                .any(|c| {
                    cx.fitted(c) && cx.classes().get(c).is_capacitor() && part_nets(b, c) == nets
                })
    };
    !pairs.is_empty() && pairs.values().all(bridged)
}
