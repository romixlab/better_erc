---
id: VIEW-15
title: The inside of a chip
status: wip
summary: "A part file holds the circuit inside a chip, and the checks, the trace and the inspector use it."
code:
  - erc_model/src/part_circuit.rs
  - erc_parts/src/db/circuit
related:
  - NET-15
  - NET-32
  - NET-33
  - NET-34
  - NET-35
  - NET-36
  - VIEW-63
  - VIEW-64
  - VIEW-65
  - TOOL-32
---

`[part.circuit]` of a part file holds the switches, resistors, diodes and clamps between the pins, each with its condition and the page that states it. A project's `parts/` folder may hold a `.circuit` file. The loader refuses a pin that the entry does not have, a value without its page, and a fact that a key of the entry states too. Format: [docs/part-circuits.md](../../docs/part-circuits.md).

Missing: circuits of 22 more common chips; three have one (AOZ1375DI, TPD6S300A, TXS0102).
