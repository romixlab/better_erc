---
id: TOOL-31
title: Block diagram on the command line
status: wip
summary: "`berc blocks`: the block diagram of a design as text or JSON, the same as on the Blocks page of the app."
code:
  - better_erc/src/blocks.rs
  - better_erc/src/blocks/text.rs
  - berc/src/cli/blocks.rs
  - docs/blocks.md
tests:
  - berc/tests/cli/blocks.rs
related: [VIEW-9, VIEW-61]
---

`--level` chooses what a block stands for, `--open` opens a block by its title or id, and `--supplies` lists the supplies
between blocks too. `--harnesses` lists every harness with its nets. The app saves the picture as SVG from its Blocks page.

Missing:

- SVG from `berc blocks`: `ve_diagram` measures and lays out with egui, and `berc` never depends on egui; it waits for the
  model, layout and SVG of `ve_diagram` in a crate without egui
