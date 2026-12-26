//! What a circuit states outright about two pins (`rest`), and what a script says.

use super::elements::plain;
use super::parts::element_of;
use super::{ElementRef, Kind, Role, Seen, Stop, Way, When, elements, ways};
use circuit_model::circuit::Object;
use circuit_model::id::Ref;
use circuit_model::kinds::{Body, Rest};
use circuit_model::value::Off;
use erc_model::part_circuit::{PinState, ScriptAnswer, ScriptTable};
use std::collections::BTreeMap;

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
                PinState::Powered => seen.pin(node).map_or_else(When::NotKnown, When::Powered),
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

/// When a script closes its pair `i`: the states of the pins that decide it. A pin that never changes the answer is left
/// out, so that its state need not be known.
fn pair(table: &ScriptTable, i: usize, term: &dyn Fn(&str, PinState) -> When) -> When {
    let rows = table.rows.iter();
    let rows: Vec<Told> = rows
        .filter_map(|row| Some((row.states.as_slice(), row.answers.get(i).copied()?)))
        .collect();
    let mut closes = Vec::new();
    let mut found = Vec::new();
    split(&rows, &mut States::new(), &mut found);
    for (states, answer) in found {
        let states = states.into_iter();
        let state = When::all(states.map(|(pin, state)| term(&table.pins[pin], state)));
        match answer {
            ScriptAnswer::Closed => closes.push(state),
            ScriptAnswer::Open => {}
            ScriptAnswer::Unknown => {
                let why = "what the script leaves open".to_owned();
                closes.push(When::all([state, When::NotKnown(why)]));
            }
        }
    }
    When::any(closes)
}

/// One state of the pins, and the answer for one pair in it
type Told<'a> = (&'a [PinState], ScriptAnswer);

/// Pins by their place in the table, each in one state
type States = Vec<(usize, PinState)>;

/// Splits `rows` by the states of one pin after the other until each part has one answer: the states that make each part,
/// with its answer. The pin that settles the most states goes first, which keeps the conditions short. A state that is not
/// known is in no part: the condition says that by itself.
fn split(rows: &[Told], at: &mut States, found: &mut Vec<(States, ScriptAnswer)>) {
    let Some(((states, first), rest)) = rows.split_first() else {
        return;
    };
    if rest.iter().all(|(_, answer)| answer == first) {
        return found.push((at.clone(), *first));
    }
    let left = (0..states.len()).filter(|pin| at.iter().all(|(before, _)| before != pin));
    let best = left
        .map(|pin| (pin, parts(rows, pin)))
        .filter(|(_, parts)| parts.len() > 1)
        .max_by_key(|(pin, parts)| {
            let is_settled = |rows: &&Vec<Told>| rows.iter().all(|(_, a)| *a == rows[0].1);
            let settled = parts.values().filter(is_settled).count();
            (settled, std::cmp::Reverse(*pin))
        });
    // Two answers for one state
    let Some((pin, parts)) = best else {
        return found.push((at.clone(), ScriptAnswer::Unknown));
    };
    for (state, rows) in parts {
        if state != PinState::Unknown {
            at.push((pin, state));
            split(&rows, at, found);
            at.pop();
        }
    }
}

/// `rows` by the state of `pin`
fn parts<'a>(rows: &[Told<'a>], pin: usize) -> BTreeMap<PinState, Vec<Told<'a>>> {
    let mut parts: BTreeMap<PinState, Vec<Told>> = BTreeMap::new();
    for row in rows {
        if let Some(state) = row.0.get(pin) {
            parts.entry(*state).or_default().push(*row);
        }
    }
    parts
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
    use erc_model::part_circuit::ScriptRow;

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

    #[test]
    fn a_pin_counts_only_where_it_decides() {
        // Without a supply nothing is known, whatever EN and A0 are; EN low opens the pair, whatever A0 is
        let mut rows = Vec::new();
        for vcc in [PinState::Powered, PinState::Unpowered] {
            for en in [PinState::High, PinState::Low] {
                for a0 in [PinState::High, PinState::Low] {
                    let answer = match (vcc, en, a0) {
                        (PinState::Unpowered, ..) => ScriptAnswer::Unknown,
                        (_, PinState::High, PinState::Low) => ScriptAnswer::Closed,
                        _ => ScriptAnswer::Open,
                    };
                    rows.push(ScriptRow {
                        states: vec![en, a0, vcc],
                        answers: vec![answer],
                    });
                }
            }
        }
        let table = ScriptTable {
            pins: ["EN", "A0", "VCC"].map(str::to_owned).into(),
            pairs: vec![("A".to_owned(), "B".to_owned())],
            rows,
        };
        let term = |name: &str, state: PinState| When::NotKnown(format!("{name} {state:?}"));
        let open = When::NotKnown("what the script leaves open".to_owned());
        let closed = [
            term("VCC", PinState::Powered),
            term("EN", PinState::High),
            term("A0", PinState::Low),
        ];
        assert_eq!(
            pair(&table, 0, &term),
            When::any([
                When::all(closed),
                When::all([term("VCC", PinState::Unpowered), open]),
            ])
        );
    }
}
