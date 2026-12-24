---
id: NET-5
title: Power structure
status: wip
summary: "Power structure: rails and grounds, converters with their enables and outputs, rail voltages with what set them, the parts each rail feeds."
code:
  - erc_analysis/src/power.rs
  - erc_analysis/src/power_tree.rs
  - erc_analysis/src/feed.rs
related: [NET-8]
---

Missing: power states (`NET-8`), charger output voltages, fixed outputs of multi-channel and inverting converters, discrete FET switches as converters.

A voltage behind another word (`DATA_5V`, `FAN_12V`) makes a rail only with something on the net that says so: a power
symbol, a supply pin, a converter output, a bulk capacitor to ground (4.7 µF or more, a chosen value, or polarized), or a
part that passes a rail on (a resistor up to 100 Ω, one channel of a high-side transistor; a jumper or switch only where
the net goes to a connector and no IC). Else the voltage is kept as the level of the signal. A joined net of linked
boards takes its voltage from the first member that names one, the host's first.

`PWR` or `POWER` beside a switch's word (`PWR_SWITCH`, `POWER_BTN`) needs the same backing: it may be the signal of a button.
A power pin alone makes no rail of a net without a power name where the pin is connected to nothing, is one of a charge
pump's two pins on a flying capacitor, or is a connector's output into the AC input of a diode bridge.
