---
id: LVL-12
title: Level shifter direction pin floating or set wrong
status: done
summary: Level shifter direction pin floating, or fixed against the signal's direction.
code:
  - erc_checks/src/lvl/lvl_12.rs
---

With fewer direction pins than channels, the part data tell which pins set a channel (`[[part.direction]]`).
