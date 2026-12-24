---
id: IO-9
title: Pull on a control input that the ROM bootloader overrides
status: wip
summary: "Pins a part drives in its non-firmware modes: ROM bootloader outputs against the level the board holds."
code:
  - erc_checks/src/io/io_9.rs
---

Missing: contention with another output, factory-test and fault states, inputs without a pull, MCUs other than STM32G0B1, G0C1, G474, H725 and H743.
