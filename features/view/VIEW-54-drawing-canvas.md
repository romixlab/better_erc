---
id: VIEW-54
title: Canvas for large drawings
status: done
summary: The crate paint_canvas shows display lists in egui on its own GPU device, with pan, zoom and fit.
code:
  - paint_canvas/src/lib.rs
related:
  - VIEW-13
  - VIEW-53
---
- Each layer has a texture and is drawn again only when it is another layer or the camera moved. Nothing repaints while nothing moves.
- egui draws between and over the layers, and widgets can be placed at a point of the drawing.
- `drawn` counts how often each layer was drawn and how long the last time took.
