---
id: RPT-32
title: One finding per drawing fault and sheet
status: done
summary: "The findings of one drawing check on a sheet are shown as one finding that lists its places."
code:
  - erc_checks/src/cause.rs
  - erc_checks/src/report/list.rs
  - better_erc_app/src/views/findings/block.rs
related: [RPT-28, RPT-29, DRAW-34, DRAW-36]
---

Each place keeps its fingerprint, waiver and baseline state, and JSON and SARIF carry it with `folded_into`. Errors and
waived findings are never folded. The counts leave the repeats out and the summary line says how many there are.
