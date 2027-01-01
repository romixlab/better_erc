---
id: NET-37
title: Fast nets
status: done
summary: "Clocks, differential pairs and bus groups of a board in one place, each with the reason it counts as fast and the limits of its interface."
code:
  - erc_analysis/src/fast.rs
  - erc_checks/src/ctx.rs
  - erc_checks/src/eth/eth_8.rs
related:
  - NET-28
  - NET-38
---

`Ctx::fast_nets` takes the lines of the recognised interfaces (NET-28), the outputs of clock parts, the pairs that the part data of Ethernet PHYs and transformers names, and the nets whose `speed` in the project file is 25 MHz or more. Of SPI, I2S and debug ports only the clock counts.

`Link::limits` gives impedance, skew and length of an interface, each with the document it is from. Where no document at hand sets a limit there is none.

A USB 2.0 pair has the limits of high speed: the board does not say which speed the port runs at.
