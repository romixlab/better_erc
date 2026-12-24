---
id: MUX-1
title: Bus signal on a pin named for another signal
status: done
summary: Interface signal on a pin named for another (SCL and SDA, TX and TX).
code:
  - erc_checks/src/mux/mux_1.rs
---

UART pins count by what they do on the net: TXD of a CAN transceiver or Ethernet PHY is an input. USB pairs that a
setting of a part exchanges are one warning per part; a port with one line wrong stays an error.
