---
id: IO-16
title: Pull-up and pull-down both on one net
status: done
summary: Signal net with both a pull-up and a pull-down.
code:
  - erc_checks/src/io/io_16.rs
---

Quiet on dividers that measure a supply: a rail above every reader's supply, or one of unknown voltage from a connector
that supplies no reader, also not through a ferrite or a fuse.
