---
id: IO-11
title: MOSFET gate without a pull
status: done
summary: MOSFET gate with no pull to the off level.
code:
  - erc_checks/src/io/io_11.rs
---

A gate that a resistor holds at the on level is on by default: a suggestion for a P-channel switch, a
warning for an N-channel one.
The source of a P-channel switch in a signal line sits at the rails of the line's pull-ups at most, on both
sides of the switch.
