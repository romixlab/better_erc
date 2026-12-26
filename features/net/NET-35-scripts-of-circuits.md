---
id: NET-35
title: Scripts of circuits
status: wip
summary: "A script says which pins of a chip are joined in each state, worked out once as a table under limits."
code:
  - circuit_script
  - erc_analysis/src/conduction/inner/rest.rs
related:
  - VIEW-15
  - NET-33
---

The reduction turns a table of answers into conditions of edges, and leaves out the pins that decide nothing.

Missing: the engine. A script is refused with the reason, and what it would say is not known.
