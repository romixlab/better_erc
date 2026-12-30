---
id: IO-5
title: Fault under the known default state of an IO pin
status: wip
summary: The faults of `IO-4` where the project or the part data states what each port does until firmware runs.
code:
  - erc_checks/src/io/io_5.rs
  - erc_checks/src/io/io_default.rs
related: [IO-4, NET-9]
---

Missing: a multiplexer or analog switch that joins two voltage levels, a half bridge with both transistors on, shift registers with random outputs, the reset states of STM32 ports as part data.
