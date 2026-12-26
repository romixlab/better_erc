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

A load switch that stays closed while its input loses its source is reported as an estimate, unless a pin drives its enable: no key of a circuit says that a chip opens its switch at a reverse voltage.

A load switch or MOSFET array with a circuit (NET-33) is judged by the diode of its circuit, in each state by itself.
