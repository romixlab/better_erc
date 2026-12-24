---
id: NET-29
title: States of the product
status: done
summary: "States as sets of switches: linked boards detached, sources absent, supplies off; the checks run in the listed ones."
code:
  - erc_checks/src/states.rs
  - erc_checks/src/engine.rs
  - erc_checks/src/project_file/states.rs
  - better_erc/src/states.rs
  - better_erc/src/workspace/states.rs
  - better_erc/src/workspace/product.rs
  - better_erc/src/workspace/switches.rs
  - berc/src/cli/states.rs
related: [NET-8, SEQ-10, APP-9, VIEW-57]
---

A state is the set of switches that are not in their usual position. A switch is a linked board, a connector or battery that brings power, or a supply. Its key survives an edit of the schematic: `board:display`, `source:J1`, `supply:+3V3_SENS`. Rails that always go off together are one switch.

Any combination can be looked at. Every rail that is off names the switches that take it down. A switch without effect names the one that already took its supply.

A detached board leaves the system: its parts, supplies and pull-ups are gone, the connector to it is open, and the boards linked through it go too.

The checks run in the listed states: Off, All on, and each `[states.NAME]` of the project file. A finding names the states it holds in. WIRE, TEST and DBG checks judge the product with every board attached, so a detached board adds none; only DBG-21 and DBG-22 look for the pulls that left with it. SEQ-10 names the switches that no listed state changes.

`berc states` lists the switches and states and writes the project file. `berc check` and `berc calc` take `--state` with a name or switches.
