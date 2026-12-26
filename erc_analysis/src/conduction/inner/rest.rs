//! What a circuit states outright about two pins (`rest`), and what a script says.

use super::elements::plain;
use super::parts::element_of;
use super::{ElementRef, Kind, Seen, Stop, Way, When, elements};
use circuit_model::id::Ref;
use circuit_model::kinds::Body;
use circuit_model::value::Off;
use erc_model::part_circuit::{PinState, ScriptAnswer, ScriptRow, ScriptTable};

/// Adds what a script answers for each pair of its pins
fn answers(
    seen: &Seen,
    (element, pins): (&ElementRef, &[(String, Ref)]),
    table: &ScriptTable,
    ways: &mut Vec<Way>,
) {
    let node = |name: &str| pins.iter().find(|(n, _)| n == name).map(|(_, node)| node);
    for (i, (a, b)) in table.pairs.iter().enumerate() {
        let ends = node(a).and_then(Ref::id).zip(node(b).and_then(Ref::id));
        // Two pins of a nested part may be on one node
        let Some((a, b)) = ends.filter(|(a, b)| a != b) else {
            continue;
        };
        let when = pair(table, i, &|name, state| match node(name) {
            Some(node) => match state {
                PinState::High => seen.level(node, true),
                PinState::Low => seen.level(node, false),
                PinState::Unpowered => seen.pin(node).map_or_else(When::NotKnown, When::Unpowered),
                PinState::Unknown => When::NotKnown(format!("the level of {name}")),
            },
            None => When::NotKnown(format!("the script reads {name}, which is not joined")),
        });
        if when != When::Any(Vec::new()) {
            ways.push(Way {
                a,
                b,
                edge: plain(Kind::Contact, when, element.clone()),
            });
        }
    }
}

/// When a script closes its pair `i`: one of the states of the pins that decide it. A pin that never changes the answer
/// is left out, so that its state need not be known.
fn pair(table: &ScriptTable, i: usize, term: &dyn Fn(&str, PinState) -> When) -> When {
    let answer = |row: &ScriptRow| row.answers.get(i).copied();
    let without = |row: &ScriptRow, pin: usize| {
        let mut states = row.states.clone();
        states.remove(pin);
        states
    };
    let decides = |pin: usize| {
        let mut rows = table.rows.iter().enumerate();
        rows.any(|(n, row)| {
            let mut others = table.rows[n + 1..].iter();
            others.any(|o| without(o, pin) == without(row, pin) && answer(o) != answer(row))
        })
    };
    let deciding: Vec<usize> = (0..table.pins.len()).filter(|pin| decides(*pin)).collect();
    let is_known = |row: &&ScriptRow| {
        let mut states = deciding.iter().map(|pin| row.states[*pin]);
        !states.any(|state| state == PinState::Unknown)
    };
    When::any(table.rows.iter().filter(is_known).filter_map(|row| {
        let state = When::all(
            deciding
                .iter()
                .map(|pin| term(&table.pins[*pin], row.states[*pin])),
        );
        match answer(row)? {
            ScriptAnswer::Closed => Some(state),
            ScriptAnswer::Open => None,
            ScriptAnswer::Unknown => {
                let why = "what the script leaves open".to_owned();
                Some(When::all([state, When::NotKnown(why)]))
            }
        }
    }))
}

/// Lays every `rest` over the ways: it adds the contact that the elements do not show, and gives one whose condition is
/// not known its own. A script without a table of answers stops the reduction at its pins.
pub(super) fn add(seen: &Seen, ways: &mut Vec<Way>, stops: &mut Vec<Stop>) {
    for object in &seen.circuit.flat().objects {
        let element = element_of(object);
        let rest = match &object.body {
            Body::Rest(rest) => rest,
            Body::Scripted(scripted) => {
                match seen.circuit.script(object.id) {
                    Ok(table) => answers(seen, (&element, &scripted.pins), table, ways),
                    Err(why) => stops.push(Stop {
                        element,
                        why: why.to_owned(),
                        nodes: elements::terminals(object),
                    }),
                }
                continue;
            }
            _ => continue,
        };
        let (Some(a), Some(b)) = (rest.a.id(), rest.b.id()) else {
            continue;
        };
        if a == b {
            continue;
        }
        let when = rest.closed.as_ref().map(|c| seen.condition(Some(c)));
        let ends = |w: &&mut Way| (w.a, w.b) == (a, b) || (w.a, w.b) == (b, a);
        let contact = ways
            .iter_mut()
            .filter(ends)
            .find(|w| w.edge.kind == Kind::Contact);
        match (contact, when) {
            (Some(way), Some(when)) => {
                if way.edge.when.not_known().is_some() {
                    way.edge.when = when;
                    way.edge.elements.push(element.clone());
                }
            }
            (None, Some(when)) => ways.push(Way {
                a,
                b,
                edge: plain(Kind::Contact, when, element.clone()),
            }),
            (_, None) => {}
        }
        if let Some(Off::DiodeFrom { from, from_figure }) = &rest.otherwise {
            let Some(anode) = Ref::id(from) else { continue };
            let cathode = if anode == a { b } else { a };
            let is_known = ways
                .iter()
                .any(|w| w.edge.kind == Kind::Diode && (w.a, w.b) == (anode, cathode));
            if !is_known {
                let element = ElementRef {
                    from_figure: element.from_figure || *from_figure,
                    ..element
                };
                ways.push(Way {
                    a: anode,
                    b: cathode,
                    edge: plain(Kind::Diode, When::Always, element),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_becomes_the_condition_of_the_pins_that_decide() {
        // EN closes the pair, whatever MODE does
        let states = [PinState::High, PinState::Low, PinState::Unknown];
        let row = |en: PinState, mode: PinState| ScriptRow {
            states: vec![en, mode],
            answers: vec![match en {
                PinState::High => ScriptAnswer::Closed,
                PinState::Low => ScriptAnswer::Open,
                _ => ScriptAnswer::Unknown,
            }],
        };
        let table = ScriptTable {
            pins: vec!["EN".to_owned(), "MODE".to_owned()],
            pairs: vec![("A".to_owned(), "B".to_owned())],
            rows: states
                .iter()
                .flat_map(|en| states.iter().map(|mode| row(*en, *mode)))
                .collect(),
        };
        let when = pair(&table, 0, &|name, state| {
            When::NotKnown(format!("{name} {state:?}"))
        });
        assert_eq!(when, When::NotKnown("EN High".to_owned()));
    }
}
