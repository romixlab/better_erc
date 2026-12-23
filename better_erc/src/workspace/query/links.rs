//! The links view: which pin of one board meets which pin of the other.

use super::{Named, Selected, Selection, stated};
use crate::lookup::NetPower;
use crate::workspace::ItemRef;
use erc_analysis::names::Interface;
use erc_checks::mated::{Carried, MatedPair, Meeting, Role, meetings};
use erc_model::{BoardId, BoardLink, LinkMap, PinId, Subject, natural_cmp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The check that judges the lines of a UART by the pins on them
const UART_CHECK: &str = "SER-1";

/// Two connectors plugged into each other
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkTable {
    /// The connector on the project's board
    pub host: LinkEnd,
    /// The connector on the board linked to it
    pub far: LinkEnd,
    /// How the pins pair (`by-number`, `reversed`, `table`, `usb-c`, `unkeyed`)
    pub map: String,
    /// What states the link (`project`)
    pub from: String,
    /// The ways the two can be plugged, the first as drawn; one but for a mate family
    pub orientations: Vec<LinkOrientation>,
}

/// One connector of a link
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkEnd {
    pub board: String,
    pub part: Named,
    pub value: Option<String>,
}

/// The pins that meet in one way to plug
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkOrientation {
    /// `plug flipped`; `None` for a link that fits one way only
    pub name: Option<String>,
    /// By the host's pin number in natural order
    pub rows: Vec<LinkRow>,
    /// Pins of either side that meet none
    pub unpaired: Vec<LinkPin>,
}

/// Two pins that meet
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkRow {
    pub host: LinkPin,
    pub far: LinkPin,
    /// How what they carry goes together, as the checks of a link have it
    pub meeting: Meeting,
}

/// A connector pin and what it carries on its own board
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkPin {
    pub pin: ItemRef,
    pub number: String,
    /// The pin's name (`VBUS`)
    pub function: Option<String>,
    /// The net on its own board
    pub net: Option<Named>,
    /// What it carries; `None`: nothing else is on its net, or only other connectors
    pub carries: Option<NetPower>,
}

impl Selection {
    /// The links with a selected board at either end, in the order of the host's connectors
    pub fn links(&self) -> Vec<LinkTable> {
        let mut tables = Vec::new();
        for selected in &self.projects {
            let links = selected.snapshot.design.links.iter();
            let on = |link: &&BoardLink| {
                [link.a.0, link.b.0]
                    .iter()
                    .any(|b| selected.boards.contains(b))
            };
            tables.extend(links.filter(on).map(|link| selected.link(link)));
        }
        tables.sort_by(|a, b| {
            let project = |t: &LinkTable| t.host.part.item.project.clone();
            project(a)
                .cmp(&project(b))
                .then_with(|| natural_cmp(&a.host.part.name, &b.host.part.name))
        });
        tables
    }
}

impl Selected {
    fn named(&self, subject: Subject, name: &str) -> Named {
        Named {
            item: self
                .snapshot
                .item(subject)
                .expect("the subject is of the snapshot's design"),
            name: name.to_owned(),
        }
    }

    fn link(&self, link: &BoardLink) -> LinkTable {
        let design = &self.snapshot.design;
        let end = |(board, part): (BoardId, erc_model::PartId)| {
            let b = design.board(board);
            let of = b.part(part);
            LinkEnd {
                board: b.name.clone(),
                part: self.named(Subject::Part(board, part), &of.designator),
                value: of.field("Value").and_then(stated),
            }
        };
        LinkTable {
            host: end(link.a),
            far: end(link.b),
            map: match link.map {
                LinkMap::ByNumber => "by-number",
                LinkMap::Reversed => "reversed",
                LinkMap::Table(_) => "table",
                LinkMap::Mate(mate) => mate.name(),
            }
            .to_owned(),
            from: link.source.kind().to_owned(),
            orientations: (0..link.orientations())
                .map(|i| self.orientation(link, i))
                .collect(),
        }
    }

    fn orientation(&self, link: &BoardLink, orientation: usize) -> LinkOrientation {
        let design = &self.snapshot.design;
        let ((host, _), (far, _)) = (link.a, link.b);
        let pairs = link.pairs_in(design, orientation);
        let paired: BTreeSet<(BoardId, PinId)> = pairs
            .iter()
            .flat_map(|(a, b)| [(host, *a), (far, *b)])
            .collect();
        let carried: Vec<MatedPair<'_>> = pairs
            .iter()
            .map(|(a, b)| (self.carried(host, *a), self.carried(far, *b)))
            .collect();
        let mut rows: Vec<LinkRow> = pairs
            .iter()
            .zip(meetings(&carried))
            .zip(&carried)
            .map(|(((a, b), meeting), carried)| LinkRow {
                host: self.link_pin(host, *a),
                far: self.link_pin(far, *b),
                meeting: match meeting {
                    // The checks see a link as it is drawn, not as it can be turned
                    Meeting::Fits
                        if orientation == 0 && self.is_uart_clash((host, *a), carried) =>
                    {
                        Meeting::Signals
                    }
                    other => other,
                },
            })
            .collect();
        rows.sort_by(|a, b| natural_cmp(&a.host.number, &b.host.number));
        let ends = [link.a, link.b].into_iter();
        let pins = ends.flat_map(|(b, part)| {
            let pins = design.board(b).part(part).pins.iter();
            pins.map(move |p| (b, *p))
        });
        LinkOrientation {
            name: link.orientation_name(orientation).map(str::to_owned),
            rows,
            unpaired: pins
                .filter(|pin| !paired.contains(pin))
                .map(|(b, p)| self.link_pin(b, p))
                .collect(),
        }
    }

    fn link_pin(&self, board: BoardId, id: PinId) -> LinkPin {
        let b = self.snapshot.design.board(board);
        let pin = b.pin(id);
        LinkPin {
            pin: self.named(Subject::Pin(board, id), "").item,
            number: pin.number.clone(),
            function: stated(&pin.name),
            net: pin
                .net
                .map(|n| self.named(Subject::Net(board, n), &b.net(n).name)),
            carries: self.carried(board, id).map(|c| net_power(c.role())),
        }
    }

    /// What a pin carries on its own board. A net that only passes between connectors carries what its far ends do.
    fn carried(&self, board: BoardId, id: PinId) -> Option<&Carried> {
        self.snapshot.carried.get(&(board, id))
    }

    /// Whether both nets state the same line of a UART (TX on TX) and the check of UART lines says the joined net is
    /// wrong: names do not tell from whose side they are given
    fn is_uart_clash(&self, (board, pin): (BoardId, PinId), pair: &MatedPair<'_>) -> bool {
        let signal = |c: Option<&Carried>| c.and_then(Carried::signal);
        let Some(line) = signal(pair.0).filter(|s| s.interface() == Interface::Uart) else {
            return false;
        };
        let (Ok(run), Some(net)) = (
            &self.snapshot.run,
            self.snapshot.design.board(board).pin(pin).net,
        ) else {
            return false;
        };
        let item = Subject::Net(board, net);
        let mut findings = run.report.findings.iter();
        signal(pair.1) == Some(line)
            && findings.any(|f| f.check == UART_CHECK && self.is_about(f, item))
    }
}

fn net_power(role: Role) -> NetPower {
    match role {
        Role::Ground => NetPower::Ground,
        Role::Rail(volts) => NetPower::Rail { volts },
        Role::Signal => NetPower::Signal,
    }
}
