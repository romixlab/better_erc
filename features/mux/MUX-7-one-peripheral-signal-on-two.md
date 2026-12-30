---
id: MUX-7
title: Signal on two pins, or a shared peripheral used twice
status: wip
summary: One peripheral signal on two pins, two peripherals in use that exclude each other, or one in two roles.
code:
  - erc_checks/src/mux/mux_7.rs
  - erc_checks/src/mux/mux_7_roles.rs
---

Missing: DMA requests that two peripherals share on MCUs without a DMA multiplexer, timers whose channels double as another function.
