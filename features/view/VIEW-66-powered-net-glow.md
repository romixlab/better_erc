---
id: VIEW-66
title: Glow of nets with power
status: done
summary: "Nets that are on glow on the Sheets page, and charge moves along their wires from the source to the loads."
code:
  - erc_analysis/src/power_states/ways.rs
  - better_erc/src/workspace/query/sheet_power.rs
  - better_erc_app/src/views/sheets/layers/powered.rs
  - better_erc_app/src/views/sheets/layers/glow.rs
  - better_erc_app/src/views/sheets/layers/charge.rs
related: [VIEW-13, VIEW-14, VIEW-57, NET-8, NET-29]
---

- The state is the one chosen in the bottom bar. A net that is on glows, one in doubt has a dashed line, one that is off has nothing.
- The direction comes from the power states, not from a simulation. A label or a power symbol is the source on a sheet that the rail enters there.
- In a loop and between two sources nothing moves.
- The speed is the same on every net and says nothing about the current.
- Two settings turn the glow and the movement off. The window is drawn continuously only while a net with movement is in view.
- Missing: a speed that follows the current, once currents are known.
