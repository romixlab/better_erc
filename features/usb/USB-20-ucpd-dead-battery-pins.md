---
id: USB-20
title: STM32 UCPD dead-battery pins wired against the port role
status: done
summary: STM32 UCPD dead-battery pins wired against the port role.
code:
  - erc_checks/src/usb/usb_20.rs
  - erc_checks/src/conn/circuit_protect.rs
---

A port protector shows Rd as its circuit joins it, on its port side only. Where that is not known, the finding is a warning.
