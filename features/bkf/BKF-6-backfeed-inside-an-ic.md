---
id: BKF-6
title: Backfeed through a structure inside an IC
status: wip
summary: A diode, switch or resistor inside a chip that feeds one of its supplies from another while that one is off.
code:
  - erc_checks/src/bkf/bkf_6.rs
  - erc_checks/src/bkf/circuit_paths.rs
related:
  - NET-33
  - NET-34
---

A load switch, a transistor and a buck converter belong to BKF-4, a linear regulator to BKF-5, and a diode that conducts with both supplies on to SHORT-9.

A switch that is closed in every state is reported between two rails with a source each, but not one that a pin can open. The clamp diode of a signal pin on a rail belongs to BKF-7.

Missing: chips without a circuit, and rules on the order of supplies that a datasheet states without a diode.
