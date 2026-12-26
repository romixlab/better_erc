---
id: BKF-10
title: Level shifter pull-ups feed an unpowered target
status: done
summary: Translator whose own pull-ups feed a target that is off.
code:
  - erc_checks/src/bkf/bkf_10.rs
---

A pull-up from a circuit (NET-36) counts only when its own condition is met from power-up; else the output enables by their names decide.
