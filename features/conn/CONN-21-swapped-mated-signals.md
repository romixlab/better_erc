---
id: CONN-21
title: Mating pair joins two different signals
status: done
summary: Mated pins of linked boards that join two different signals of one interface, or a signal and ground beside its own pin.
code:
  - erc_checks/src/conn/conn_21.rs
  - erc_checks/src/conn/mated.rs
related:
  - CONN-13
  - SER-1
  - VIEW-10
---

Net names decide: SCL and SDA, D+ and D-, CANH and CANL, SPI's lines. TX on TX is left to SER-1, which reads the pins.
A signal on ground counts only where the other connector has that signal on another pin.
