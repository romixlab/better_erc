# Answer a finding

A finding has one of three answers. You correct the design, you tell better_erc a fact that it could not know, or you accept the finding for this board and say why. This page gives one of each on the demo board of [the first check](../start.md). Run the commands in the folder `examples`.

## Correct the design

`RAIL-2` says that the resistors R3 and R4 set the converter to 3.9 V. The converter holds its feedback pin at 0.8 V, so its output is 0.8 V · (1 + R3 / R4). With 470 kΩ and 120 kΩ that is 3.93 V. With 150 kΩ for R4 it is 3.31 V. A note on the sheet `USB and power` says the same: the 120 kΩ is the mistake.

1. Open `sensor_node/sensor_node.kicad_pro` in KiCad, and then the sheet `USB and power`.
2. Change the value of R4 to `150k`, and its field `Mpn`, which holds the part number to order, to `RC0402FR-07150KL`.
3. Save, and run the two checks again:

<!-- berc:run fixed | berc check sensor_node --only RAIL-2,RATE-11 -->

```console
$ berc check sensor_node --only RAIL-2,RATE-11
sensor_node (kicad: 4 sheets, 29 parts, 45 nets)

Notes
  coverage sensor_node: part classes: 28 of 29 parts have a class from the library symbol or its description (1 by designator prefix, assumed; 0 unknown); checks ran on those

0 errors, 0 warnings, 0 suggestions, 0 info, 0 candidates · checks: 2 ran, 0 not run, 1 planned · 300 ms
```

<!-- berc:run-end -->

Without KiCad you can open `sensor_node/power.kicad_sch` in a text editor and replace `120k` with `150k` and `120KL` with `150KL`. Each is there once.

The two findings of `RATE-11` are gone as well. They said that the microcontroller and the light sensor get more than they stand, and that was a consequence of the wrong resistor.

## State what the schematic does not say

`PIN-10` checks that a resettable fuse holds the current of the board. The report had it under `Not run`, because no drawing says how much current flows. You state it in the *project file*. This is a text file in the [TOML format](https://toml.io) beside the design and named after it, here `sensor_node/sensor_node.berc.toml`.

Say that the board and its display draw 500 mA at most. Create the file with these lines:

```toml
[nets."+5V_FUSED"]
current = "500 mA"
```

`+5V_FUSED` is the net behind the fuse F1. Now the check has what it needs:

<!-- berc:run stated | berc check sensor_node --only PIN-10 -->

```console
$ berc check sensor_node --only PIN-10
sensor_node (kicad: 4 sheets, 29 parts, 45 nets)

Notes
  coverage sensor_node: part classes: 28 of 29 parts have a class from the library symbol or its description (1 by designator prefix, assumed; 0 unknown); checks ran on those

0 errors, 0 warnings, 0 suggestions, 0 info, 0 candidates · checks: 1 ran, 0 not run, 1 planned · 300 ms
```

<!-- berc:run-end -->

`1 ran` and no finding: the fuse holds 500 mA. A current of `"1500 mA"` in the file would bring a finding. Commit the project file with the design, because it is part of what you know about the board. [The project file](../project-file.md) lists everything it can say.

A check can also have a limit that does not fit your board. `I2C-6` warns about an I2C bus that leaves the board on a cable, and takes a connector with a contact pitch over 0.8 mm for a cable connector. The cable to the display is 5 cm long and stays in the housing. So raise the limit to the pitch of this connector:

```toml
[checks."I2C-6"]
max_fine_pitch = 1.25
```

`berc explain I2C-6` names the settings of the check.

## Accept a finding, and say why

`PIN-3` says that both connectors hand out the 3.3 V supply without a current limit, so a short circuit on a cable stops the whole board. That is true. On this board both connectors are inside a closed housing, and you decide that the risk is small. Then you *waive* the finding: you accept it for this board, with your reason.

```sh
berc waive sensor_node '#zk0' --reason "Both connectors are inside the closed housing"
```

`berc waive` adds the waiver to the project file, with your name from git and the date. The finding is still in the report, marked `[waived]`, and it no longer counts:

<!-- berc:run waived | berc check sensor_node --only PIN-3 | from PIN - | to Notes -->

```console
$ berc check sensor_node --only PIN-3
...
PIN - Power input and output protection
  warning    PIN-3 #zk0     J2.1 (Pin_1) and J3.1 (Pin_1) hand +3V3 out to the connectors directly: a short there pulls down the rail U3 and U4 run from [waived]
                            net +3V3, pin J2.1, pin J3.1
                            related: part U3, part U4
                            fix: a current-limited load switch or eFuse per output (TPS2553, TPS25947 class) with its fault output read by the MCU, or a separate regulator for the outputs
                            waived by Jane Doe on 2027-01-01: Both connectors are inside the closed housing
...
```

<!-- berc:run-end -->

Waive only what is right as it is. A reason such as "known" helps nobody in a year; say what makes the finding harmless on this board. [Waivers](../waivers.md) explains how a waiver ends, either on a day you choose or when a value that the finding rests on changes.

## Now your own board

Run `berc check` in the folder of your own project. A first report can have many findings. This order works well:

1. Look at the errors first, and read the facts of each before you believe it.
2. State the facts that the lines under `Not run` ask for, where they matter on your board. [Describe your board](../describe-board.md) goes through them.
3. Go through the warnings and suggestions, and correct or waive each.
4. Leave the findings about drawing style for the end.

If a board is already in production and you want to see only what changes from now on, [a baseline](../ci.md) hides the findings it has today.

The [desktop app](../app/index.md) shows the same findings beside the sheets, and can write waivers and many facts to the project file for you.
