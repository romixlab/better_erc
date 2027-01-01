//! `CONN-11` Connector pin current rating below the current on that pin

use super::conn_12_rating::{ContactRating, contact_rating};
use super::conn_18_rows::own_pinout;
use super::contacts;
use crate::component::{SAME_REL, fitted_sorted};
use crate::losses::assumed;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::and_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::connector::is_shell_pin;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Conn11;

static META: CheckMeta = CheckMeta {
    id: "CONN-11",
    category: "CONN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_share",
        default: 0.7,
        unit: "",
        doc: "the part of its rating that a contact may carry with no margin missing",
        choices: &[],
    }],
};

impl Check for Conn11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted connector with a contact rating in the project file or the part data: the stated current of each of
    /// its nets whose whole current goes through it, shared by the contacts on that net, against the rating. The
    /// current of the supplies it brings in comes back through its ground contacts. A contact above `max_share` of the
    /// rating is a suggestion, except for a supply or ground on a connector with spare contacts, which is `CONN-6`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        fitted_sorted(cx)
            .into_iter()
            .filter(|p| is_connector(cx, *p))
            .filter_map(|p| judge(cx, p, contact_rating(cx, p)?))
            .collect()
    }
}

fn is_connector(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    class.is_connector() || class == PartClass::Mated
}

/// A net through a connector with its whole current
pub(super) struct Load {
    pub net: NetId,
    pub amperes: f64,
    pub contacts: usize,
    pub source: Provenance,
    /// The supplies whose return a ground carries
    pub supplies: Vec<NetId>,
}

impl Load {
    /// The current of one contact, amperes
    pub(super) fn share(&self) -> f64 {
        self.amperes / self.contacts as f64
    }
}

fn judge(cx: &Ctx, part: PartId, rating: ContactRating) -> Option<Finding> {
    let rated = rating.amperes;
    let b = cx.board();
    let max_share = cx.param(&META, "max_share");
    let (mut over, rest): (Vec<Load>, Vec<Load>) = loads(cx, part)
        .into_iter()
        .partition(|l| l.share() > rated * (1.0 + SAME_REL));
    let is_over = !over.is_empty();
    if !is_over {
        let spare = own_pinout(cx, part) && has_spare(cx, part);
        let high = |l: &Load| {
            l.share() > rated * max_share * (1.0 + SAME_REL)
                && !(spare && cx.power().is_power_net(l.net))
        };
        over = rest.into_iter().filter(high).collect();
    }
    if over.is_empty() {
        return None;
    }
    let reference = &b.part(part).designator;
    let amperes = |v: f64| format_si(format!("{v:.2e}").parse().unwrap_or(v), Unit::Ampere);
    let list: Vec<String> = over
        .iter()
        .map(|l| {
            let on = if l.contacts == 1 {
                "its one contact".to_owned()
            } else {
                format!("each of its {} contacts", l.contacts)
            };
            format!("{} puts {} on {on}", b.net(l.net).name, amperes(l.share()))
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets(over.iter().map(|l| l.net))
        .related_nets(over.iter().flat_map(|l| l.supplies.iter().copied()))
        .message(format!(
            "{reference} is rated {} per contact: {}{}",
            amperes(rated),
            and_list(&list),
            if is_over {
                ""
            } else {
                ", which leaves little margin for a warm box and worn contacts"
            }
        ))
        .fact(
            format!("{reference} contact rating"),
            amperes(rated),
            rating.source,
        )
        .input(format!("{reference}.contact_current"), rated);
    for load in over {
        let name = &b.net(load.net).name;
        f = f
            .fact(
                format!("{name} current"),
                amperes(load.amperes),
                load.source,
            )
            .input(format!("{name} current"), load.amperes)
            .input(format!("{name} contacts"), load.contacts);
    }
    if !is_over {
        f = f.severity(Severity::Suggestion).fact(
            "share without a finding",
            max_share,
            assumed(cx, &META, "max_share"),
        );
    }
    Some(
        f.fix(
            "more contacts in parallel, a connector with higher-rated contacts, or a power connector of its own",
        )
        .build(),
    )
}

/// Whether a connector has a contact that is not connected
fn has_spare(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let mut pins = b.part(part).pins.iter();
    pins.any(|p| !is_shell_pin(b.pin(*p)) && connected(cx, *p).is_none())
}

/// The nets of a connector with a known current, the ground last
pub(super) fn loads(cx: &Ctx, part: PartId) -> Vec<Load> {
    let b = cx.board();
    let mut contacts_on: BTreeMap<NetId, usize> = BTreeMap::new();
    for (_, net) in contacts(cx, part) {
        *contacts_on.entry(net).or_default() += 1;
    }
    let (grounds, nets): (Vec<_>, Vec<_>) = contacts_on
        .into_iter()
        .partition(|(n, _)| cx.power().is_ground(*n));
    let mut out = Vec::new();
    let mut brought: Vec<(NetId, f64)> = Vec::new();
    for (net, contacts) in nets {
        let Some(amperes) = cx.project_net(net).and_then(|facts| facts.current) else {
            continue;
        };
        let brought_in = brings_in(cx, part, net);
        if !brought_in && !only_two_ends(cx, part, net) {
            continue;
        }
        if brought_in {
            brought.push((net, amperes));
        }
        out.push(Load {
            net,
            amperes,
            contacts,
            source: Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("nets.{}.current", toml_key(&b.net(net).name)),
            },
            supplies: Vec::new(),
        });
    }
    if let ([(ground, contacts)], Some((supplies, amperes))) = (&grounds[..], returned(cx, brought))
    {
        let names: Vec<&str> = supplies.iter().map(|s| b.net(*s).name.as_str()).collect();
        out.push(Load {
            net: *ground,
            amperes,
            contacts: *contacts,
            source: Provenance::Derived {
                rule: format!(
                    "the current of {} comes back through the connector's ground",
                    and_list(&names)
                ),
            },
            supplies,
        });
    }
    out
}

/// Whether a link passes the current of a supply on
fn passes(link: &Link) -> bool {
    link.kind != LinkKind::Resistor || link.ohms.is_some_and(|o| o <= MAX_FEED_OHMS)
}

/// Whether a link joins two supplies into one, so that both carry current at once
fn joins(link: &Link) -> bool {
    passes(link)
        && !matches!(
            link.kind,
            LinkKind::Diode | LinkKind::Transistor | LinkKind::Switch
        )
}

fn total(supplies: &[(NetId, f64)]) -> f64 {
    supplies.iter().map(|(_, amperes)| amperes).sum()
}

/// The supplies without those that stand in for another: of supplies that meet behind diodes, transistors or
/// switches, one feeds the load at a time, and the one with the largest current counts
fn at_once(cx: &Ctx, mut supplies: Vec<(NetId, f64)>) -> Vec<(NetId, f64)> {
    let mut out = Vec::new();
    while let Some((first, _)) = supplies.first().copied() {
        let met = cx.feeds().region([first], &passes);
        let (mut meeting, apart): (Vec<_>, Vec<_>) =
            supplies.into_iter().partition(|(n, _)| met.contains_key(n));
        supplies = apart;
        let mut largest: Vec<(NetId, f64)> = Vec::new();
        while let Some((one, _)) = meeting.first().copied() {
            let joined = cx.feeds().region([one], &joins);
            let (together, others): (Vec<_>, Vec<_>) = meeting
                .into_iter()
                .partition(|(n, _)| joined.contains_key(n));
            meeting = others;
            if largest.is_empty() || total(&together) > total(&largest) {
                largest = together;
            }
        }
        out.extend(largest);
    }
    out
}

/// The supplies whose currents add up in the ground a connector brings them in with, and the sum. The current of a
/// negative supply goes the other way in that ground, so the larger of the two sums counts: the loads of the other
/// polarity may be off.
fn returned(cx: &Ctx, brought: Vec<(NetId, f64)>) -> Option<(Vec<NetId>, f64)> {
    let (negative, positive): (Vec<_>, Vec<_>) = brought.into_iter().partition(|(net, _)| {
        cx.power_tree()
            .voltage(*net)
            .is_some_and(|volts| volts.value.0.nominal < 0.0)
    });
    [negative, positive]
        .into_iter()
        .filter(|supplies| !supplies.is_empty())
        .map(|supplies| {
            let supplies = at_once(cx, supplies);
            let amperes = total(&supplies);
            (supplies.into_iter().map(|(net, _)| net).collect(), amperes)
        })
        .max_by(|(_, a): &(Vec<NetId>, f64), (_, b)| a.total_cmp(b))
}

/// Whether the net is a rail that the connector alone brings power onto: no other source on it, or behind a part that
/// passes power
fn brings_in(cx: &Ctx, part: PartId, net: NetId) -> bool {
    if !cx.power().is_rail(net) || cx.power_tree().made_by(net).is_some() {
        return false;
    }
    cx.feeds()
        .region([net], &passes)
        .into_keys()
        .flat_map(|n| cx.feeds().sources_on(n))
        .all(|s| s.part == part)
}

/// Whether one part besides the connector takes or gives the net's current, so that all of it goes through both.
/// Capacitors, test points, clamps and resistors too large to feed anything do not count; another connector may
/// share the current. A mated connector passes it on to the other board, whose parts are on the same net.
fn only_two_ends(cx: &Ctx, part: PartId, net: NetId) -> bool {
    let b = cx.board();
    if cx.classes().get(part) == PartClass::Mated {
        return false;
    }
    let ends: BTreeSet<PartId> = net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|p| *p != part && cx.fitted(*p) && !bystander(cx, *p, net))
        .collect();
    ends.len() == 1 && !ends.iter().any(|p| is_connector(cx, *p))
}

/// Whether a part takes no steady current worth counting from the net
fn bystander(cx: &Ctx, part: PartId, net: NetId) -> bool {
    let class = cx.classes().get(part);
    if class.is_capacitor() || class == PartClass::TestPoint {
        return true;
    }
    let mut edges = cx
        .conduction()
        .edges_at(net)
        .filter(|e| e.part == part)
        .peekable();
    edges.peek().is_some()
        && edges.all(|e| match e.element {
            Element::Zener | Element::Clamp | Element::Capacitor(_) => true,
            Element::Resistor(ohms) => ohms.is_some_and(|o| o > MAX_FEED_OHMS),
            // A flyback or ESD diode, reverse biased or into a rail
            Element::Diode => cx.power().is_power_net(e.far(net)),
            _ => false,
        })
}

inventory::submit!(Registered(&Conn11));

#[cfg(test)]
mod tests {
    #[test]
    fn contacts_above_their_rating() {
        // J1 2 A in and back over one contact each at 1 A; J3 1.5 A from a motor driver over one contact; J6 two
        // supplies of 600 mA that come back over one ground contact. Right or not judged: J2 (2 A over two contacts
        // each), J4 (the regulator's 2 A also feed U4), J5 (no rating), J7 (as J6, with two ground contacts),
        // J8 (as J6, with the two supplies behind diodes into one regulator)
        let found = crate::testing::fingerprints(&super::Conn11, "conn-11_contact_current");
        assert_eq!(
            found,
            [
                "CONN-11:net +12V_A|net GND|part J1",
                "CONN-11:net /MOT_A|part J3",
                "CONN-11:net GND|part J6",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_rating_from_the_part_data() {
        // J3 (XT30PW-M, 15 A) brings in 20 A
        let found = crate::testing::fingerprints(&super::Conn11, "conn-6_rated_types");
        assert_eq!(found, ["CONN-11:net +24V_C|net GND|part J3"], "{found:?}");
    }

    #[test]
    fn contacts_close_to_their_rating() {
        // J1 800 mA in and back over one contact each at 1 A. Right: J2 600 mA, J3 (two spare contacts: CONN-6)
        let sheet = "conn-11_contact_margin";
        let report = crate::testing::report_with(
            &super::Conn11,
            sheet,
            &crate::testing::with_project(sheet),
        );
        let found: Vec<_> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint.as_str(), f.severity))
            .collect();
        assert_eq!(
            found,
            [(
                "CONN-11:net +12V_A|net GND|part J1",
                crate::meta::Severity::Suggestion
            )]
        );
    }
}
