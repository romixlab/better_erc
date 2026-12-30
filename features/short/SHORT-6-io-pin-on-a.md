---
id: SHORT-6
title: Input shorted to ground or power without a resistor
status: wip
summary: Bidirectional or tri-state IC pin straight on a rail or ground; a warning on a power IC.
code:
  - erc_checks/src/short/short_6.rs
related: [NET-7]
---

Missing: input pins of FPGAs and of other parts with configurable IO that have no pin data (`NET-7`).
