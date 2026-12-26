---
id: VIEW-62
title: Blocks of the project file
status: wip
summary: "`[blocks]` in the project file names a block with its parts or sheets, kind and text, or hides one ([docs/project-file.md](docs/project-file.md))."
code:
  - erc_checks/src/project_file/blocks.rs
  - erc_checks/src/project_file/edit.rs
  - better_erc/src/workspace/query/blocks/own.rs
  - better_erc_app/src/views/blocks/own.rs
tests:
  - erc_checks/tests/project_file_edit.rs
  - better_erc/tests/it/blocks.rs
  - better_erc/tests/it/blocks_own.rs
  - better_erc_app/tests/it/blocks_own.rs
related: [VIEW-9, NET-29]
---

An entry records the value and footprint of each part it names. A part that has others now is told as a note, as is a
part or sheet that the design does not have. The parts of a hidden block are listed as "Not in a block".

The panel of the Blocks page names the selection, changes, hides and deletes a block, and confirms a changed part. A
linked board brings the blocks of its own project file; the project in front wins, and a note says so.

Missing:

- blocks of a board that is linked to a linked board
- a root sheet with children in a block of its own: `/` means the whole board
