---
id: BKF-4
title: Backfeed through the MOSFETs of a DC-DC converter
status: wip
summary: Backfeed through the MOSFETs of a DC-DC converter.
code:
  - erc_checks/src/bkf/bkf_4.rs
  - erc_checks/src/bkf/bkf_4_power_path.rs
  - erc_checks/src/bkf/circuit_paths.rs
---

Missing: an outside supply on a connector of a rail the board makes; an input that falls while the converter still switches.

A load switch or MOSFET array with a circuit (NET-33) is judged by the diode of its circuit, in each state by itself.
