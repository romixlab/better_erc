---
id: SEQ-1
title: Power sequence that causes faults at power on or off
status: wip
summary: One candidate per board lists the supplies that start in any order and the parts that take both.
code:
  - erc_checks/src/seq/seq_1.rs
related: [SEQ-7, NET-8]
---

Missing: the order at power-off, the ramp time of each rail.
