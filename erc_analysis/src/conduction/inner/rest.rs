//! What a circuit states outright about two pins (`rest`), and what a script says.

use super::elements::plain;
use super::{ElementRef, Kind, Seen, Stop, Way, When, elements};
use circuit_model::id::Ref;
use circuit_model::kinds::Body;
use circuit_model::value::Off;

/// Lays every `rest` over the ways: it adds the contact that the elements do not show, and gives one whose condition is
/// not known its own. A script is not run and stops the reduction at its pins.
pub(super) fn add(seen: &Seen, ways: &mut Vec<Way>, stops: &mut Vec<Stop>) {
    for object in &seen.circuit.flat().objects {
        let element = ElementRef::of(object);
        let rest = match &object.body {
            Body::Rest(rest) => rest,
            Body::Scripted(_) => {
                stops.push(Stop {
                    element,
                    why: "its script is not run".to_owned(),
                    nodes: elements::terminals(object),
                });
                continue;
            }
            _ => continue,
        };
        let (Some(a), Some(b)) = (rest.a.id(), rest.b.id()) else {
            continue;
        };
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
