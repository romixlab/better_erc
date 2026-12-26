//! What a circuit states outright about two pins (`rest`), and what a script says.

use super::elements::plain;
use super::parts::element_of;
use super::{ElementRef, Kind, Role, Seen, Stop, Way, When, elements, ways};
use circuit_model::circuit::Object;
use circuit_model::id::Ref;
use circuit_model::kinds::{Body, Rest};
use circuit_model::value::Off;
use erc_model::part_circuit::{PinState, ScriptAnswer, ScriptRow, ScriptTable};

/// Adds what a script answers for each pair of its pins
fn answers(
    seen: &Seen,
    (element, pins): (&ElementRef, &[(String, Ref)]),
    table: &ScriptTable,
    links: &mut Vec<Way>,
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
            links.push(Way {
                a,
                b,
                edge: plain(Kind::Contact, when, element.clone()),
                role: Role::Main,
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

/// Adds the links of the scripts, and of each `rest` with an inner node at one end. A script without a table of answers
/// stops the reduction at its pins.
pub(super) fn add_links(seen: &Seen, links: &mut Vec<Way>, stops: &mut Vec<Stop>) {
    for object in &seen.circuit.flat().objects {
        match &object.body {
            Body::Rest(rest) if !is_outer(seen, rest) => lay(seen, object, rest, links),
            Body::Scripted(scripted) => {
                let element = element_of(object);
                match seen.circuit.script(object.id) {
                    Ok(table) => answers(seen, (&element, &scripted.pins), table, links),
                    Err(why) => stops.push(Stop {
                        element,
                        why: why.to_owned(),
                        nodes: elements::terminals(object),
                    }),
                }
            }
            _ => {}
        }
    }
}

/// Lays each `rest` between two nodes with pins over the ways: it speaks of all that is between them, through inner nodes
/// too
pub(super) fn add_ways(seen: &Seen, ways: &mut Vec<Way>) {
    for object in &seen.circuit.flat().objects {
        if let Body::Rest(rest) = &object.body
            && is_outer(seen, rest)
        {
            lay(seen, object, rest, ways);
        }
    }
}

fn is_outer(seen: &Seen, rest: &Rest) -> bool {
    let mut ends = [&rest.a, &rest.b].into_iter();
    ends.all(|end| end.id().is_some_and(|id| seen.outer.contains(&id)))
}

/// Lays a `rest` over what is between its nodes. It gives a contact whose condition is not known its own, and adds the
/// contact that the elements do not show. What it says of the open state counts where the elements say nothing.
fn lay(seen: &Seen, object: &Object, rest: &Rest, all: &mut Vec<Way>) {
    let (Some(a), Some(b)) = (rest.a.id(), rest.b.id()) else {
        return;
    };
    if a == b {
        return;
    }
    let element = element_of(object);
    let is_between = |w: &Way| (w.a, w.b) == (a, b) || (w.a, w.b) == (b, a);
    let diode = |a, b, when, element| Way {
        a,
        b,
        edge: plain(Kind::Diode, when, element),
        role: Role::Side,
    };
    if let Some(closed) = &rest.closed {
        let when = seen.condition(Some(closed));
        let mut others = all.iter();
        let has_contact = others.any(|w| w.edge.kind == Kind::Contact && is_between(w));
        // As with a switch that does not say what it does while it is off, a diode either way may be there
        if !has_contact && rest.otherwise.is_none() && when != When::Always {
            for (a, b) in [(a, b), (b, a)] {
                let left = diode(a, b, elements::left_open(&element), element.clone());
                ways::add(all, a, left);
            }
        }
        let contact = Way {
            a,
            b,
            edge: plain(Kind::Contact, when, element.clone()),
            role: Role::Main,
        };
        close(all, contact, &is_between);
    }
    let Some(otherwise) = &rest.otherwise else {
        return;
    };
    all.retain(|w| {
        let is_left = w.edge.kind == Kind::Diode && elements::is_left_open(&w.edge.when);
        !(is_left && is_between(w))
    });
    if let Off::DiodeFrom { from, from_figure } = otherwise {
        let Some(anode) = Ref::id(from) else { return };
        let cathode = if anode == a { b } else { a };
        let is_known = all.iter().any(|w| {
            let is_same = w.edge.kind == Kind::Diode && (w.a, w.b) == (anode, cathode);
            is_same && w.edge.when == When::Always
        });
        if !is_known {
            let element = ElementRef {
                from_figure: element.from_figure || *from_figure,
                ..element
            };
            let known = diode(anode, cathode, When::Always, element);
            ways::add(all, anode, known);
        }
    }
}

/// Adds the contact that a `rest` states: its condition replaces one that is not known, and stands beside a known one,
/// so that the way is closed when either says so
fn close(all: &mut Vec<Way>, stated: Way, is_between: &dyn Fn(&Way) -> bool) {
    let is_contact = |w: &Way| w.edge.kind == Kind::Contact && is_between(w);
    let mut is_told = false;
    for way in all.iter_mut().filter(|w| is_contact(w)) {
        let edge = &mut way.edge;
        if edge.when.not_known().is_some() {
            let terms = match &edge.when {
                When::Any(terms) => terms.as_slice(),
                _ => &[],
            };
            let known = terms.iter().filter(|term| term.not_known().is_none());
            let known = known.chain([&stated.edge.when]).cloned();
            edge.when = When::any(known.collect::<Vec<_>>());
            ways::union(&mut edge.elements, &stated.edge.elements);
            is_told = true;
        }
    }
    let says_so = |when: &When| match when {
        When::Any(terms) if terms.contains(&stated.edge.when) => true,
        when => *when == stated.edge.when,
    };
    is_told |= all.iter().any(|w| is_contact(w) && says_so(&w.edge.when));
    if !is_told {
        ways::add(all, stated.a, stated);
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
