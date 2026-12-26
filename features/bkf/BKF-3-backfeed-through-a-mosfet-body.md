---
id: BKF-3
title: Backfeed through a MOSFET body diode in a translator
status: wip
summary: A pass-transistor or pass-gate translator that feeds the rail of one side while it is off.
code:
  - erc_checks/src/bkf/bkf_3.rs
  - erc_checks/src/bkf/circuit_paths.rs
---

The circuit of a chip (NET-33) says when its pass gate is closed and up to which supply it passes.

Missing: pull-ups and clamp diodes inside a chip as the way from the line behind a pass gate into the rail.
