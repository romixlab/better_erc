---
id: NET-39
title: Parts with the same designator
status: planned
summary: "Two parts with one designator, as a sheet used twice can give them, stay two parts with nets of their own."
code: []
related:
  - NET-1
  - NAME-12
---

The model has one part for each designator, because the units of a part share it. Two instances of a sheet can give their parts the same designators by mistake. KiCad exports the nets of both.

Missing: the second part. Its pins are taken for those of the first, so its nets have no pins and the checks do not see them. NAME-12 reports the repeated designators.
