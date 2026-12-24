---
id: VIEW-57
title: States page
status: wip
summary: "States page: the switches of the product, what each takes down, every rail in the state now, and the named states side by side."
code:
  - better_erc_app/src/views/states
related: [NET-29, APP-9, VIEW-14]
---

A state is the set of switches that are not in their usual position. The empty set is Everything on.

- The switches stand in three groups. Boards: a linked board attached or detached. Sources: a connector or a battery
  present or absent. Supplies: a driver on or off, with the rails it switches together.
- A row of a switch says its position and the rails and parts it takes down. A click changes it, and the others stay.
- A switch without effect says which other one took its supply away already.
- Every rail in the state now is on, off with the reason, or unknown with the reason. A click on a rail or a part
  selects it in every view.
- A table shows the rails in Everything on and in each named state.
- The switches as they are now are saved as a named state, with a name and a description. A named state is changed and
  removed in the same dialog. The project file keeps it as `[states.NAME]`.

Missing: until the first full check of the change.
