---
id: VIEW-62
title: Blocks of the project file
status: wip
summary: "`[blocks]` in the project file names a block with its parts or sheets, kind and text, or hides one ([docs/project-file.md](docs/project-file.md))."
code:
  - erc_checks/src/project_file/blocks.rs
  - erc_checks/src/project_file/edit.rs
  - better_erc/src/workspace/query/blocks/own.rs
tests:
  - erc_checks/tests/project_file_edit.rs
  - better_erc/tests/it/blocks.rs
related: [VIEW-9, NET-29]
---

An entry records the value and footprint of each part it names. A part that has others now is told as a note, as is a
part or sheet that the design does not have. The parts of a hidden block are listed as "Not in a block".

Missing:

- the page's own controls that name, change and hide a block
