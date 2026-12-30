---
id: USB-18
title: CC or SBU protection clamps in range or loads the line
status: wip
summary: CC or SBU protection clamps in range or loads the line.
code:
  - erc_checks/src/usb/usb_18.rs
  - erc_checks/src/conn/circuit_protect.rs
---

A chip's clamp has the voltage of its circuit. A port protector that may open below VCONN, on a CC line that carries it, is a finding.

Missing: a chip's clamp whose circuit states no lowest voltage; snapback; `cc_capacitance` of controllers other than a UCPD, and totals below 200 pF at those and at a UCPD beside a fixed Rd or Rp.
