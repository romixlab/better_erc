---
id: SEQ-9
title: Rail not discharged at power-off for a part that needs it
status: wip
summary: Rail not discharged at power-off for a part that needs it.
code:
  - erc_checks/src/seq/seq_9.rs
---

Missing: parts without `power_off_volts`, load switches without a circuit or `output_discharge`, the current of the loads.

A resistor to ground in a circuit (NET-33) counts while its switch is off in the state.
