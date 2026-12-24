---
id: VIEW-14
title: Power state view
status: done
summary: "Power state view: a click turns a switch, what goes down is grey with the reason on hover."
code:
  - better_erc_app/src/views/power/switch.rs
  - better_erc_app/src/views/power/diagram.rs
  - better_erc_app/src/views/sheets/layers/power.rs
related: [VIEW-7, VIEW-57, NET-29]
---

- A click on a switch turns that switch and keeps the others (NET-29).
- On the Sheets page a part without power in the chosen state is grey. One for which berc cannot tell has a dotted frame.
