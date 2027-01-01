# Linked boards

A product is often more than one board, such as a main board with a display on a cable. Each board has a KiCad project of its own, and checked alone each looks wrong in some places and right in others: the display board has an I2C bus without pull-ups, because they are on the main board, and nobody sees that two devices on the two boards share an address.

A *link* tells better_erc which connectors plug into each other. It then reads both schematics and checks them together as one system. A pull-up on the main board counts for the bus on the display board, a rail that the main board feeds through the connector has its source, and a wire that shorts the rails of two boards shows as a short.

## Link the two demo boards

In the [demo](start.md#get-the-demo-boards), the connector J3 of the sensor node goes to the connector J1 of the display board. Alone, the display board gets an error:

<!-- berc:run drawn | berc check display_board --only I2C-1 | from I2C - | to Notes -->

```console
$ berc check display_board --only I2C-1
...
I2C - I2C
  error      I2C-1 #rpd     I2C bus /I2C: no pull-ups on SCL and SDA
                            net /I2C_SCL, net /I2C_SDA
                            fix: one pull-up pair per bus segment, to the IO rail of the devices on it
...
```

<!-- berc:run-end -->

The sensor node is the *host*: the board that you check, whose project file holds the link. Add these lines to `sensor_node/sensor_node.berc.toml`:

```toml
[internals.display]
schematic = "../display_board/display_board.kicad_sch"

[parts.J3]
internals = "display:J1"
```

The first table gives the other board a name and a path. The second one says that J3 plugs into the connector J1 of that board. Now the two are one design:

<!-- berc:run linked | berc check sensor_node --only I2C-1,I2C-5 | to Notes -->

```console
$ berc check sensor_node --only I2C-1,I2C-5
sensor_node (kicad: 4 sheets, 29 parts, 45 nets)
display (kicad: 1 sheets, 11 parts, 9 nets)

I2C - I2C
  error      I2C-5 #mf0     U4 (OPT4060DTSR) and display/U2 (INA226AIDGSR) answer at the same address 0x44 on I2C bus /Microcontroller/I2C
                            part U4, part display/U2
                            related: net /Microcontroller/I2C_SCL = display/I2C_SCL, net /Microcontroller/I2C_SDA = display/I2C_SDA, pin U4.2, pin display/U2.1, pin display/U2.2
                            U4 address = 0x44 (ADDR low, SBASA67 table 8-6 p. 19) (partdb builtin:ti/opt4060.toml OPT4060)
                            display/U2 address = 0x44 (A0 low, A1 high, SBOS547C table 6-2 p. 18) (partdb builtin:ti/ina226.toml INA226)
                            fix: another strap setting, a part with another address, a multiplexer or a second bus
...
```

<!-- berc:run-end -->

The missing pull-ups are no longer reported, because the bus has those of the sensor node. But a new error appears that neither board has alone: the light sensor U4 and the current monitor `display/U2` answer at the same address. The pin A1 of the monitor is at 3.3 V; at ground, the monitor has the address 0x40, and the finding goes away.

In the app, the [Boards page](app/boards.md#link-two-open-projects) writes such a link for you.

## How the pins meet

Pin 1 of the host connector meets pin 1 of the other connector, pin 2 meets pin 2, and so on:

```mermaid
flowchart LR
    subgraph node["sensor_node, J3"]
        a1["1: +3V3"]
        a2["2: I2C_SCL"]
        a3["3: I2C_SDA"]
        a4["4: BL_PWM"]
        a5["5: GND"]
    end
    subgraph display["display_board, J1"]
        b1["1: +3V3"]
        b2["2: I2C_SCL"]
        b3["3: I2C_SDA"]
        b4["4: BL_PWM"]
        b5["5: GND"]
    end
    a1 --- b1
    a2 --- b2
    a3 --- b3
    a4 --- b4
    a5 --- b5
```

Not every pair of connectors does that. Two boards mounted face to face reverse the order, a flat cable can reverse it too, and a USB-C plug fits both ways. [Pair the pins](part-internals.md#pair-the-pins) and the sections after it have a setting for each. `CONN-13`, `CONN-14`, and `CONN-21` report a link where a supply meets ground, or where SDA meets SCL.

## Say where the other board is

A linked board is an entry under `[internals.NAME]` with a path instead of pins. `project` names a directory holding a KiCad project, and `schematic` names one schematic file. Both paths are relative to the project directory and may lead out of it, as `../sensor` does:

```toml
[internals.sensor]
project = "../sensor"
description = "Sensor board with its own 3.3 V regulator"

[internals.probe]
schematic = "boards/probe.kicad_sch"
```

The board you check is the host board. Its connector names the linked board and the connector on that board that it mates with: `Internals = sensor:J1` says that this connector mates with connector `J1` of the sensor board. The connector is required, because a link pairs the pins of two connectors. Each link makes its own copy of the linked board, so two connectors that both name `sensor` need an instance name each: `sensor@A:J1` and `sensor@B:J1`.

## How the checks see linked boards

better_erc joins the boards into one board for the electrical checks. Two rules keep the boards apart where they should be:

- Nets join only through mated pins. A net named `INT` on the host and a net named `INT` on the sensor board stay two nets unless a pin of the header carries them.
- Parts and nets of a linked board carry its name: part `sensor/U1`, net `sensor/+3V3`. A joined net lists the names of all its parts, host first: `+3V3 = sensor/+3V3`.

Electrical checks, such as the rail, decoupling, I2C and short checks, run once on the joined boards. Drawing, library, BOM and naming checks run on each board on its own, because each board has its own sheets and its own BOM. Each finding names the board it belongs to, or the host board when its items lie on several boards.

A linked board's sheets belong to another project, so an editor of the host project cannot mark them. A finding that names items of a linked board also points at the host part the board is linked through: the connector whose `Internals` names it, or the needle part for a board placed on needles ([below](#boards-on-a-test-fixture)). The KiCad fork puts the finding's marker on that part, and its message names the linked board's items as `sensor/U1`. With several connectors or needles, the finding points at those on its nets, else at the first.

The two connectors of a link are a join between boards, not an edge of the system. Power and protection checks do not treat their pins as places where power or signals enter: the supply of the sensor board comes from the host's regulator, not from its header.

## What the linked board's own file says

A linked board brings the files that lie beside it. better_erc reads its [project file](project-file.md), its part files, and its `parts.lock.toml`, as a check of that board by itself does. What the file states about nets, parts, connectors, and pins holds on that board, and so do its settings and the checks it turns off. A voltage that the sensor board states for its `+3V3` therefore also holds on the joined net `+3V3 = sensor/+3V3`.

The host's file goes first. When both files state the same fact about a joined net or a linked part, the host's value holds. To state a fact about a linked part or net in the host's file, use its name on the joined boards:

```toml
[parts."sensor/U1"]
value = "TMP117"
```

Two stated voltages that cannot both hold on a joined net are listed as a note of the kind `link`. The note names both files, both values, and the value that is used.

Links and states in the linked board's file are not read, because they describe a product of which that board is the host. A setting of a check, such as a threshold, applies to the checks that run on each board alone. The checks on the joined boards use the host's settings.

## Findings a linked board has by itself

A linked board often has findings of its own that have nothing to do with the host. To keep them apart, better_erc also checks each linked board by itself, with its own files. A finding that is there too is counted for that board and is not listed:

```text
sensor: 6 errors, 40 warnings of its own; check it by itself
```

The report lists the rest: every finding with a part or net of the host, every finding on a net that crosses a link, and every finding that the linked board does not have by itself. An open input of the sensor board that only the host leaves open is one of those. A ground that is a ground on every board it joins does not count as crossing a link: a sensor pin wrongly tied to it is the sensor board's own fault.

The findings of a linked board by itself do not fail the run, are not new against a baseline, and are not in the totals of the summary. `berc check --linked` lists them too. The JSON report always has them, marked with `linked_own`, and the counts are in the summary of the board. On the Findings page of the app, "Linked boards" in the toolbar shows them.

## Check the product without a board

A board that plugs in can also be unplugged. The [states of the product](project-file.md#states-of-the-product) say so, and the checks then run with the display board and without it:

```toml
[states.no_display]
description = "The display board is unplugged"
detached = ["display"]
```

`berc states` shows what can be switched, and which states the checks run in:

<!-- berc:run linked | berc states sensor_node -->

```console
$ berc states sensor_node
States the checks run in
  Off         J1 absent
  All on      nothing changed
  no_display  display detached  The display board is unplugged

Switches
  board:display  11 parts (--all names them)
  source:J1      takes down +3V3 = display/+3V3, +5V_FUSED, +5V_USB; 5 parts (--all names them)
```

<!-- berc:run-end -->

## Link on from a linked board

An adapter often sits between the host and the board behind it. Its own connectors link on the same way: name the part with its board, in quotes because of the slash. The table takes the same keys as one of a host part, `internals`, `map`, `mate`, `cable`, `pins` and `functions`:

```toml
[parts.J1]
internals = "adapter:J9"

[parts."adapter/J1"]
internals = "dut:J1"
map = "reversed"
```

Only the project file of the board you check links. A linked board's own project file and the `Internals` fields on its schematic are not followed, because they speak of that board's project.

Links go on to any depth, but not in a circle: when the boards behind `dut` lead back to `adapter`, the project file is refused with the boards of the circle.

Two connectors that name the same instance hold one board. Here a device under test sits between two adapters:

```toml
[parts.J1]
internals = "adapter@left:J9"

[parts.J2]
internals = "adapter@right:J9"

[parts."adapter@left/J1"]
internals = "dut@A:J401"

[parts."adapter@right/J1"]
internals = "dut@A:J501"
```

Detach one adapter in a [state](project-file.md#states-of-the-product), and the device stays on the other; with both detached it is gone too. A finding on the device points at the host part it is reached through.

## Boards on a test fixture

The needles of a test fixture touch a board at positions, not through a connector. [Place a board on a fixture's needles](part-internals.md#place-a-board-on-a-fixtures-needles) describes that link.
