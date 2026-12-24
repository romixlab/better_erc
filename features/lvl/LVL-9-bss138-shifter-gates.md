---
id: LVL-9
title: Discrete translator with a wrong gate reference
status: done
summary: BSS138-pair shifter gates on no rail or above the low side.
code:
  - erc_checks/src/lvl/lvl_9.rs
---

A P-channel pair with its gates on a signal is a switch in the lines and is left out; with its gates
on ground it is reported.
