---
id: USB-14
title: USB hub straps or VBUS detect not per the datasheet
status: wip
summary: USB hub straps or VBUS detect not per the datasheet.
code:
  - erc_checks/src/usb/usb_14.rs
  - erc_checks/src/usb/hub_modes.rs
---

Missing: `[part.usb_hub]` data for hubs other than USB2512B, USB2513B and USB2514B; a fault flag of a power switch that is active high at an active-low overcurrent input.
