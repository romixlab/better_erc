---
id: VIEW-64
title: Circuit in the inspector
status: wip
summary: "The picture and the ways inside a chip in the inspector, with condition, page and whether each conducts."
code:
  - better_erc/src/workspace/query/facts/circuit.rs
  - better_erc_app/src/panels/inspector/circuit.rs
  - better_erc_app/src/panels/inspector/circuit/picture.rs
related:
  - VIEW-15
  - VIEW-63
  - APP-9
---

A part shows the picture (VIEW-63) above the list. Each element is shown by its own condition: a
switch is open also while a current passes through its body diode, and of several contacts in a row each has its own
state. Only the channels whose pins the part has are drawn. A pin shows only its own ways, without a picture.

An open way says what keeps it open, for example `EN is not high`. A click on the page opens the datasheet in the mx3
library, at its first page: the library takes no page number. A chip without a circuit has one line; its hover
text names the entry and the file that would hold it.

Missing: the picture opens fitted to the panel, so at the panel's default width its names are too small to read until the person zooms in or widens the panel.
