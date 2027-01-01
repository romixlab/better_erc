---
id: IO-4
title: Fault under an assumed default state of an IO pin
status: done
summary: Two supplies on one rail, two outputs on one line, or a half bridge on, while every port is high-Z.
code:
  - erc_checks/src/io/io_4.rs
  - erc_checks/src/io/io_default.rs
  - erc_checks/src/io/io_joined.rs
related: [IO-5, NET-9]
---
