---
id: SER-9
title: RS-485 termination wrong for the node's place
status: done
summary: RS-485 termination wrong for the node's place.
code:
  - erc_checks/src/ser/ser_9.rs
---

On a bus that leaves the board, a single 60 Ω is a suggestion, and so is a fixed 120 Ω while the project does not state
the place (`bus_end`).
The bus pins are `A` and `B`, or `D+` and `D-` on a part without them.
A fixed termination with `bus_end = false` is a warning.
