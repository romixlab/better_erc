//! What there is to say about the thing under the pointer, in short lines (`VIEW-60`). The card at the pointer shows
//! them (`card.rs`); the inspector has the same details at length, from the same query.

use crate::panels::inspector::query::{DetailQuery, Details, What};
use crate::session::Query;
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

impl Facts {
    fn of(details: &Details) -> Facts {
        let Details::One(detail) = details else {
            return Facts::default();
        };
        let rows = match &detail.what {
            What::Pin(pin, ..) => {
                let net = pin.net.iter();
                net.map(|net| Fact {
                    name: "Net",
                    value: net.name.clone(),
                })
                .collect()
            }
            What::Net(..)
            | What::Part(..)
            | What::Board(_)
            | What::Drawn(_)
            | What::Other(_)
            | What::Gone(_) => Vec::new(),
        };
        Facts { rows }
    }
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
        assert_eq!(facts.rows, [net]);
    }
}
