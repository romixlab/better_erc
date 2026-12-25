---
id: IMP-22
title: SPICE netlists
status: done
summary: SPICE `.subckt` with `.model`, `.param`, includes and behavioural sources as circuits, ngspice syntax first.
code:
  - circuit_spice/src/build.rs
  - circuit_spice/src/element.rs
  - circuit_spice/src/controlled.rs
  - circuit_spice/src/function.rs
related:
  - NET-32
---

Each `.subckt` becomes a circuit of NET-32. What is not understood is a note with file and line. Files are read only within
the folder given, with limits on size, includes and nesting.

`.func` is put into the expressions that call it, `POLY` becomes an expression, `TABLE` the function `table`, `LAPLACE` a
source with a transfer function, and `W` a switch that senses a current.

Missing: `.if`, `FREQ` sources, lossy lines, the courses `EXP` and `SFFM`; PSpice and LTspice syntax where it differs from ngspice.
