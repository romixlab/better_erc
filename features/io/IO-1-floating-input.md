---
id: IO-1
title: Input pin without a drive source
status: done
summary: Input pins on a net nothing drives.
code:
  - erc_checks/src/io/io_1.rs
---

Quiet when a part on the net has a pull inside: by part data, part internals or the known-parts table. IO-6 and IO-10 read the same nets.
