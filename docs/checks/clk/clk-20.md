# `CLK-20` Crystal line led to a connector

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1, NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The two lines of each fitted crystal on the oscillator of an IC, and the connectors on them.

**What it catches.** A crystal line that also goes to a header or another connector, directly or over fitted 0 Ω links.

**Why it matters.** The oscillator works with a few microamperes and a load capacitance of some picofarads. The track to a header, its pins and a cable add capacitance and pick up noise. The crystal then runs off frequency, starts late or does not start. A 32.768 kHz crystal reacts most, because its oscillator is the weakest.

**Example.** A breakout board leads every pin of its MCU to the header row, including the two pins with the 32.768 kHz crystal. The clock runs on the bare board and stops as soon as the board sits in a breadboard.

**How to check.** From both lines of the crystal, better_erc (`erc_checks/src/clk/clk_20.rs`) follows up to two links in a row: 0 Ω resistors, closed jumpers, ferrite beads and resistors of up to `link_max` (1 kΩ). A connector pin there is a finding. `link_max` is a chosen value. It includes the drive resistor of a crystal, whose far side is still the oscillator's output.

A link that is not fitted keeps the connector off the crystal and is the right way to have the option. Test points are not reported. A crystal without an IC on its lines is not judged, because its oscillator is on another board.

**Fix.** Keep the lines of the crystal off connectors. To use the pins as GPIOs on a build without the crystal, lead them over 0 Ω links beside the crystal, and fit either the links or the crystal.

**References.** ST AN2867 *Oscillator design guide*, layout guidelines for the crystal lines.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-20"]`, or for one run with `--set CLK-20.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-20.link_max` | 1000 ohm | the largest resistor in series with a crystal line that the line is followed through: a larger one keeps the wire behind it away from the oscillator |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-20` reports on it.

### `clk-20_crystal_on_connector`

```text
  warning    CLK-20 #yhc    a line of crystal Y1 also leads to J1.1 (Pin_1) and J1.2 (Pin_2): the wire and what is plugged in load the oscillator, which may start badly or run off frequency
                            part Y1, pin J1.1, pin J1.2
                            related: net /LSE1_IN, net /LSE1_OUT
                            fix: keep the crystal's lines off connectors; to have the pins there as an option, lead them over 0 Ω links beside the crystal that stay unfitted
  warning    CLK-20 #qvk    a line of crystal Y2 also leads to J2.1 (Pin_1) and J2.2 (Pin_2) over R1 and R2: the wire and what is plugged in load the oscillator, which may start badly or run off frequency
                            part Y2, pin J2.1, pin J2.2
                            related: net /HDR2_1, net /HDR2_2, part R1, part R2
                            fix: keep the crystal's lines off connectors; to have the pins there as an option, lead them over 0 Ω links beside the crystal that stay unfitted
  warning    CLK-20 #vwz    a line of crystal Y3 also leads to J3.1 (Pin_1) over R3: the wire and what is plugged in load the oscillator, which may start badly or run off frequency
                            part Y3, pin J3.1
                            related: net /HSE3_OUT, part R3
                            fix: keep the crystal's lines off connectors; to have the pins there as an option, lead them over 0 Ω links beside the crystal that stay unfitted
```

<!-- berc:generated-end -->
