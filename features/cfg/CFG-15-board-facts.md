---
id: CFG-15
title: Facts about the board
status: done
summary: "Stage, host board, power, leakage and mounting in [intent]: checks tone down or tighten by them, counted in every report."
code:
  - erc_checks/src/board_facts/mod.rs
  - erc_checks/src/project_file/stated_facts.rs
  - better_erc_app/src/panels/board_facts.rs
related: [CFG-1, CFG-2, CFG-12, CFG-14]
---

Each check states beside its code which facts it follows, what each does, why, and whether its findings can mean damage
(`Check::fact_rules`); its page is written from that. A finding goes down by one severity at most and names the facts.
An error, a finding that can mean damage and a severity set under `[checks]` are never lowered. LEAK-1, LEAK-4, LEAK-6
and LEAK-7 take their budget from `leakage`, else from `power`.

`prototype` and `product` are read, and no check follows them yet. The key `weight` comes with the first check that
reads it.
