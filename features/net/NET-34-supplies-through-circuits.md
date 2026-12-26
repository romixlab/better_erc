---
id: NET-34
title: Power states and voltages through circuits
status: wip
summary: "Whether a way inside a chip conducts in a state of the board, and the voltage that comes through it."
code:
  - erc_analysis/src/power_states/circuits.rs
  - erc_analysis/src/power_states/conducts.rs
  - erc_analysis/src/power_states/circuit_volts.rs
related:
  - NET-8
  - NET-33
---

A load switch with a circuit carries power whichever way a source is, unless it blocks. A switch that waits for its own output stays off; a body diode towards the output starts it.

Missing: a switch that several pins decide; the limit of a pass gate as a voltage; the voltages of the rails do not use it yet.
