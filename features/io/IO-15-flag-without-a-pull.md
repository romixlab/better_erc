---
id: IO-15
title: Open-drain interrupt or fault output without a pull-up
status: done
summary: Open-drain interrupt, fault or power-good flag with no pull-up.
code:
  - erc_checks/src/io/io_15.rs
---

Quiet when a part on the net pulls it up inside, and on a flag that only test points share.
