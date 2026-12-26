---
id: CONN-1
title: No protection on a line to a connector
status: done
summary: No protection on a line to a connector.
code:
  - erc_checks/src/conn/conn_1.rs
  - erc_checks/src/conn/circuit_protect.rs
---

A chip with a circuit protects a line by a clamp to ground, or by a switch that watches that line. One that faces the other way does not count.
