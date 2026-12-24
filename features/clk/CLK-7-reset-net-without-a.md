---
id: CLK-7
title: No capacitor on a reset input
status: done
summary: Active-low reset net with no capacitor to ground.
code:
  - erc_checks/src/clk/clk_7.rs
---

`ITH/RUN` of a converter and a flash's `HOLD/RESET/IO3` on a controller's data line, with IO2
beside it, are no reset inputs.
