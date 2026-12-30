---
id: RATE-5
title: MOSFET dissipation too high
status: wip
summary: Heat in a MOSFET that carries a stated current.
code:
  - erc_checks/src/rate/rate_5.rs
---

Missing: switching losses without a stated `edge_time` (from the gate charge and the gate resistor) and those of a converter's MOSFETs, parallel FETs on the high side, parallel FETs of different part numbers, gates with an unknown state.
