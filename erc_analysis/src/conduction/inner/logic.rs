//! A gate signal followed back to the pins that decide it.

use super::{ElementRef, Seen, When, elements};
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::Body;

impl Seen<'_> {
    /// When a node is `high`, or low. A pin decides for itself; an inner node is not known, and what drives it is named.
    pub(super) fn level(&self, node: &Ref, high: bool) -> When {
        let is_pin = node.id().is_some_and(|id| self.outer.contains(&id));
        if is_pin {
            return match self.pin(node) {
                Ok(pin) if high => When::High(pin),
                Ok(pin) => When::Low(pin),
                Err(why) => When::NotKnown(why),
            };
        }
        let driver = node.id().and_then(|id| self.driver(id));
        let name = self.circuit.name_of(node);
        When::NotKnown(match driver {
            Some(driver) => format!("the {} that drives {name}", driver.name),
            None => format!("what drives {name}"),
        })
    }

    /// The element with its output at a node
    fn driver(&self, node: ObjectId) -> Option<ElementRef> {
        let objects = &self.circuit.flat().objects;
        let has_output = |body: &Body| {
            let output = match body {
                Body::Gate(g) => Some(&g.output),
                Body::Comparator(c) => Some(&c.output),
                Body::OpAmp(a) => Some(&a.output),
                Body::Latch(l) => l.output.as_ref(),
                _ => None,
            };
            output.and_then(Ref::id) == Some(node)
        };
        let named = objects.iter().find(|o| has_output(&o.body));
        let any = || {
            let mut others = objects.iter();
            others.find(|o| {
                !o.body.is_drawing()
                    && elements::terminals(o).contains(&node)
                    && !matches!(o.body, Body::Pin(_))
            })
        };
        named.or_else(any).map(ElementRef::of)
    }
}
