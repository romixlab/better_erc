---
id: VIEW-14
title: Power state view
status: wip
summary: "Power state view: a click on a switch shows a state, what goes down is grey with the reason on hover."
code:
  - better_erc_app/src/views/power/switch.rs
  - better_erc_app/src/views/power/diagram.rs
  - better_erc_app/src/views/sheets/layers/power.rs
related: [VIEW-7]
---

Missing: states with several switches open at once, which the analysis does not name.

- On the Sheets page a part without power in the chosen state is grey. One for which berc cannot tell has a dotted frame.
