---
id: NET-36
title: Pulls from circuits
status: wip
summary: "The internal pulls of a pin from the circuit of its chip, with the condition they are there on."
code:
  - erc_analysis/src/pins/circuit_pulls.rs
related:
  - VIEW-15
  - NET-33
---

A pull of a circuit also fills the `pull` key of its pin, which the checks read without its condition.

Missing: the checks do not ask for the condition of a pull; the 12 pulls in `erc_analysis/src/internal_pull.rs` are not in part files.
