---
id: NET-35
title: Scripts of circuits
status: wip
summary: "A script says which pins of a chip are joined in each state, worked out once as a table under limits."
code:
  - circuit_script
  - erc_parts/src/db/circuit/check.rs
  - erc_analysis/src/conduction/inner/rest.rs
related:
  - VIEW-15
  - NET-33
---

`reads()` of a script names the pins that decide, and `rest(pin)` says for one state of them which pins are joined. It is asked once for every state when the circuit of the part is read, so no analysis runs a script. The engine is `sw_script_engine` of Scopewright: Rhai with limits, and no files, network or clock. Steps, states, pairs in one answer and the size of the table have named limits in `circuit_script`. A script that reaches one gives an error with the reason, and what it would say is not known.

Only scripts of part files built into berc run. One from a file of the project is refused with the reason: the engine does not bound the memory of all its values together. TMUX1108 is the built-in part with a script.

The reduction turns the table into conditions of edges. It names a pin only in the states where the pin decides.

Missing: a process of its own with a memory limit, in which the script of a project could run. A script gives no resistance, and it is not given the `values` of the circuit.
