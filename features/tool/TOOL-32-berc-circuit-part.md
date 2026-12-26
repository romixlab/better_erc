---
id: TOOL-32
title: berc circuit part
status: done
summary: "`berc circuit part` prints the circuit inside a part, and lists the parts that have one."
code:
  - berc/src/cli/circuit/part.rs
related:
  - VIEW-15
  - NET-32
---

`--project` adds the part files in `parts/` of a design; an entry there replaces the built-in one of its name. A mistake
in one of them goes to stderr. The shell completes the names, each with its part file.
