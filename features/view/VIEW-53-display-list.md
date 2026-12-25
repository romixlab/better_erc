---
id: VIEW-53
title: Display list for drawings
status: done
summary: The crate paint_list describes a drawing as shapes, texts and placed fragments; paint_vello draws it on the GPU or the CPU.
code:
  - paint_list/src/lib.rs
  - paint_vello/src/lib.rs
related:
  - VIEW-13
  - VIEW-54
---
- `paint_list` knows no backend, no egui and no crate of this repo. Its coordinates are the drawing's own, so one list serves every zoom.
- A fragment is drawn once and placed many times, as a library symbol is. It has versions for small sizes, without texts or as a box.
- A picture made of pixels has smaller copies of itself, so that it is smooth from far away. Its longest side is 8192 pixels.
- Lines have a least width in pixels, and texts a least height, below which they are left out.
- `Index` finds the items of a place or a frame, for drawing only what shows and for hit tests.
- `paint_vello` has two backends behind the trait `Backend`: vello_gpu for the screen, vello_cpu for tests without a GPU.
- Both crates need Rust 1.96, which parley sets. The `berc` CLI does not depend on them and keeps the workspace's version.
