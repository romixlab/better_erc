---
id: NET-8
title: Power states
status: wip
summary: "Power states: which rails are on in each state, which parts are powered."
code:
  - erc_analysis/src/power_states.rs
  - erc_analysis/src/power_states
related: [NET-29]
---

Works out which rails are on for any set of absent sources and supplies that are off, with the reason. A regulator that lost its bias supply is off in it. A part whose supplies are all off drives no enable: the pulls on the line decide, and without a pull the rail is unknown.

A link or a diode passes on that its rail is on, and a link its voltage. A rail that the schematic does not tell about is unknown.

The states themselves, their names and the selector are NET-29 and APP-9.

Missing: the levels of signal nets.
