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

`circuit_pulls` gives the pulls at a pin, also one behind an inner node with a switch or a diode in series. `pulled_to` says whether the circuit pulls a pin to a side in a power state: yes, no, or not known. DBG-7 asks it for an enable pin that is left open.

A pull of a circuit also fills the `pull` key of its pin, which the other checks read without its condition. The permanent pulls of parts without a circuit are `pull` keys in their part files.

Missing: the other checks that read `pull` do not ask for its condition. A pull to a supply that is made inside the part and has no pin, such as CEC_B of the TPD12S016, is no pull here.
