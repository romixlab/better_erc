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

Pins are on the sides of the sheet's symbol, supplies at the top and grounds at the bottom. Each way between two pins has a row, and pulls and clamps hang on it. No line runs through an element. A switch is a contact with its body diode, or with two opposed diodes where it blocks. The channels of a repeat are drawn once under a header that names them, and open one by one; a repeat stays open where something outside joins only one of its channels.

An element that conducts is solid, an open one is grey with a gap, and one that is not known is dashed with a question mark. Names, values, conditions and limits stand beside the elements.

Missing: its place in the inspector (VIEW-64); a circuit that has positions is laid out again and not shown as drawn; transistors are boxes with named terminals.
