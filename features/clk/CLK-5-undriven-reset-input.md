---
id: CLK-5
title: No pull-up on a reset input
status: done
summary: Active-low reset input with no pull-up or driver.
code:
  - erc_checks/src/clk/clk_5.rs
---

Quiet when a part on the net pulls it up inside: by part data, or a known part such as the STM32H743.
