---
id: MEM-10
title: DDR RESET_n or CKE without a defined level at power-up
status: wip
summary: DDR RESET or CKE line with no pull-down.
code:
  - erc_checks/src/mem/mem_10.rs
related: [CFG-2]
---

Missing: controller pins the project marks as driven low from power-up (`CFG-2`).
