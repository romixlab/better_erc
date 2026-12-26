---
id: USB-7
title: More than one Rd or Rp on a CC line
status: done
summary: More than one Rd or Rp on a CC line.
code:
  - erc_checks/src/usb/usb_7.rs
  - erc_checks/src/conn/circuit_protect.rs
---

The Rd that a port protector shows without a supply counts beside a fixed Rd on its port side. Where its condition is not known, the finding is a warning.
