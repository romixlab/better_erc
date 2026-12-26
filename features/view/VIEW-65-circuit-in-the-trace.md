---
id: VIEW-65
title: Circuit in the signal trace
status: done
summary: "A trace step through a chip says which element it takes, when that is closed, whether it conducts now, and the page."
code:
  - better_erc_app/src/views/trace/circuit.rs
related:
  - VIEW-15
---

The trace follows the design with every board attached. Where the state shown does not have a way, the step says "not
known".
