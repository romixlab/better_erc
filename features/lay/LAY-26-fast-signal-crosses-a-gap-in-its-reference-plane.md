---
id: LAY-26
title: Fast signal crosses a gap in its reference plane
status: wip
summary: Fast signal crosses a gap in its reference plane.
code:
  - erc_checks/src/lay/lay_26.rs
related:
  - NET-37
  - NET-38
  - LAY-4
---

Missing: a track that leaves its plane for good, such as at the edge of the plane.

The example for the checks LAY-27 to LAY-47: it takes the nets from `Ctx::fast_nets`, the geometry from `Ctx::copper`, and leaves a net out with a note where a zone has no current fill.
