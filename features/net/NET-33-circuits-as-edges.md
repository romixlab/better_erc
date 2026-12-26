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

Missing: nested parts, buffers and gates.
