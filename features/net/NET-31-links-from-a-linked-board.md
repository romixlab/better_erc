---
id: NET-31
title: Links from a linked board
status: done
summary: "[parts.\"adapter/J1\"] in the host's project file links the board behind a linked board, to any depth."
code:
  - erc_checks/src/link/mod.rs
  - erc_checks/src/internals/apply.rs
  - erc_checks/src/conn/mated.rs
related: [NET-13, NET-29, CFG-11]
---

A linked board links on from its own connector. Its part is named with the board, `adapter/J1`, and its table takes the keys of a host part: `internals`, `map`, `mate`, `cable`, `pins`, `functions`.

Two connectors that name one instance, `dut@A:J401` and `dut@A:J501`, hold one board. It is detached with an adapter only when no other way reaches it. Boards that lead back to each other are refused with the circle named.

Only the host's project file links: a linked board's project file and the `Internals` fields on its schematic are not followed.

A finding on a board behind another points at the host part it is reached through. CONN-13, CONN-14 and CONN-21 judge each link, wherever it is.
