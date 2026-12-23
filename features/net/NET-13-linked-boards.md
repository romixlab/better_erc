---
id: NET-13
title: Linked boards
status: wip
summary: "Multi-board: boards linked through connectors, checked as one system, findings mapped back to their boards ([docs/part-internals.md](docs/part-internals.md))."
code:
  - erc_checks/src/link
  - erc_checks/src/needles
  - erc_model/src/system
tests:
  - test_schematics/cases/tests/linked_split.rs
related: [CONN-14]
---

Mate families (`usb-c`, `unkeyed`), flat cables (CONN-14) and position links for pogo needles are in. Findings on a
linked board point at the host part linking it, where KiCad marks them. A joined rail takes its voltage from the first
member that names one, the host's first; RAIL-3 reports members that name different ones.
The joined system lists every board's net behind each of its nets (`SystemMap::members`).

A test splits every test schematic into two linked boards and lists the findings only the whole board has; those that
are right are in `linked_split.toml` beside it, each with its reason. Missing: that list, from the first run.
