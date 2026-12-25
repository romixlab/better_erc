//! What there is to say about the thing under the pointer, in short lines (`VIEW-60`). The card at the pointer shows
//! them (`card.rs`); the inspector has the same details at length, from the same query.

use crate::panels::inspector::parts::volts_words;
use crate::panels::inspector::query::{
    Clicked, DetailQuery, Details, NetMore, PartMore, PinMore, What,
};
use crate::session::Query;
use better_erc::analysis::value::format_si;
use better_erc::model::Unit;
use better_erc::workspace::query::{Named, NetDetail, NetFacts, PartDetail, PartPin};
use better_erc::workspace::{ItemRef, Selection};

/// The facts about the items of a hit: a part, a pin, a sheet, or a net with its members on every board
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct FactsQuery(pub(super) Vec<ItemRef>);

/// The lines of a card, the most telling first; none for an item with nothing to tell
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Facts {
    pub(super) rows: Vec<Fact>,
}

/// A line of a card
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Fact {
    /// What it is (`Net`)
    pub(super) name: &'static str,
    pub(super) value: String,
}

impl Query for FactsQuery {
    type Answer = Facts;

    fn run(&self, on: &Selection) -> Facts {
        Facts::of(&DetailQuery(self.0.clone()).run(on))
    }
}

/// How many lines a card has at most
const ROWS_MAX: usize = 4;

fn row(name: &'static str, value: impl Into<String>) -> Option<Fact> {
    let value = value.into();
    (!value.is_empty()).then_some(Fact { name, value })
}

/// Names one after the other, those over the third as a count: the inspector has them all
fn names(items: &[Named]) -> String {
    const NAMED: usize = 3;
    let first: Vec<&str> = items.iter().take(NAMED).map(|i| i.name.as_str()).collect();
    match items.len().checked_sub(NAMED) {
        Some(rest) if rest > 0 => format!(
            "{} and {rest} more, listed in the inspector",
            first.join(", ")
        ),
        _ => first.join(", "),
    }
}

impl Facts {
    /// The most telling lines about one item, at most [`ROWS_MAX`]
    fn of(details: &Details) -> Facts {
        let Details::One(detail) = details else {
            return Facts::default();
        };
        let rows = match &detail.what {
            What::Pin(pin, more) => of_pin(pin, more),
            What::Net(net, more) => of_net(net, more),
            What::Part(part, more) => of_part(part, more),
            What::Sheet(sheet) => {
                let page = sheet.page.as_ref();
                let number = page.filter(|p| !p.number.is_empty());
                let number = number.map(|p| format!("{} of {}", p.number, p.count));
                let title = page.map(|p| p.title_block.title.clone());
                vec![
                    row("Title", title.unwrap_or_default()),
                    row("Page", number.unwrap_or_default()),
                    row("File", &sheet.file),
                    row("Parts", sheet.parts.len().to_string()),
                ]
            }
            What::Drawn(drawn) => of_drawn(drawn),
            What::Board(_) | What::Other(_) | What::Gone(_) => Vec::new(),
        };
        let rows = rows.into_iter().flatten().take(ROWS_MAX);
        Facts {
            rows: rows.collect(),
        }
    }
}

fn of_pin(pin: &PartPin, more: &PinMore) -> Vec<Option<Fact>> {
    let function = match &pin.stated {
        Some(stated) => Some(stated.value.words()),
        None => pin.alt.clone(),
    };
    let known = more.facts.as_ref();
    let supply = known.and_then(|k| k.supply.as_ref()?.volts);
    let limit = known.and_then(|k| k.model.as_ref()?.highest_volts(supply));
    let volts = more.volts.as_ref().map(|v| volts_words(v.span.nominal));
    vec![
        row("Net", pin.net.as_ref().map_or("", |net| net.name.as_str())),
        row("Function", function.unwrap_or_default()),
        row("Voltage", volts.unwrap_or_default()),
        row(
            "At most",
            limit.map_or_else(String::new, |l| volts_words(l.value)),
        ),
    ]
}

fn of_net(net: &NetDetail, more: &NetMore) -> Vec<Option<Fact>> {
    let volts = more.stated.iter().find(|s| s.is_used);
    let none = NetFacts::default();
    let known = more.facts.as_ref().unwrap_or(&none);
    let drivers: Vec<Named> = known.drivers.iter().map(|d| d.pin.clone()).collect();
    let pulls: Vec<String> = { &known.pulls }
        .iter()
        .map(|pull| {
            let ohms = pull.ohms.map(|ohms| format_si(ohms, Unit::Ohm));
            format!(
                "{} to {}",
                ohms.unwrap_or_else(|| pull.part.name.clone()),
                pull.to.name
            )
        })
        .collect();
    let lines: Vec<String> = { &known.buses }
        .iter()
        .map(|(bus, signal)| format!("{signal} of {bus}"))
        .collect();
    vec![
        row(
            "Voltage",
            volts.map_or_else(String::new, |v| volts_words(v.span.nominal)),
        ),
        row("Interface", lines.join(", ")),
        row("Driven by", names(&drivers)),
        row("Pulled", pulls.join(", ")),
        row("Pins", net.pins.len().to_string()),
    ]
}

fn of_part(part: &PartDetail, more: &PartMore) -> Vec<Option<Fact>> {
    let known = more.facts.as_ref();
    let roles = known.map(|k| {
        k.roles
            .iter()
            .map(|r| r.role.value.as_str())
            .collect::<Vec<_>>()
    });
    // The rating that the board puts something on
    let mut ratings = known.into_iter().flat_map(|k| &k.ratings);
    let rating = ratings.find_map(|rating| {
        let value = &rating.value.as_ref().ok()?.value;
        let on_board = &rating.on_board.as_ref()?.as_ref().ok()?.text;
        Some(format!("{} {value}, {on_board} on the board", rating.name))
    });
    vec![
        row("Value", part.row.value.clone().unwrap_or_default()),
        row("Class", part.row.class.clone().unwrap_or_default()),
        row("Role", roles.map_or_else(String::new, |r| r.join(", "))),
        row("Rating", rating.unwrap_or_default()),
    ]
}

fn of_drawn(drawn: &Clicked) -> Vec<Option<Fact>> {
    let known = &drawn.facts;
    let bus = known.bus.as_ref();
    let members = bus.map(|bus| {
        let named = bus.members.iter().map(|m| Named {
            item: drawn.detail.item.clone(),
            name: m.name.clone(),
        });
        names(&named.collect::<Vec<_>>())
    });
    vec![
        row("Bus", bus.map_or_else(String::new, |b| b.names.join(", "))),
        row("Nets", members.unwrap_or_default()),
        row(
            "Pin",
            known
                .no_connect
                .as_ref()
                .map_or("", |pin| pin.name.as_str()),
        ),
        row("Names", names(&known.mentions)),
        row("Opens", known.links.first().cloned().unwrap_or_default()),
        row(
            "Title",
            known
                .page
                .as_ref()
                .map_or("", |p| p.title_block.title.as_str()),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::{PARTS, of_sheet};
    use better_erc::analysis::scene::ItemKind;

    #[test]
    fn a_pin_says_its_net() {
        let (facts, net) = of_sheet(PARTS, PARTS, |on, sheet| {
            let drawing = on.sheet(sheet).unwrap();
            let pins = drawing.items().iter().filter(|i| i.kind == ItemKind::Pin);
            let mut known = pins.filter_map(|pin| {
                let net = on.part(pin.items.first()?)?.pins.into_iter();
                let net = net
                    .filter(|p| pin.items.contains(&p.item))
                    .find_map(|p| p.net)?;
                Some((pin.items.to_vec(), net.name))
            });
            let (items, net) = known.next().expect("a pin on a net");
            (FactsQuery(items).run(on), net)
        });
        let net = Fact {
            name: "Net",
            value: net,
        };
        assert_eq!(facts.rows.first(), Some(&net));
        assert!(facts.rows.len() <= ROWS_MAX, "{facts:?}");
    }
}
