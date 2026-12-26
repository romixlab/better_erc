//! A gate signal followed back to the pins that decide it: through buffers, inverters and the other gates. A
//! comparator, an amplifier or a latch decides by a voltage or by what was before, so what it drives is not known.

use super::parts::element_of;
use super::{ElementRef, Seen, When};
use circuit_model::circuit::Object;
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::{Body, Gate, Target};
use circuit_model::value::Logic;
use erc_model::PinId;

/// The most gates that one condition is followed through: gates whose inputs come together again have more ways than
/// gates
const GATES_MAX: usize = 256;

/// The most inputs of a gate that compares them: each combination is a condition of its own
const COMPARED_MAX: usize = 4;

/// One condition while it is followed
struct Follow {
    /// The nodes on the way back from the condition: one that comes again is a loop
    nodes: Vec<ObjectId>,
    /// The pins that have their supply wherever the condition counts
    powered: Vec<PinId>,
    gates: usize,
}

impl Seen<'_> {
    /// When a node is `high`, or low. A pin decides for itself; the gate that drives an inner node decides by its inputs
    /// and its supply. What cannot be followed is not known, and named.
    pub(super) fn level(&self, node: &Ref, high: bool) -> When {
        self.level_while(node, high, Vec::new())
    }

    /// The same as part of a condition that holds only while the pins `powered` have their supply
    pub(super) fn level_while(&self, node: &Ref, high: bool, powered: Vec<PinId>) -> When {
        let mut follow = Follow {
            nodes: Vec::new(),
            powered,
            gates: 0,
        };
        self.followed(node, high, &mut follow)
    }

    fn followed(&self, node: &Ref, high: bool, follow: &mut Follow) -> When {
        let name = self.circuit.name_of(node);
        let Some(id) = node.id() else {
            return When::NotKnown(format!("what drives {name}"));
        };
        if self.outer.contains(&id) {
            return match self.pin(node) {
                Ok(pin) if high => When::High(pin),
                Ok(pin) => When::Low(pin),
                Err(why) => When::NotKnown(why),
            };
        }
        if follow.nodes.contains(&id) {
            return When::NotKnown(format!("the level of {name}, which depends on itself"));
        }
        let (object, gate) = match self.driver(id) {
            Ok(driver) => driver,
            Err(why) => return When::NotKnown(why),
        };
        follow.gates += 1;
        if follow.gates > GATES_MAX {
            return When::NotKnown(format!("the level of {name}, behind too many gates"));
        }
        follow.nodes.push(id);
        let is_pulled = self.is_pulled_elsewhere(id, gate);
        let when = self.driven((&element_of(object), gate), high, is_pulled, follow);
        follow.nodes.pop();
        when
    }

    /// The gate that alone sets the level of an inner node, or what else does
    fn driver(&self, node: ObjectId) -> Result<(&Object, &Gate), String> {
        let name = self.circuit.name_of(&Ref::Id(node)).to_owned();
        let objects = &self.circuit.flat().objects;
        let mut with_output = objects.iter().filter(|o| outputs(&o.body).contains(&node));
        let Some(driver) = with_output.next() else {
            let mut others = objects.iter();
            return Err(match others.find(|o| may_drive(o, node)) {
                Some(other) => format!("the {} that drives {name}", element_of(other).name),
                None => format!("what drives {name}"),
            });
        };
        if with_output.next().is_some() {
            return Err(format!("which of several elements drives {name}"));
        }
        let element: ElementRef = element_of(driver);
        let Body::Gate(gate) = &driver.body else {
            return Err(format!("the {} that drives {name}", element.name));
        };
        if gate.open_drain && !self.is_pulled_up(node, gate) {
            return Err(format!(
                "the {} that drives {name} low only, and what makes it high",
                element.name
            ));
        }
        Ok((driver, gate))
    }

    /// Whether nothing but a resistor to the supply of the open-drain gate at `node` acts on the node
    fn is_pulled_up(&self, node: ObjectId, gate: &Gate) -> bool {
        let mut resistors = 0;
        let objects = &self.circuit.flat().objects;
        let others = objects.iter().filter(|o| may_drive(o, node));
        for other in others {
            let Body::Resistor(r) = &other.body else {
                return false;
            };
            let far = if r.a.id() == Some(node) { &r.b } else { &r.a };
            if r.on.is_some() || gate.supply.as_ref() != Some(far) {
                return false;
            }
            resistors += 1;
        }
        resistors > 0
    }

    /// Whether something at the output `node` of a gate may hold a level there while the gate has no supply: not a pull
    /// to the supply or the ground of the gate, nor a capacitor
    fn is_pulled_elsewhere(&self, node: ObjectId, gate: &Gate) -> bool {
        let own = [gate.supply.as_ref(), gate.ground.as_ref()];
        let objects = &self.circuit.flat().objects;
        let mut others = objects.iter().filter(|o| may_drive(o, node));
        others.any(|other| match &other.body {
            Body::Capacitor(_) => false,
            Body::Resistor(r) => {
                let far = if r.a.id() == Some(node) { &r.b } else { &r.a };
                !own.contains(&Some(far))
            }
            _ => true,
        })
    }

    /// When a gate puts its output `high`, or low. Without its supply an output is not high, unless it `is_pulled` by
    /// something else; whether it is low then, or at no level, nobody says.
    fn driven(
        &self,
        (element, gate): (&ElementRef, &Gate),
        high: bool,
        is_pulled: bool,
        follow: &mut Follow,
    ) -> When {
        let supply = match gate.supply.as_ref().map(|r| self.pin(r)) {
            None => return self.decided(element, gate, high, follow),
            Some(Err(why)) => {
                let logic = self.decided(element, gate, high, follow);
                return When::all([logic, When::NotKnown(format!("{why}, whose supply counts"))]);
            }
            Some(Ok(pin)) => pin,
        };
        if follow.powered.contains(&supply) {
            return self.decided(element, gate, high, follow);
        }
        follow.powered.push(supply);
        let logic = self.decided(element, gate, high, follow);
        follow.powered.pop();
        let with_supply = When::all([logic, When::Powered(supply)]);
        if high && !is_pulled {
            return with_supply;
        }
        let why = format!("the output of the {} without its supply", element.name);
        let without = When::all([When::Unpowered(supply), When::NotKnown(why)]);
        When::any([with_supply, without])
    }

    /// The function of a gate that has its supply
    fn decided(&self, element: &ElementRef, gate: &Gate, high: bool, follow: &mut Follow) -> When {
        let inputs = &gate.inputs;
        let is_inverted = matches!(
            gate.logic,
            Logic::Not | Logic::Nand | Logic::Nor | Logic::Xnor
        );
        // What the gate has to give before its inversion
        let wanted = high != is_inverted;
        match (gate.logic, inputs.as_slice()) {
            (_, []) => When::NotKnown(format!("the {} has no input", element.name)),
            (Logic::Buffer | Logic::Not, [input]) => self.followed(input, wanted, follow),
            (Logic::Buffer | Logic::Not, _) => {
                When::NotKnown(format!("the {} has several inputs", element.name))
            }
            (Logic::And | Logic::Nand, _) => self.each(inputs, wanted, wanted, follow),
            (Logic::Or | Logic::Nor, _) => self.each(inputs, wanted, !wanted, follow),
            (Logic::Xor | Logic::Xnor, _) if inputs.len() > COMPARED_MAX => {
                When::NotKnown(format!("the {} compares too many inputs", element.name))
            }
            (Logic::Xor | Logic::Xnor, _) => {
                // The output before its inversion is high while an odd number of inputs is
                let states = 0..1_u32 << inputs.len();
                let fitting = states.filter(|state| (state.count_ones() % 2 == 1) == wanted);
                let terms = fitting.map(|state| {
                    let inputs = inputs.iter().enumerate();
                    let levels =
                        inputs.map(|(i, r)| self.followed(r, (state >> i) & 1 == 1, follow));
                    When::all(levels.collect::<Vec<_>>())
                });
                When::any(terms.collect::<Vec<_>>())
            }
        }
    }

    /// When every input is `high` (or low), or when at least one is
    fn each(&self, inputs: &[Ref], high: bool, every: bool, follow: &mut Follow) -> When {
        let terms = inputs.iter().map(|r| self.followed(r, high, follow));
        let terms: Vec<When> = terms.collect();
        if every {
            When::all(terms)
        } else {
            When::any(terms)
        }
    }
}

/// The nodes that an element drives by its function
pub(super) fn outputs(body: &Body) -> Vec<ObjectId> {
    let of = |refs: &[Option<&Ref>]| refs.iter().flatten().filter_map(|r| r.id()).collect();
    match body {
        Body::Gate(g) => of(&[Some(&g.output)]),
        Body::Comparator(c) => of(&[Some(&c.output)]),
        Body::OpAmp(a) => of(&[Some(&a.output)]),
        Body::Latch(l) => of(&[l.output.as_ref(), l.inverted.as_ref()]),
        _ => Vec::new(),
    }
}

/// Whether an element beside those with an output there may set the level of a node: one that only reads it does not
fn may_drive(object: &Object, node: ObjectId) -> bool {
    let body = &object.body;
    if body.is_drawing() || matches!(body, Body::Pin(_)) || !outputs(body).is_empty() {
        return false;
    }
    let reads = |terminal: &str| {
        matches!(
            (body, terminal),
            (Body::Fet(_), "gate")
                | (Body::Bjt(_), "base")
                | (Body::Switch(_), "control_plus" | "control_minus")
                | (Body::ControlledSource(_), "control_plus" | "control_minus")
        )
    };
    let mut found = false;
    body.clone().refs(&mut |target, r| {
        if let Target::Terminal(terminal) = target {
            found |= r.id() == Some(node) && !reads(terminal);
        }
    });
    found
}
