---
id: DRV-9
title: Relay without a flyback diode
status: done
summary: Relay coil with no flyback protection.
code:
  - erc_checks/src/drv/drv_9.rs
  - erc_checks/src/drv/relay_coil.rs
---

The coil's pins come from the part data, else the symbol's drawing, else the pin names. A relay whose coil none of them tells gets one warning, not an error per switched contact.
