---
id: NAME-4
title: UART nets not named by both ends
status: wip
summary: UART nets named by one end, or joining two TX or two RX pins.
code:
  - erc_checks/src/name/name_4.rs
related: [NET-12]
---

Missing: two outputs or two inputs at pins named by their port only, on a net named by both ends.
