---
id: IO-4
title: Fault under an assumed default state of an IO pin
status: wip
summary: Two supplies on one rail, or two outputs on one line, while every port is high-Z.
code:
  - erc_checks/src/io/io_4.rs
  - erc_checks/src/io/io_default.rs
related: [IO-5, NET-9]
---

Missing: a multiplexer or analog switch that joins two voltage levels, a half bridge with both transistors on, shift registers with random outputs, the reset states of STM32 ports as part data.
