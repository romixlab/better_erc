---
id: RAIL-19
title: Analog supply on the digital rail without a filter
status: done
summary: Analog supply pin on the digital supply net with no filter.
code:
  - erc_checks/src/rail/rail_19.rs
---

Supply pins of op-amps, voltage references and ICs with analog signals only do not count as digital.
