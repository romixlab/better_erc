---
id: VIEW-63
title: Picture of the inside of a chip
status: wip
summary: "The circuit of a chip as a schematic between its pins, solid, open or not known in the state shown."
code:
  - circuit_draw
related:
  - VIEW-15
  - VIEW-64
---

Pins are on the sides of the sheet's symbol, supplies at the top, grounds and negative supplies at the bottom. A name or the circuit makes a supply or a ground, never the side of its pin. Each way between two pins has a row, and pulls and clamps hang on it. No line runs through an element. A switch is a contact with its body diode, or with two opposed diodes where it blocks. The channels of a repeat are drawn once under a header that names them, and open one by one; a repeat stays open where something outside joins only one of its channels. Pins and channels of other packages that the part does not have are left away.

An element that conducts is solid, an open one is grey with a gap, and one that is not known is dashed with a question mark. Channels that are partly closed and partly open have an unequal sign, and one that is not known makes the folded element not known. Names, values, conditions and limits stand beside the elements.

For a given width every element has a row of its own, a pull or a clamp too, with its sign at the far end. Texts break into lines, and the frame gets wider only where the elements between two pins do not fit. A repeat whose channels are in different states is drawn once for each state, with how many channels that is and their pins.

Missing: a circuit that has positions is laid out again and not shown as drawn; transistors are boxes with named terminals.
