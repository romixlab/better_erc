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

Several pins and supplies can decide one switch, all of them or one of them. Each driver is then a switch of the product where it takes the rail off by itself.

A pass gate passes no more than the supply of its limit in the state. A protector passes nothing above the highest voltage it opens at, and between its lowest and its highest voltage the answer is "not known". The resistor on the board chooses the row of a table. A voltage that the project states for a state goes on through the switches that are closed at that voltage.

A protector that opens at a stated voltage takes the rail behind it down in that state, if nothing else feeds it. Where it may be open, the level of the rail is not known. A figure without a highest value never makes it surely open, one without a lowest value never surely closed.

Between two rails that each have a source, a switch feeds from either end by its condition. Its body diode is a feed only from the input to the output that the pins name; the other way it is a leak that the backfeed checks look for.

Missing: the voltages with everything on pass through a switch by its pin names, not by its circuit.
