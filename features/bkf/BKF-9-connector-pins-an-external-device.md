---
id: BKF-9
title: Connector pin can feed an unpowered board
status: done
summary: Connector pins through which a device with its own supply feeds this board while it is off.
code:
  - erc_checks/src/bkf/bkf_9.rs
---

`own_supply` in the project file says for each connector whether its device has a supply of its own; without it a finding is
an estimate.
