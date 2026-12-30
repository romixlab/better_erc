---
id: SER-21
title: USB-UART bridge RTS/DTR drives reset directly, or is unused
status: wip
summary: USB-UART bridge RTS and DTR wired to boot and reset, or deliberately not.
code:
  - erc_checks/src/ser/ser_21.rs
  - erc_checks/src/ser/ser_21_circuit.rs
---

A channel of an FT2232H counts as a UART where its TXD and RXD meet the UART of an MCU.

Missing: PNP transistors and P-channel MOSFETs between the lines and the MCU, FTDI bridges other than the FT2232H whose
pin names lack RTS and DTR.
