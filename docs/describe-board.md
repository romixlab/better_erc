# Describe your board

A schematic shows which pin is connected to which. It does not show how much current flows, how long a cable is, or how warm it gets in the housing. Many checks need such a fact, and until you state it they are listed under `Not run`. This page goes through the facts that matter on most boards, on the [demo board](start.md#get-the-demo-boards). [The project file](project-file.md) is the reference with every key.

All facts go into the *project file*, a text file beside the design and named after it: `sensor_node.berc.toml` beside `sensor_node.kicad_pro`. Commit it with the design.

## Which facts are worth stating

Ask the report. The lines under `Not run` name the key that each check needs:

<!-- berc:run fixed | berc check sensor_node --only PIN-10,RATE-8,ANA-18 | from Not run | to Notes | width 130 -->

```console
$ berc check sensor_node --only PIN-10,RATE-8,ANA-18
...
Not run
  PIN-10   needs project file: nets.current: no better_erc project file (CFG-2): it would set `nets.current` (the check looks at: …
  ANA-18   needs project file: connectors.cable_length: no better_erc project file (CFG-2): it would set `connectors.cable_length` …
  RATE-8   needs project file: intent.ambient: no better_erc project file (CFG-2): it would set `intent.ambient` (the check looks …
...
```

<!-- berc:run-end -->

One fact often enables many checks. These four do most of the work:

| Fact | Where | What it enables |
|---|---|---|
| The largest current of each supply | `[nets.NAME] current` | Fuses, connectors, shunts, inductors, tracks, and losses |
| The voltage of a net whose name does not say it | `[nets.NAME] voltage` | Ratings, signal levels, and everything about that rail |
| The temperature around the board | `[intent] ambient` | Operating ranges of parts, and the life of capacitors |
| The cables | `[connectors.REF] cable_length` | Protection of inputs and signals that leave the board |

## Supplies

better_erc takes the voltage of a rail from the converter that makes it, or from the name of the net, such as `+3V3`. A battery has no such name, and its voltage changes. State the range:

```toml
[nets.VBAT]
voltage = { min = 3.0, max = 4.2, nominal = 3.7 }
```

State the largest current for each supply that a connector, a fuse, or a converter feeds. An estimate is better than nothing, if it is on the high side:

```toml
[nets."+5V_FUSED"]
current = "500 mA"

[nets."+3V3"]
current = "300 mA"
```

## Connectors and cables

A connector with a cable meets plugging with power on, static discharge, and interference that a connector between two boards does not:

```toml
[connectors.J1]
cable_length = "2 m"
hot_plug = true
```

If the other side of a connector is a board of yours, [link the two boards](linked-boards.md) instead. Then better_erc knows what is there.

## What the board is for

The table `[intent]` holds facts about the product as a whole. The sensor node is fed by USB and works indoors:

```toml
[intent]
ambient = { min = 0, max = 50 }
power = ["usb"]
```

If the board is a first study, say `stage = "study"`. Findings about details that only matter in production then have a lower severity. No fact ever lowers a finding that can mean damage.

In the app, a right click on the tab of a project and "Board facts…" sets these keys.

## States

A product sleeps, runs from its battery, or has a board unplugged, and many mistakes show only then. Name the states that your product is used in:

```toml
[states.sleep]
description = "Firmware stops the sensors"
off = ["+3V3_SENS"]
```

The checks then run in this state too. [States of the product](project-file.md#states-of-the-product) explains what can be switched, and the [States page](app/power-states.md#choose-a-state) of the app lets you try it.

## Parts that the schematic does not explain

- A module or a fan on a pin header is a row of pins without a meaning. [Part internals](part-internals.md) gives each pin its role.
- A chip that better_erc does not know has no ratings and no pin functions. [Part facts](parts.md) brings in ratings by order code, and [the part database](part-database.md) explains how to describe a chip.

## Settings of a check

A limit that does not fit your board is a setting of its check. `berc explain` names the settings, and [Change how a check runs](project-file.md#change-how-a-check-runs) shows how to set one, lower a severity, or turn a check off. Turn a check off only when its question makes no sense on your board. If it is right in general and harmless in one place, [waive](waivers.md) that one finding.
