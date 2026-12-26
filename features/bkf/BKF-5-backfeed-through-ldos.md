---
id: BKF-5
title: Backfeed through an LDO
status: wip
summary: Backfeed through an LDO.
code:
  - erc_checks/src/bkf/bkf_5.rs
  - erc_checks/src/bkf/circuit_paths.rs
---

Missing: an outside supply on a connector of a rail the board makes; regulators inside ICs.

The circuit of a regulator (NET-33) says whether its pass transistor has a diode back to the input. One without a circuit or part data is taken to have it.
