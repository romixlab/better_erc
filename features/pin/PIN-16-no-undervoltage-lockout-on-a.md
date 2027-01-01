---
id: PIN-16
title: No undervoltage lockout on an input whose source can sag
status: wip
summary: No undervoltage lockout on an input whose source can sag.
code:
  - erc_checks/src/pin/pin_16.rs
---

Missing: an input below the output on batteries other than lithium; enable hysteresis set by a current (LV14360); a supervisor on the output.
