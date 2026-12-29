---
id: VIEW-67
title: 3D mouse in the app
status: wip
summary: "A 3D mouse moves and zooms the sheets, circuits and diagrams; its buttons open pie menus."
code:
  - better_erc_app/src/puck/mod.rs
  - erc_puck/src/lib.rs
  - paint_canvas/src/camera.rs
related:
  - VIEW-20
  - VIEW-33
  - VIEW-54
---

Missing: a try on the device.

- The puck moves one drawing at a time: the one under the pointer as it leaves rest, else the last one the pointer was on, else the largest. It stays with that one until it rests.
- A canvas takes part with one call in each frame, `puck::move_canvas` or `puck::move_diagram`. `puck::offer` puts a control of its page into the pie menu.
- A tap of the left button is the action `go.back`, of the right one `go.forward`. In a window without these actions the slots are off and say so.
- The settings have the page "3D mouse" with the state of the device, the mapping and Calibrate.
