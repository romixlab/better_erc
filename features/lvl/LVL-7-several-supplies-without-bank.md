---
id: LVL-7
title: Part with several power rails and no banks defined
status: done
summary: Part with power-input pins on several rails and no bank data.
code:
  - erc_checks/src/lvl/lvl_7.rs
---

Analog pins, and passive pins of no known use beside directed ones, need no stated supply.

Quiet on a part with an isolation barrier that has one supply per side.

Missing: two supplies on one side of a barrier whose other side has none.

Supplies that no digital line follows (analog, PLL, core, backup battery, regulator input) do not count as rails. A
rail the part makes itself counts only when its I/O supply is on it.
