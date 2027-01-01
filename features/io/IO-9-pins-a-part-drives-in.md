---
id: IO-9
title: Pull on a control input that the ROM bootloader overrides
status: wip
summary: "Pins a part drives in its non-firmware modes: ROM bootloader outputs against the level the board holds."
code:
  - erc_checks/src/io/io_9.rs
---

Missing: factory-test and fault states, MCUs without the ROM interfaces as part data (STM32F030, F070, F078, F101, F102, F105, F107 and other makers).
