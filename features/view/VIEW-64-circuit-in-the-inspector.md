---
id: VIEW-64
title: Circuit in the inspector
status: wip
summary: "The picture and the ways inside a chip in the inspector, with condition, page and whether each conducts."
code:
  - better_erc/src/workspace/query/facts/circuit.rs
  - better_erc_app/src/panels/inspector/circuit.rs
  - better_erc_app/src/views/circuit/mod.rs
  - better_erc_app/src/views/circuit/picture.rs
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

In the inspector the picture is laid out for the width of the panel, with its text at the size of small text and as high
as that needs. Equal channels are drawn once for each state they are in. The ways are in a list of their own below it,
which folds when it is long.

"Open large" shows the circuit in a tile of its own, "Chip circuit". It takes the layout that is the largest in the
tile's shape, follows the selected chip and the state shown, and keeps the last chip while something else is selected.
A circuit too high for the tile starts at its top at the size of small text; "Fit" shows all of it.
