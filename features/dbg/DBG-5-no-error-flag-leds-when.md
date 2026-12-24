---
id: DBG-5
title: No LED on an error flag that reaches no IO
status: done
summary: No LED on an error flag that reaches no IO.
code:
  - erc_checks/src/dbg/dbg_5.rs
---

- An output named `OCP` is a fault output; an input or passive pin of that name sets a threshold and is none.
- The pin key `fault_output` in the part data goes before the name: `true` makes any pin a fault output, such as
  `DIAG`, and `false` takes a pin out.
