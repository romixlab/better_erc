//! Mated pins of linked boards (NET-13): what each side of a link carries, and the pairs whose roles clash
//! (CONN-13, CONN-14). Each side is read on its own board, before the link joins the two nets into one.

use crate::Ctx;
use crate::usb::connected;
use erc_model::{BoardId, BoardLink, LinkMap, PinId};

/// Clashing pairs a message lists before it counts the rest
const LISTED_MAX: usize = 6;

/// Rails whose voltages differ by more than this share of the higher one are different supplies
const VOLTAGE_TOLERANCE: f64 = 0.05;

/// What a mated pin carries on its own board
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Role {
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

    /// What a pin carries; `None` for a pin connected to nothing else on its board, or a net that only passes
    /// between connectors (a fixture's wire from one link to another): it carries what the far ends do
    fn role(&self, b: BoardId, pin: PinId) -> Option<Role> {
        let cx = self.cx(b);
        let net = connected(cx, pin)?;
        let power = cx.power();
        if power.is_ground(net) {
            return Some(Role::Ground);
        }
        if power.is_rail(net) {
            return Some(Role::Rail(power.volts(net)));
        }
        let board = cx.board();
        let classes = cx.classes();
        let through = board
            .net(net)
            .pins
            .iter()
            .map(|p| board.pin(*p).part)
            .filter(|p| board.is_component(*p))
            .all(|p| classes.get(p).is_connector());
        (!through).then_some(Role::Signal)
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

    /// A link's end as a message names it: the host's part (`J1`), the linked board's (`sensor:J1`)
    pub(crate) fn end(&self, (b, p): (BoardId, erc_model::PartId)) -> String {
        let board = self.cx(b).board();
        let d = &board.part(p).designator;
        if b.index() == 0 {
            d.clone()
        } else {
            format!("{}:{d}", board.name)
        }
    }
}

/// A mated pair whose roles clash, the host's pin first
#[derive(Clone, Debug)]
pub(crate) struct Clash {
    pub host: PinId,
    pub far: PinId,
}

/// What the pins of a link meet in one pairing
pub(crate) struct Mating {
    pub pairs: usize,
    pub clashes: Vec<Clash>,
    /// Pairs on the same supply or ground on both sides
    pub agreeing: usize,
}

/// The pairs of `link` mated in `orientation`, with those whose roles clash
pub(crate) fn mating(boards: &Boards, link: &BoardLink, orientation: usize) -> Mating {
    let design = boards.cxs[0].design;
    let pairs = link.pairs_in(design, orientation);
    let mut out = Mating {
        pairs: pairs.len(),
        clashes: Vec::new(),
        agreeing: 0,
    };
    for (pa, pb) in pairs {
        let (Some(ra), Some(rb)) = (boards.role(link.a.0, pa), boards.role(link.b.0, pb)) else {
            continue;
        };
        if ra.clashes(rb) {
            out.clashes.push(Clash { host: pa, far: pb });
        } else if ra.agrees(rb) {
            out.agreeing += 1;
        }
    }
    out
}

/// The clashing pairs as a message lists them: `pin 1 GND meets sensor/+3V3 on pin 4`
pub(crate) fn describe(boards: &Boards, link: &BoardLink, clashes: &[Clash]) -> String {
    let (a, b) = (boards.cx(link.a.0).board(), boards.cx(link.b.0).board());
    let mut parts: Vec<String> = clashes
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
    if clashes.len() > LISTED_MAX {
        parts.push(format!("{} more", clashes.len() - LISTED_MAX));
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

/// The first alternative pairing under which no pins clash and some supply or ground meets its own kind
pub(crate) fn better(boards: &Boards, link: &BoardLink) -> Option<Alternative> {
    alternatives(boards, link).into_iter().find(|alt| {
        let turned = BoardLink {
            map: alt.map.clone(),
            ..link.clone()
        };
        let m = mating(boards, &turned, 0);
        m.clashes.is_empty() && m.agreeing > 0
    })
}
