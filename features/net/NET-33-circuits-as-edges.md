---
id: NET-33
title: Circuits of parts as edges
status: wip
summary: "The circuit inside a chip as edges between its pins, with condition, resistance and diode direction."
code:
  - erc_analysis/src/conduction/inner
related:
  - VIEW-15
  - NET-34
  - NET-35
---

Each edge of the conduction graph that a circuit gives says when it is there, its values, and the elements it comes from. An element that is not followed is listed with the reason and the pins it touches, so a check answers "not known" there and never "nothing".

Nested parts are put in place, up to 10 000 elements: their elements are named after the part (`switch X1.S`), and their parameters get the values the part gives them. A condition on an inner node is followed back through buffers, inverters and the other gates to the pins. The supply of a gate is one more term: without it the output is not high, and whether it is low is not known. A buffer or an inverter from pin to pin is an edge for the signal (`Kind::Buffer`), one for both directions of a channel with a direction pin. What flows through the output of a gate stays not known.

What a script or a `rest` says of two nodes joins in series with the elements like any contact. A `rest` gives a condition that is not known its own, and stands beside one that is known. Without `otherwise` it leaves a diode either way that is not known.

The junctions of a bipolar or junction transistor are diodes, and the resistance of an open switch is a resistor. Two pins of one node that the board has on different nets are listed as joined by the chip. `Inner::conditions` has the condition of each element by itself, `Inner::found` the pins that the symbol has.

Missing: the junction of a substrate, which is a stop; an edge for clamps against each other or against a diode, which is a stop; the level behind a comparator, an amplifier or a latch.
