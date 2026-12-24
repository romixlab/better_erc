---
id: PAS-17
title: Large MLCC across a battery without flex-safe termination
status: wip
summary: Large ceramic capacitor with stiff terminations across a battery or an unfused input.
code:
  - erc_checks/src/pas/pas_17.rs
---

Missing: primary cells, inputs whose source limits its own current; a lithium pack counts only if BAT-1 sees no protection.
