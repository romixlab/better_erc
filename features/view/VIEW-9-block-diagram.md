---
id: VIEW-9
title: Block diagram
status: wip
summary: "The Blocks page: the whole design as black boxes with the harnesses between them, across linked boards."
code:
  - better_erc/src/workspace/query/blocks
  - erc_diagram/src
  - better_erc_app/src/views/blocks
  - docs/blocks.md
tests:
  - better_erc/tests/it/blocks.rs
  - better_erc/tests/it/blocks_reduce.rs
  - better_erc/tests/it/blocks_words.rs
  - better_erc_app/tests/it/blocks.rs
  - better_erc_app/tests/it/blocks_page.rs
related: [VIEW-7, VIEW-10, VIEW-12, VIEW-61, VIEW-62, TOOL-31]
---

Three levels: sheets as drawn; functions, an IC or connector with the passives, diodes and transistors that serve it, on
any sheet; parts. The same functions around one block are shown once with their count. A linked board is a frame.

A block has a kind (MCU, supply, connector, interface, sensor, memory, protection, other), a title (value and reference,
or the sheet's name) and a line of what it does when berc knows it. Its supplies are tags on it. It opens in place into
what it holds and closes again; its id is the same in every run.

A part that no block takes is listed as "Not in a block" with the reason.

At the functions level each sheet is a frame. A double click on it shows the sheet, and it folds to one box; above 40
blocks the sheets start folded. The lines of one kind to a folded sheet are one line. A single plain signal shows only
while one of its blocks is selected or under the pointer.

The panel has the level, the kinds of harness and the blocks by kind with their counts. The selection is shared with the
other views both ways. A double click on a block shows its part on the sheet.

Missing:

- fewer lines at the functions level with every sheet unfolded: a design with 80 blocks or more is a web, folded sheets are
  what makes it readable
- the dimming around a selection without a new layout: it is part of the diagram that `ve_diagram` compares
- a mark on a block that opens it
