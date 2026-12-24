---
id: RAIL-12
title: Conversion ratio out of reach at the switching frequency
status: done
summary: Conversion ratio out of reach at the switching frequency.
code:
  - erc_checks/src/rail/rail_12.rs
---

The lowest VBUS is 4.75 V for USB Type-C (`usb_c_vbus_min`) and 4.40 V for older or unknown connectors (`usb_vbus_min`).
