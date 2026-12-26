# `IO-6` High-impedance net that acts as a touch button

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1, NET-10 |

**Data it needs:** graph, part classes, rails, signal following. **Folds in:** [`IO-1`](io-1.md).

<!-- berc:facts-end -->

**Looks at.** Connectivity, pin types.

**What it catches.** A high-impedance input net that reaches something a finger, a cable or a probe can touch: a connector, a test pad, a button or a long trace, with no pull and no driver.

**Why it matters.** A floating input with a few pF to the outside world is a capacitive touch sensor: touching the connector, bringing a hand close, or ESD flips the level. The bug reports read "the board resets when I touch it".

**Example.** A header pin `EXT_TRIG` wired straight to an MCU input with only a 100 Ω series resistor: with no cable plugged, a finger near the header triggers acquisitions.

**How to check.** `IO-1` nets that reach a connector, test point or switch part (`IMP-1` part classes), directly or over one series resistor, ferrite, jumper or sense pin of a shunt (`NET-10`). A net that a pull inside a part holds (by the part database or part internals) is left out, as in `IO-1`.

**Fix.** A pull (10-100 kΩ) on the board side, and ESD protection if it leaves the enclosure.

**References.** SCBA004E §1; AN4899 §6.1 (noise on unconnected inputs).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only IO-6` reports on it.

### `io-6_internal_pull_up`

<div class="berc-sheet" markdown>
![The test schematic io-6_internal_pull_up](../../assets/schematics/io-6_internal_pull_up.svg#only-light){ width="1326" }
![The test schematic io-6_internal_pull_up](../../assets/schematics/io-6_internal_pull_up-dark.svg#only-dark){ width="1326" }
</div>

```text
  warning    IO-6 #y25      U2.1 (ID) on /ID_B float and TP2 can touch the net: a touch sensor, it flips with a finger or ESD (also IO-1)
                            net /ID_B, pin U2.1
                            related: part TP2
                            fix: a pull (10-100 kΩ) on the board side, and ESD protection where it leaves the enclosure
```

### `io-6_touch_inputs`

<div class="berc-sheet" markdown>
![The test schematic io-6_touch_inputs](../../assets/schematics/io-6_touch_inputs.svg#only-light){ width="2162" }
![The test schematic io-6_touch_inputs](../../assets/schematics/io-6_touch_inputs-dark.svg#only-dark){ width="2162" }
</div>

```text
  warning    IO-6 #4d5      U1.5 (A3) on /TOUCH_FAR float and TP3 can touch the net: a touch sensor, it flips with a finger or ESD (also IO-1)
                            net /TOUCH_FAR, pin U1.5
                            related: part TP3
                            fix: a pull (10-100 kΩ) on the board side, and ESD protection where it leaves the enclosure
  warning    IO-6 #qcy      U1.3 (A1) on /TOUCH_TP float and TP1 can touch the net: a touch sensor, it flips with a finger or ESD (also IO-1)
                            net /TOUCH_TP, pin U1.3
                            related: part TP1
                            fix: a pull (10-100 kΩ) on the board side, and ESD protection where it leaves the enclosure
```

IO-6 also fires on the test schematics of other checks: `draw-40_carried_cluster`, `mem-6_emmc_supply_and_reset`, `rail-17_open_mode_pins`, `short-12_pair_halves_tied`.

<!-- berc:generated-end -->
