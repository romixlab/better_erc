---
id: ANA-26
title: Signal beyond the supply of an analog switch or mux
status: wip
summary: Signal on an analog switch or mux pin beyond the switch's supply.
code:
  - erc_checks/src/ana/ana_26.rs
  - erc_checks/src/conn/circuit_protect.rs
related: [NET-10]
---

With a circuit, the ends of the contacts are the channels, and a diode from a channel to a supply pin says which supply counts.

Missing: the part's absolute maximum from part data (no fact key yet), NET-10 beyond one resistor.
