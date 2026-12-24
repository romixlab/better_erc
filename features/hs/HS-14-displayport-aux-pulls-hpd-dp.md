---
id: HS-14
title: DisplayPort AUX, HPD or DP_PWR wired wrong
status: wip
summary: "DisplayPort source: the AUX pulls and their side of the capacitors, hot plug detect, DP_PWR, and the adaptor detect of a dual-mode port."
code:
  - erc_checks/src/hs/hs_14.rs
---

Missing: DDC pull-ups of dual-mode ports; DP++ claimed on a native-only source; DP_PWR unfed or joined to another source.
