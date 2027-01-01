# `DRV-22` Parallel LEDs share one resistor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following. **Folds in:** [`DRV-17`](drv-17.md).

<!-- berc:facts-end -->

**Looks at.** LEDs, and strings of LEDs in series, between the same two nets and the same way round, and the one resistor or constant-current output that sets the current of all of them together.

**What it catches.** Two or more LEDs or strings in parallel behind one resistor or one current output. Nothing divides the current between them: the string with the lowest forward voltage takes most of it.

**Why it matters.** The current of an LED rises steeply with its voltage, and the forward voltage differs from part to part by a few hundred millivolts within one data sheet. So one LED is bright and the others stay dim. The bright one also warms up, its forward voltage falls, and it takes still more. With indicators this is only ugly. With power LEDs the first one fails, and then the next one takes its current.

**Example.** Four white indicator LEDs on one 47 Ω resistor. One of them has a forward voltage of 2.9 V, the others 3.2 V, and it carries nearly the whole current.

**How to check.** LEDs of the same direction between the same two nets form a group. From both ends of the group the way is followed through transistors, switches, fuses, ferrites and other groups in series, up to the first resistor or constant-current output. Where the current branches on the way, nothing is reported. Not reported either: two LEDs the opposite way round, LEDs with a resistor each, and the LEDs of one package, which come from one batch, unless they differ in colour. LEDs without any limit are `DRV-17`'s.

The finding is a suggestion. From a shared current of `warn_current` (0.1 A, a chosen value) it is a warning. The current is the one the project file states for a net of the LEDs (`current` under `[nets]`), or the one a resistor between two known voltages lets through.

**Fix.** A resistor of its own for each LED or string. Or put the LEDs in series and raise the supply, so that all carry the same current.

**References.** EasyEDA schematic checklist, C-IND-04; Wikipedia, *LED circuit* (LEDs in parallel).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-22"]`, or for one run with `--set DRV-22.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-22.warn_current` | 0.1 A | the shared current from which the finding is a warning: an LED that takes most of it may overheat |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-22` reports on it.

### `drv-22_parallel_leds`

```text
  suggestion DRV-22 #q6p    D10, D11, D12 and D13 share R3 side by side: the LED with the lowest forward voltage takes most of the current and is the brightest and the hottest
                            part D10, part D11, part D12, part D13
                            related: net /LAD_A, net /LAD_B, net GND, part R3
                            fix: a resistor of its own for each LED or string, or the LEDs in series from a higher voltage
  suggestion DRV-22 #gmf    D1 and D2 share R1 side by side: the LED with the lowest forward voltage takes most of the current and is the brightest and the hottest
                            part D1, part D2
                            related: net /PAIR_A, net GND, part R1
                            shared current = 9.7 mA (5 V across the LEDs and R1) (derived what the resistor lets through at the lowest forward voltage)
                            fix: a resistor of its own for each LED or string, or the LEDs in series from a higher voltage
                            input in1:6a2967c74fca0c73
  suggestion DRV-22 #jdb    D3, D4, D5 and D6 share R2 side by side: the string with the lowest forward voltage takes most of the current and is the brightest and the hottest
                            part D3, part D4, part D5, part D6
                            related: net /STR_A, net GND, part R2
                            shared current = 17.9 mA (12 V across the LEDs and R2) (derived what the resistor lets through at the lowest forward voltage)
                            fix: a resistor of its own for each LED or string, or the LEDs in series from a higher voltage
                            input in1:1ee7a82fb234a60c
  suggestion DRV-22 #rja    D7, D8 and D9 share the one current of U1 side by side: the LED with the lowest forward voltage takes most of the current and is the brightest and the hottest
                            part D7, part D8, part D9
                            related: net /CC_OUT, net GND, part U1
                            fix: a resistor of its own for each LED or string, or the LEDs in series from a higher voltage
```

DRV-22 also fires on the test schematics of other checks: `rate-10_led_current`.

<!-- berc:generated-end -->
