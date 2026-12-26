---
id: DRV-9
title: Relay without a flyback diode
status: done
summary: Relay coil with no flyback protection.
code:
  - erc_checks/src/drv/drv_9.rs
  - erc_checks/src/drv/relay_coil.rs
  - erc_checks/src/conn/circuit_protect.rs
---

The diodes of a driver array and a clamp to ground inside the driver count by its circuit. A diode to a rail below the coil's supply does not, nor one to any rail for a coil with its other end on ground. Where a voltage is not known, the finding is a warning.

The coil's pins come from the part data, else the symbol's drawing, else the pin names. A relay whose coil none of them tells gets one warning, not an error per switched contact.
