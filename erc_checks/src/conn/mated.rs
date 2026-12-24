//! Mated pins of linked boards (NET-13): what each side of a link carries, and the pairs that meet wrongly
//! (CONN-13, CONN-14, CONN-21). Each side is read on its own board, before the link joins the two nets into one.

use crate::finding::part_ref;
use crate::internals::PartSettings;
use crate::meta::CheckMeta;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::names::{self, Interface};
use erc_model::{BoardId, BoardLink, LinkMap, NetKind, PinId};
use serde::{Deserialize, Serialize};

/// Pairs a message lists before it counts the rest
const LISTED_MAX: usize = 6;

/// Rails whose voltages differ by more than this share of the higher one are different supplies
const VOLTAGE_TOLERANCE: f64 = 0.05;

/// What a net is to a pin that mates
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Ground,
    /// A rail, with its voltage where known
    Rail(Option<f64>),
    /// A net that is no rail or ground
    Signal,
}

impl Role {
    /// Whether two mated pins' roles cannot both be right: a supply on ground, two supplies of different voltages,
    /// a supply on a signal. A signal on ground is not a clash: a strap or a detect pin does that.
    fn clashes(self, other: Role) -> bool {
        match (self, other) {
            (Role::Ground, Role::Rail(_)) | (Role::Rail(_), Role::Ground) => true,
            (Role::Rail(Some(a)), Role::Rail(Some(b))) => {
                (a - b).abs() > VOLTAGE_TOLERANCE * a.abs().max(b.abs())
            }
            (Role::Rail(_), Role::Signal) | (Role::Signal, Role::Rail(_)) => true,
            _ => false,
        }
    }

    /// Whether two mated pins carry the same supply or ground
    fn agrees(self, other: Role) -> bool {
        match (self, other) {
            (Role::Ground, Role::Ground) => true,
            (Role::Rail(_), Role::Rail(_)) => !self.clashes(other),
            _ => false,
        }
    }
}

/// What a connector pin carries on its own board, before a link joins its net to another board's
#[derive(Clone, Debug, PartialEq)]
pub struct Carried {
    role: Role,
    /// The name a label gives a signal's net, normalised
    name: Option<String>,
    /// The one interface signal that name states
    signal: Option<names::Signal>,
}

impl Carried {
    /// What `pin` carries; `None` for a pin connected to nothing else on its board, or a net that only passes
    /// between connectors (a fixture's wire from one link to another): it carries what the far ends do
    pub fn of(cx: &Ctx, pin: PinId) -> Option<Self> {
        let net = connected(cx, pin)?;
        let power = cx.power();
        let supply = |role| Self {
            role,
            name: None,
            signal: None,
        };
        if power.is_ground(net) {
            return Some(supply(Role::Ground));
        }
        if power.is_rail(net) {
            return Some(supply(Role::Rail(power.volts(net))));
        }
        let board = cx.board();
        let classes = cx.classes();
        let of = board.net(net);
        let through = of
            .pins
            .iter()
            .map(|p| board.pin(*p).part)
            .filter(|p| board.is_component(*p))
            .all(|p| classes.get(p).is_connector());
        if through {
            return None;
        }
        Some(match of.kind {
            NetKind::Named => Self::named(&of.name),
            _ => supply(Role::Signal),
        })
    }

    /// A signal on a net that a label names
    fn named(net: &str) -> Self {
        Self {
            role: Role::Signal,
            name: Some(names::normalised(net)),
            signal: match names::name_signals(net).as_slice() {
                [one] => Some(*one),
                _ => None,
            },
        }
    }

    /// Whether it is a ground, a rail or a signal
    pub fn role(&self) -> Role {
        self.role
    }

    /// The interface signal its net's name states (`I2C1_SCL`: SCL); `None` when it states none or several
    pub fn signal(&self) -> Option<names::Signal> {
        self.signal
    }

    /// Whether both names state a signal of one interface, and not the same. A UART's TX meets RX rightly, and names
    /// do not tell from whose side they are given: SER-1 judges those by their pins.
    fn is_other_signal(&self, other: &Self) -> bool {
        let (Some(a), Some(b)) = (self.signal, other.signal) else {
            return false;
        };
        a.interface() == b.interface()
            && a.interface() != Interface::Uart
            && !a.fits(b)
            && !b.fits(a)
    }

    /// Whether both are the same signal by their nets' names
    fn is_same_signal(&self, other: &Self) -> bool {
        (self.name.is_some() && self.name == other.name)
            || (self.signal.is_some() && self.signal == other.signal)
    }
}

/// How two pins that meet go together
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meeting {
    /// Nothing speaks against it
    Fits,
    /// Two different signals of one interface (SDA and SCL), or a signal on ground whose own pin on the other
    /// connector is another one (CONN-21)
    Signals,
    /// A supply on ground, on a signal or on another voltage (CONN-13, CONN-14)
    Supply,
    /// What one of them carries is not known
    Unknown,
}

/// The two pins of a pair, each with what it carries where that is known
pub type MatedPair<'a> = (Option<&'a Carried>, Option<&'a Carried>);

/// How the pins of each pair go together; `pairs` are all that meet in one way to plug two connectors
pub fn meetings(pairs: &[MatedPair<'_>]) -> Vec<Meeting> {
    let turned: Vec<MatedPair<'_>> = pairs.iter().map(|(a, b)| (*b, *a)).collect();
    let judge = |(a, b): &MatedPair<'_>| {
        let (Some(a), Some(b)) = (*a, *b) else {
            return Meeting::Unknown;
        };
        if a.role.clashes(b.role) {
            Meeting::Supply
        } else if a.is_other_signal(b) || is_astray(a, b, pairs) || is_astray(b, a, &turned) {
            Meeting::Signals
        } else {
            Meeting::Fits
        }
    };
    pairs.iter().map(judge).collect()
}

/// Whether `signal`, on the first side of `pairs`, meets ground while the other side has that signal on another pin
/// and no pin of it meets a signal. Without such a pin it may be a strap, a detect or an enable, right on ground.
fn is_astray(signal: &Carried, other: &Carried, pairs: &[MatedPair<'_>]) -> bool {
    let is_same = |c: &Carried| c.is_same_signal(signal);
    let lands = |(own, far): &MatedPair<'_>| {
        own.is_some_and(is_same) && far.is_some_and(|f| f.role == Role::Signal)
    };
    signal.role == Role::Signal
        && other.role == Role::Ground
        && pairs.iter().any(|(_, far)| far.is_some_and(is_same))
        && !pairs.iter().any(lands)
}

/// Every board of a linked design, each through its own context
pub(crate) struct Boards<'a> {
    cxs: Vec<Ctx<'a>>,
}

impl<'a> Boards<'a> {
    pub(crate) fn new(cx: &Ctx<'a>) -> Boards<'a> {
        let cxs = (0..cx.design.boards.len())
            .map(|i| cx.on_board(BoardId::from_index(i)))
            .collect();
        Boards { cxs }
    }

    fn cx(&self, b: BoardId) -> &Ctx<'a> {
        &self.cxs[b.index()]
    }

    /// A pin's net as the flattened system names it (`+3V3`, `sensor/+3V3`)
    fn net_name(&self, b: BoardId, pin: PinId) -> String {
        let board = self.cx(b).board();
        let name = board
            .pin(pin)
            .net
            .map_or("no net", |n| board.net(n).name.as_str());
        erc_model::system::net_name(&board.name, b.index() == 0, name)
    }

    /// A link's end as the flattened system names it: the host's part (`J1`), the linked board's (`sensor/J1`)
    pub(crate) fn end(&self, (b, p): (BoardId, erc_model::PartId)) -> String {
        crate::link::name_of(self.cx(b).design, (b, p))
    }

    /// The `[parts.REF]` table of the near connector of `link`, the one that names the other
    pub(crate) fn settings(&self, link: &BoardLink) -> Option<&'a PartSettings> {
        let cx = self.cx(link.a.0);
        crate::link::settings(cx.design, cx.config(), link.a)
    }

    /// A finding on the near connector of `link`, the far one related
    pub(crate) fn finding(
        &self,
        meta: &'static CheckMeta,
        link: &BoardLink,
        message: String,
        fix: String,
    ) -> Finding {
        let cx = self.cx(link.a.0);
        let near = cx.finding(meta).linked_part(link.a.1);
        let mut finding = near.message(message).fix(fix).build();
        finding.related.push(part_ref(cx.design, link.b));
        finding
    }
}

/// Two mated pins, the host's first
#[derive(Clone, Debug)]
pub(crate) struct Pair {
    pub host: PinId,
    pub far: PinId,
}

/// What the pins of a link meet in one pairing
pub(crate) struct Mating {
    pub pairs: usize,
    /// Those with a supply on what it must not meet
    pub clashes: Vec<Pair>,
    /// Those with a signal on another, or on ground beside its own pin
    pub crossed: Vec<Pair>,
    /// Pairs on the same supply or ground on both sides
    pub agreeing: usize,
}

/// The pairs of `link` mated in `orientation`, with those that meet wrongly
pub(crate) fn mating(boards: &Boards, link: &BoardLink, orientation: usize) -> Mating {
    let design = boards.cxs[0].design;
    let pairs = link.pairs_in(design, orientation);
    let carried: Vec<(Option<Carried>, Option<Carried>)> = pairs
        .iter()
        .map(|(a, b)| {
            let host = Carried::of(boards.cx(link.a.0), *a);
            (host, Carried::of(boards.cx(link.b.0), *b))
        })
        .collect();
    let read: Vec<MatedPair<'_>> = carried
        .iter()
        .map(|(a, b)| (a.as_ref(), b.as_ref()))
        .collect();
    let mut out = Mating {
        pairs: pairs.len(),
        clashes: Vec::new(),
        crossed: Vec::new(),
        agreeing: 0,
    };
    for (((host, far), meeting), (a, b)) in pairs.into_iter().zip(meetings(&read)).zip(&read) {
        match meeting {
            Meeting::Supply => out.clashes.push(Pair { host, far }),
            Meeting::Signals => out.crossed.push(Pair { host, far }),
            Meeting::Fits => {
                let agrees = a.zip(*b).is_some_and(|(a, b)| a.role.agrees(b.role));
                out.agreeing += usize::from(agrees);
            }
            Meeting::Unknown => {}
        }
    }
    out
}

/// The pairs as a message lists them: `pin 1 GND meets sensor/+3V3 on pin 4`
pub(crate) fn describe(boards: &Boards, link: &BoardLink, pairs: &[Pair]) -> String {
    let (a, b) = (boards.cx(link.a.0).board(), boards.cx(link.b.0).board());
    let mut parts: Vec<String> = pairs
        .iter()
        .take(LISTED_MAX)
        .map(|c| {
            format!(
                "pin {} {} meets {} on pin {}",
                a.pin(c.host).number,
                boards.net_name(link.a.0, c.host),
                boards.net_name(link.b.0, c.far),
                b.pin(c.far).number
            )
        })
        .collect();
    if pairs.len() > LISTED_MAX {
        parts.push(format!("{} more", pairs.len() - LISTED_MAX));
    }
    parts.join(", ")
}

/// Another way the two connectors' pins could pair, for a message that says which one has no clash
pub(crate) struct Alternative {
    pub map: LinkMap,
    /// How a message names it
    pub name: &'static str,
    /// The `map` setting that pairs the pins this way, where one does
    pub setting: Option<&'static str>,
}

/// The pairings a pinout drawn from the wrong side gives: by number, reversed, and for a two-row connector numbered
/// along its rows (1 and 2 side by side), the rows swapped and the columns reversed
pub(crate) fn alternatives(boards: &Boards, link: &BoardLink) -> Vec<Alternative> {
    let a = boards.cx(link.a.0).board();
    let mut numbers: Vec<u32> = a
        .part(link.a.1)
        .pins
        .iter()
        .filter_map(|p| a.pin(*p).number.parse().ok())
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    let mut out = vec![
        Alternative {
            map: LinkMap::ByNumber,
            name: "pin n on pin n",
            setting: Some("map = \"by-number\""),
        },
        Alternative {
            map: LinkMap::Reversed,
            name: "the pin order reversed",
            setting: Some("map = \"reversed\""),
        },
    ];
    let count = numbers.last().copied().unwrap_or(0);
    if count >= 4 && count % 2 == 0 {
        let table = |f: &dyn Fn(u32) -> u32| {
            LinkMap::Table(
                numbers
                    .iter()
                    .filter(|n| (1..=count).contains(*n))
                    .map(|n| (n.to_string(), f(*n).to_string()))
                    .collect(),
            )
        };
        out.push(Alternative {
            map: table(&|n| if n % 2 == 1 { n + 1 } else { n - 1 }),
            name: "the rows swapped (pin 1 on pin 2)",
            setting: None,
        });
        out.push(Alternative {
            map: table(&|n| if n % 2 == 1 { count - n } else { count + 2 - n }),
            name: "the columns reversed (pin 1 on the last odd pin)",
            setting: None,
        });
    }
    out.retain(|alt| alt.map != link.map);
    out
}

/// The first alternative pairing under which no pins meet wrongly and some supply or ground meets its own kind
pub(crate) fn better(boards: &Boards, link: &BoardLink) -> Option<Alternative> {
    alternatives(boards, link).into_iter().find(|alt| {
        let turned = BoardLink {
            map: alt.map.clone(),
            ..link.clone()
        };
        let m = mating(boards, &turned, 0);
        m.clashes.is_empty() && m.crossed.is_empty() && m.agreeing > 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply(role: Role) -> Carried {
        Carried {
            role,
            name: None,
            signal: None,
        }
    }

    fn judged(pairs: &[(&Carried, &Carried)]) -> Vec<Meeting> {
        let pairs: Vec<MatedPair<'_>> = pairs.iter().map(|(a, b)| (Some(*a), Some(*b))).collect();
        meetings(&pairs)
    }

    #[test]
    fn supplies_that_clash() {
        let rail = |volts| supply(Role::Rail(volts));
        let ground = || supply(Role::Ground);
        let signal = || supply(Role::Signal);
        let cases = [
            (rail(Some(3.3)), ground(), Meeting::Supply),
            (rail(None), signal(), Meeting::Supply),
            (rail(Some(3.3)), rail(Some(5.0)), Meeting::Supply),
            (rail(Some(3.3)), rail(Some(3.2)), Meeting::Fits),
            (rail(Some(3.3)), rail(None), Meeting::Fits),
            (ground(), signal(), Meeting::Fits),
        ];
        for (a, b, meeting) in &cases {
            assert_eq!(judged(&[(a, b)]), [*meeting], "{a:?} {b:?}");
            assert_eq!(judged(&[(b, a)]), [*meeting], "{b:?} {a:?}");
        }
        assert_eq!(meetings(&[(Some(&ground()), None)]), [Meeting::Unknown]);
    }

    #[test]
    fn signals_of_one_interface_that_differ() {
        let cases = [
            ("/SDA", "I2C1_SCL", Meeting::Signals),
            ("USB_D+", "USB_D-", Meeting::Signals),
            ("SPI_MOSI", "SPI_MISO", Meeting::Signals),
            ("CAN_H", "CANL", Meeting::Signals),
            ("/SDA", "SENSOR_SDA", Meeting::Fits),
            // Data named from the part's own side
            ("SPI_MOSI", "SDI", Meeting::Fits),
            // Whose TX a name means is not known
            ("TX", "TX", Meeting::Fits),
            ("TX", "RX", Meeting::Fits),
            // Pins with two uses, and names of no interface
            ("SDA", "SPI_SCK", Meeting::Fits),
            ("SDA_SCL", "SCL", Meeting::Fits),
            ("INT", "RESET", Meeting::Fits),
        ];
        for (a, b, meeting) in cases {
            let (a, b) = (Carried::named(a), Carried::named(b));
            assert_eq!(judged(&[(&a, &b)]), [meeting], "{a:?} {b:?}");
            assert_eq!(judged(&[(&b, &a)]), [meeting], "{b:?} {a:?}");
        }
    }

    #[test]
    fn a_signal_on_ground_beside_its_own_pin() {
        let ground = supply(Role::Ground);
        let (int, detect) = (Carried::named("/INT"), Carried::named("DETECT"));
        let swapped = [(&ground, &int), (&int, &ground)];
        assert_eq!(judged(&swapped), [Meeting::Signals; 2]);
        // The other board has no such signal: a detect pin
        assert_eq!(
            judged(&[(&detect, &ground), (&int, &int)]),
            [Meeting::Fits; 2]
        );
        // It has a second pin that is right
        assert_eq!(judged(&[(&int, &ground), (&int, &int)]), [Meeting::Fits; 2]);
    }
}
