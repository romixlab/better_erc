# The project file

Read when a net, a connector, a margin or a check needs a setting.

<!-- berc:from page project-file.md -->

A design says a lot about itself, but not everything a review needs. It may not say what voltage a net carries, how much margin a part must keep below its rating, or that a check should run differently on this board. The project file holds these facts beside the design, committed with it, so a CI run, another computer and a reviewer all see the same ones.

## A first project file

The project file is a TOML file named after the design: `board.berc.toml` beside `board.kicad_pro`. If no such file exists, better_erc reads `berc.toml` in the same directory instead. For a design opened from another file, such as a `.kicad_sch` or a netlist, the name is that file's name without its extension.

A common first entry is the voltage of a net whose name does not say it:

```toml
[nets.VBAT]
voltage = { min = 3.0, max = 4.2, nominal = 3.7 }
```

With this, the checks that compare ratings or levels against a rail voltage can run on `VBAT`. `berc check`, `berc place-fields` and `berc waive` read the file each time they open the design.

## What goes in it

| Table | What it holds |
|---|---|
| `[nets]` | the voltage, current, kind, speed, sleep level, impedance, source resistance, trickle charge, braking energy, and load of a net |
| `[states]` | the [states of the product](https://berc.vhrd.tech/book/project-file/#states-of-the-product), such as sleep or without the display board, that the checks run in |
| `[blocks]` | the [blocks of the block diagram](https://berc.vhrd.tech/book/project-file/#name-the-blocks-of-the-diagram) |
| `[intent]` | [what kind of board it is](https://berc.vhrd.tech/book/project-file/#say-what-kind-of-board-it-is), and what the design is for: its ambient temperature, environment, isolation voltage, field updates, timekeeping, sound, debouncing, and life |
| `[connectors]` | what a connector meets: its cable, hot plugging, ratings, self-test, and battery polarity |
| `[derating]` | how far below its rating a part must work |
| `[checks]` | checks to skip, severities and thresholds |
| `[drawing]`, `[grounds]`, `[i2c]`, `[libraries]` | settings shared by several checks and tools |
| `[report]` | the units messages are written in |
| `[parts]` | where the parts snapshot lives; pin roles of a part, see [Part internals](https://berc.vhrd.tech/book/part-internals/); the [RGMII delay](https://berc.vhrd.tech/book/project-file/#say-who-delays-the-rgmii-clocks) of an Ethernet PHY; the [functions of its pins](https://berc.vhrd.tech/book/project-file/#say-what-a-pin-does), and [what holds their lines](https://berc.vhrd.tech/book/project-file/#say-what-holds-a-line-from-inside-a-part) |
| `[functions]` | what the [pins of an IC](https://berc.vhrd.tech/book/project-file/#say-what-a-pin-does) do, by part number |
| `[internals]` | connector pinouts and modules of your own, see [Part internals](https://berc.vhrd.tech/book/part-internals/), and boards linked to this one, see [Linked boards](https://berc.vhrd.tech/book/linked-boards/) |
| `[bends]`, `[stiffeners]` | where a [flex board bends](https://berc.vhrd.tech/book/project-file/#say-where-a-flex-board-bends), and where something stiffens it |
| `[[waiver]]` | findings accepted on this design, see [Waivers](https://berc.vhrd.tech/book/waivers/) |

Datasheet facts of your own parts go in separate files, see [Part files of the project](https://berc.vhrd.tech/book/project-file/#part-files-of-the-project).

The sections below take them one at a time.

## Give a net its voltage

Each net gets a table under `[nets]`, keyed by the net's name as the schematic has it. Quote a name that holds anything other than letters, digits, `_` and `-`, such as `"+3V3"` or `"/I2C/SDA"`.

`voltage` is one value in volts, or a range:

| Form | Meaning |
|---|---|
| `voltage = 3.3` | the net is at 3.3 V |
| `voltage = { min = 3.0, max = 4.2, nominal = 3.7 }` | the net moves between `min` and `max`; checks compute with `nominal` |
| `voltage = { min = 9, max = 36 }` | a range without a nominal value; a check that needs one value falls back on the net name |

A net with a voltage counts as a rail in the power analysis. When the voltage is 0 V and the name reads as a ground, it counts as a ground instead.

The project file's voltage ranks above the one the name gives (`+3V3` reads as 3.3 V). Both are kept, and a finding names the source it used, such as `nets."+3V3".voltage`. A net name that no board has is listed as a note in the report.

## Give a net its current, kind, and speed

A voltage does not say how much current a net carries, where its power comes from, or how fast its signal is. The same `[nets]` table states these facts, each on its own or beside a voltage:

```toml
[nets.VIN]
voltage = { min = 9, max = 36 }
current = "1.5 A"
kind = "external"

[nets."/SPI/SCK"]
speed = "5M"

[nets.SENSOR_INT]
sleep = "low"

[nets.USB_DP]
impedance = "90 Ω"
```

| Key | Value |
|---|---|
| `current` | the largest current the net carries: a number in amperes, or a text with its unit, such as `"500 mA"` |
| `kind` | `battery`, `usb`, `external` (power from outside the board), or `analog` (a signal that noise and leakage matter on) |
| `speed` | the clock or bit rate of the signal: a number in hertz, or a text such as `"400k"`, `"5 MHz"`, or `"2 Mbit/s"` |
| `sleep` | `low` or `high`: the level the net is held at while the design sleeps |
| `impedance` | the controlled impedance of the trace: a number in ohms, or a text such as `"50 Ω"`. For a line of a differential pair, the impedance of the pair |
| `trickle_charge` | `true` on the net of a battery that another supply charges on purpose with no charger, such as through a diode and a resistor |
| `braking_energy` | the energy that a motor or a coil gives back into this supply when it stops: a number in joules, or a text such as `"2.5 J"` |
| `load` | what takes its current from this net: `resistive`, `inductive`, `motor`, or `lamp` (a filament). [DRV-25](https://berc.vhrd.tech/book/checks/drv/drv-25/) chooses the rating of a relay contact by it |
| `source_resistance` | the resistance of what feeds the net, such as a battery with its contacts or a supply with its cable, there and back: a number in ohms, or a text such as `"150 mΩ"` |
| `bidirectional` | `true` when the current through the net flows both ways, as on a battery that the board charges; `false` when it flows one way only, whatever the circuit allows |
| `rise_time` | how long the edges of the signal take at its driver: a number in seconds, or a text such as `"1.5 ns"`. [LAY-43](https://berc.vhrd.tech/book/checks/lay/lay-43/), [LAY-44](https://berc.vhrd.tech/book/checks/lay/lay-44/), and [LAY-45](https://berc.vhrd.tech/book/checks/lay/lay-45/) compare the length of the track with it |

A net of the kind `battery`, `usb`, or `external` counts as a rail even without a voltage, unless its name reads as a ground. A current, a speed, a rise time, a sleep level, an impedance, a trickle charge, a direction of the current, a source resistance, a braking energy, a load, or the kind `analog` does not make a net a rail.

In a text, `M` is mega and `m` is milli. A speed below 1 Hz is refused, so `"5m"` written for `"5M"` does not pass unnoticed.

## Say what the design is for

Some limits depend on where the product works, which no schematic shows. The `[intent]` table states it:

```toml
[intent]
ambient = { min = -20, max = 60 }
isolation_voltage = "1500 V"
field_updatable = true
keeps_time = true
environment = ["industrial", "sulfur"]
debounce = "software"
life_years = 10
```

| Key | Value |
|---|---|
| `ambient` | the range of temperatures around the board, in °C, with both `min` and `max` |
| `isolation_voltage` | the voltage an isolation barrier must hold, in volts RMS |
| `isolation_working_voltage` | the voltage that stands across an isolation barrier all the time, in volts RMS, such as the mains |
| `field_updatable` | `true` when the firmware is updated after the product has shipped |
| `keeps_time` | `true` when the product must know the time of day, also after its power was off |
| `environment` | where the product works, as a list: `automotive` (in a road vehicle), `industrial` (in a plant, a machine or outdoors), `sulfur` (sulfur compounds in the air, as near rubber, engines, sewage or livestock), or `vibration`. An empty list, `[]`, states that none of them applies |
| `audio` | `true` when the product records or plays sound, or stands where a noise of its own is heard |
| `debounce` | `hardware` when the firmware counts on a filter at each button, `software` when it filters the contacts itself |
| `life_years` | how many years the product must work, powered all the time: a number above 0 |

No key has a default. A check that needs one you have not set is listed as not run, with the key it needs.

## Say what kind of board it is

A board for a study, a module on a host board and a product on a battery need different things from the same checks. Five more keys of `[intent]` say what the board is. They do not depend on each other, so set each one that is true:

```toml
[intent]
stage = "study"
host_board = true
power = ["battery", "usb"]
leakage = "very_low"
mounting = "smd_tht_connectors"
```

| Key | Value | What it changes |
|---|---|---|
| `stage` | `study`, `prototype`, or `product` | `study`: findings about the count of different parts, part numbers, and conveniences are one severity lower. `prototype` and `product` change nothing today |
| `host_board` | `true` when another board supplies, drives, and protects this one, else `false` | `true`: missing protection, reset parts, and drivers are one severity lower at the connectors to the host |
| `power` | every source the board can have, as a list: `battery`, `solar`, `mains` (also through an adapter), `usb`, `external` (another supply that is always there), or `host` | the current the leakage checks accept |
| `leakage` | `very_low` or `normal` | the current the leakage checks accept, whatever `power` says. With `very_low` on a board with a `battery`, a missing LED on a rail is one severity lower |
| `mounting` | `smd`, `smd_tht_connectors` (surface mount parts, with through-hole connectors), or `tht` | the mix of mounting types is one severity lower in [BOM-3](https://berc.vhrd.tech/book/checks/bom/bom-3/). A part mounted another way than stated is a finding |

No key has a default, and a key that is not set changes nothing. The page of each check that follows a fact says which one, what it does, and why.

- **No finding goes away.** A finding that a fact lowers says so: `(warning without host_board = true)`. The summary counts these findings for each fact.
- **Damage keeps its severity.** No fact lowers an error, or a finding that can mean damage. `mains` changes only the leakage checks, never one about isolation or safety.
- **`[checks]` wins.** A severity or a limit that you set for a check holds, whatever the facts say.
- **Each linked board has its own facts**, in its own project file. The connector that a linked board plugs into is judged with the real parts on both sides, so `host_board` does nothing there.

The checks have to guess which connectors go to the host. They leave out USB, HDMI, Ethernet, barrel, D-sub, card and coaxial connectors, terminal blocks, connectors with a cable, `hot_plug`, or `own_supply = false` (a passive part) under `[connectors]`, battery connectors, and connectors for a debug probe. When one or more of the connectors that remain bring power in, only those count, so a connector for a sensor or for a board below this one is left out too.

When the design contradicts a fact, the notes of the report say so. Examples are `mounting = "smd"` on a board with through-hole parts, and `host_board = true` on a board with no connector that can go to a host.

In the app, right-click the tab of a project and pick "Board facts…" to set these keys.

## Say what a connector meets

A connector symbol does not show the cable that plugs into it or what the contacts can carry. Each connector gets a table under `[connectors]`, keyed by its reference:

```toml
[connectors.J1]
cable_length = "2 m"
hot_plug = true
contact_current = "3 A"
rated_voltage = "60 V"
bus_end = true
bus_nodes = 32
```

| Key | Value |
|---|---|
| `cable_length` | the length of the cable: a number in metres, or a text in `m`, `cm`, or `mm`; 0 for a connector that mates without a cable |
| `hot_plug` | `true` when the connector is plugged with the power on |
| `contact_current` | the current each contact is rated for: a number in amperes, or a text with its unit |
| `rated_voltage` | the voltage the connector is rated for: a number in volts, or a text with its unit |
| `usb_role` | `device`, `host`, or `otg`: what a USB port is on the bus |
| `usb_uses` | what a Type-C port carries, as a list: `usb2`, `usb3`, `alternate_mode` (DisplayPort, Thunderbolt, USB4), or `sideband` (a protocol of your own on SBU) |
| `bus_end` | `true` when this board is an end of the bus the connector carries, such as CAN or RS-485; `false` when it sits in the middle |
| `bus_nodes` | how many nodes the bus the connector carries has at most, this board among them: a whole number from 1 |
| `self_test` | `true` when a production test or the firmware tests every pin with a loopback plug, as on a harness connector |
| `positive_pin` | the pin of a battery connector that the positive terminal of your packs meets, as text: `"1"` |
| `own_supply` | `true` when the device on the connector has a supply of its own and may be on while this board is off; `false` when it is a passive part, such as a sensor element, or gets its supply from this board another way |
| `opening` | `up`, `down`, `left`, or `right`: the side of the connector that the plug goes in at, as the footprint is drawn in its library, before it is turned or put on the back |

## Say who delays the RGMII clocks

An RGMII link needs a delay of about 2 ns between each clock and its data. The MAC, the PHY, or a longer clock trace provides it, and only one of them. Write which one in the table of the PHY under `[parts]`:

```toml
[parts.U4]
rgmii_delay = "phy"

[parts.U5]
rgmii_delay = { tx = "mac", rx = "phy" }
```

`tx` is the direction from the MAC to the PHY (`GTX_CLK`), `rx` the one from the PHY to the MAC (`RX_CLK`). Each is `mac`, `phy`, or `trace`; one word alone stands for both directions. On Linux, `phy-mode = "rgmii-id"` in the devicetree asks the PHY for both delays, `"rgmii-txid"` and `"rgmii-rxid"` for one. [ETH-2](https://berc.vhrd.tech/book/checks/eth/eth-2/) compares the answer with the straps of the PHY.

## Say what holds a line from inside a part

A schematic does not show a pull that firmware turns on inside a controller, nor a controller pin that is low as soon as it has power. State them for the pins of the controller:

```toml
[parts.U1.holds]
PA0 = "pull_up"
DDR_CKE = "low"
```

The key is the number or the name of the pin, as for [the functions of pins](https://berc.vhrd.tech/book/project-file/#say-what-a-pin-does).

| Value | Meaning |
|---|---|
| `pull_up`, `pull_down` | firmware turns on the pull inside the part before it reads the pin; nothing holds the line until then |
| `low`, `high` | the part holds the line at this level from power-up on, before any firmware runs |

[MEM-3](https://berc.vhrd.tech/book/checks/mem/mem-3/) takes a stated pull for the pull that a card-detect or write-protect switch needs. [MEM-10](https://berc.vhrd.tech/book/checks/mem/mem-10/) takes `low` for the pull-down on the reset or clock enable of a DRAM.

For a card socket, state the level at its detect contact that firmware takes as a card. [MEM-5](https://berc.vhrd.tech/book/checks/mem/mem-5/) compares it with the switch of the socket:

```toml
[parts.J3]
card_present = "low"
```

## Say what a pin does

The checks read what a pin of an IC does from its name, the alternate function chosen on the symbol, and the part data: `EN` is an enable input, and `~{RESET}` is a reset that is active low. A name such as `GPIO0` or `P3` says nothing, and a name can also mislead. State the function yourself for these pins. It goes before everything the checks read automatically, and every check, `berc part`, and the app use it.

State it for one part under `[parts.REF.functions]`, or for every part of a part number under `[functions."PART NUMBER"]`:

```toml
[parts.U4.functions]
GPIO0 = "power_good"
12 = { function = "enable", active = "low" }

[functions."TPS6213*"]
PG = "power_good"
```

The key is the number or the name of the pin. A number goes first, and a name matches without regard to case and to the overbar, so `RESET` finds `~{RESET}`. A name that several pins share means all of them.

The value is a function from the table below. Some functions have an active level: the level at which the pin does what its name says. Without `active`, the function has the usual level from the table, whatever the pin's name says. Write `active = "low"` or `active = "high"` for the other one.

A part number is matched against the MPN of the part, or against its value when it has no MPN. A `*` stands for any run of characters and a `?` for one character; the part number starts with at least 3 characters written out. When several tables state a function for the same pin, the reference goes first, and then the part number with the most characters before the first `*` or `?`. Part numbers are also matched on the boards linked to this one; references are those of this board only.

| Function | What the pin does | Usual active level |
|---|---|---|
| `enable` | turns the part or one of its outputs on | high |
| `output_enable` | turns the outputs of a buffer or a logic part on | low |
| `reset` | resets the part, or is the reset output of a supervisor | low |
| `standby` | puts the part to sleep or shuts it down | low |
| `chip_select` | selects the part on a shared bus | low |
| `write_protect` | protects a memory from writes | low |
| `hold` | pauses a transfer | low |
| `power_good` | tells that a supply is within its limits | high |
| `fault` | tells that something is wrong | low |
| `interrupt` | asks the controller for attention | low |
| `strap` | is read once at power-up to choose a setting | none |
| `address` | chooses the address on a bus | none |
| `mode` | chooses a mode of operation | none |
| `direction` | sets the direction of a buffer or a transceiver | none |
| `feedback` | senses the output voltage of a regulator | none |
| `compensation` | takes the network that keeps a control loop stable | none |
| `soft_start` | sets how fast an output rises | none |
| `setting` | takes a resistor or a capacitor that sets a value, such as a current limit | none |
| `reference` | carries a reference voltage | none |
| `sense` | measures a voltage or a current | none |
| `analog_input` | an analog input | none |
| `analog_output` | an analog output | none |
| `crystal_in` | the input of a crystal oscillator | none |
| `crystal_out` | the output of a crystal oscillator | none |
| `clock_in` | takes a clock signal | none |
| `clock_out` | gives a clock signal | none |
| `thermistor` | takes a thermistor | none |
| `data` | a digital signal of no particular kind | none |
| `gpio` | a general-purpose pin | none |
| `swdio` | the data line of SWD, the two-wire debug port of Arm controllers | none |
| `swclk` | the clock of SWD | none |
| `swo` | the trace output of SWD | none |
| `tck` | the clock of JTAG | none |
| `tms` | the mode select of JTAG | none |
| `tdi` | the data input of JTAG | none |
| `tdo` | the data output of JTAG | none |
| `uart_tx` | the transmit line of a UART, an output | none |
| `uart_rx` | the receive line of a UART, an input | none |
| `uart_rts` | the request-to-send line of a UART | none |
| `uart_cts` | the clear-to-send line of a UART | none |
| `spi_sck` | the clock of SPI | none |
| `spi_mosi` | the data line from the controller of SPI | none |
| `spi_miso` | the data line to the controller of SPI | none |
| `i2c_scl` | the clock of I2C | none |
| `i2c_sda` | the data line of I2C | none |

A pin that the part does not have, a function that is not in the table, and two different functions for one pin are errors, and the message lists the pins or the functions there are. A part number that no part has is a note in the report.

A finding about such a pin shows the function with the file and the key that states it. `berc part U4` and the part panel of the app show the same.

## Say where a flex board bends

A board file draws a flexible board flat and does not say where it will be bent. Each bend gets a table under `[bends]` with a name of your choice, and each stiffener one under `[stiffeners]`. [LAY-40](https://berc.vhrd.tech/book/checks/lay/lay-40/) then looks at what lies in the bends:

```toml
[bends.hinge]
line = [[120.0, 80.0], [120.0, 95.0]]
radius = 2.0
angle = 90
thickness = 0.14
flexing = "static"

[stiffeners.tail]
outline = [[122.0, 80.0], [130.0, 80.0], [130.0, 95.0], [122.0, 95.0]]
```

Points are `[x, y]` in millimetres, in the coordinates of the board file, as the messages of better_erc write them.

| Key of a bend | Value |
|---|---|
| `line` | the two ends of the line that the board is bent along, in the middle of the bend |
| `radius` | the inside radius of the bend, in millimetres |
| `angle` | how far the board is bent, in degrees |
| `width` | how much of the board the bend takes across its line, in millimetres; without it, the length of the arc that `radius`, `angle`, and `thickness` give |
| `thickness` | the thickness of the board in the bend, with its coverlay, in millimetres; without it the radius is not judged |
| `layers` | the number of copper layers in the bend; without it, the layers that have copper there are counted |
| `flexing` | `static` for a board that is bent once, when the product is assembled; `dynamic` for one that moves in use |
| `ratio` | the smallest radius that the maker of the board allows, as a multiple of the thickness, in place of the usual one |

The `outline` of a stiffener lists its corners in turn. `line`, `radius`, `angle`, and `outline` are required.

## Set the rating margins

A derating factor `k` asks for a rating of at least `k` times the working value. With `ceramic_capacitor_v = 1.5`, a ceramic capacitor on a 3.3 V rail needs a rating of 5 V or more.

```toml
[derating]
ceramic_capacitor_v = 2.0
```

A factor runs from 1 to 10. A key the file does not set keeps its default. The rating checks name the factor they used and its source in their findings.

| Key | Default | Parts and rating |
|---|---|---|
| `ceramic_capacitor_v` | 1.5 | Ceramic capacitors (class I and II), rated voltage over working voltage |
| `electrolytic_capacitor_v` | 1.25 | Aluminium electrolytic capacitors, rated voltage over working voltage |
| `polymer_capacitor_v` | 1.25 | Aluminium polymer capacitors, rated voltage over working voltage |
| `tantalum_capacitor_v` | 2.0 | Tantalum capacitors with an MnO2 cathode, rated voltage over working voltage |
| `tantalum_polymer_capacitor_v` | 1.25 | Tantalum polymer capacitors, rated voltage over working voltage |
| `film_capacitor_v` | 1.25 | Film capacitors, rated voltage over working voltage |
| `resistor_p` | 2.0 | Resistors, rated power over dissipated power |
| `resistor_v` | 1.25 | Resistors, limiting element voltage over working voltage |
| `inductor_isat` | 1.3 | Inductors, saturation current over peak current |
| `inductor_irms` | 1.25 | Inductors, rated (heating) current over RMS current |
| `ferrite_bead_i` | 1.25 | Ferrite beads, rated current over working current |
| `diode_vr` | 1.25 | Diodes, rated reverse voltage over working reverse voltage |
| `mosfet_vds` | 1.25 | MOSFETs, rated drain-source voltage over working voltage |

## Change how a check runs

The `[checks]` table turns checks off, changes their severity and sets their thresholds:

```toml
[checks]
disabled = ["NAME-5"]
severity = { "I2C-3" = "warning" }

[checks."I2C-9"]
min_pull_up = 2200
```

- `disabled` lists check IDs not to run.
- `severity` gives a check a severity over the catalogue's: `error`, `warning`, `suggestion` or `info`.
- `[checks."ID"]` sets the check's thresholds by the names it declares. Each check's page lists them under **Settings**, with their defaults.

A threshold given on the command line with `--set ID.NAME=VALUE` wins over the file. A check ID the catalogue does not have is a warning in the report.

## Shared settings

Some settings are used by several checks and tools at once, so they have names of their own instead of a check ID. They go in the `[drawing]`, `[grounds]`, `[i2c]` and `[libraries]` tables, nested by their dotted names: `[drawing.fields] hide_defaults = "always"` sets `drawing.fields.hide_defaults`.

```toml
[drawing]
notes = "../doc/notes.md"
font = "IBM Plex Sans"

[drawing.fields]
hide_defaults = "always"

[drawing.note.colour]
caution = "rgb(194, 194, 0)"

[grounds]
enclosure = "metal_chassis"

[i2c]
bus_speed = "400k"
cable_capacitance = 100

[libraries]
read = "yes"
```

The settings you are most likely to set:

| Setting | What it does |
|---|---|
| `drawing.notes` | the board's notes files, relative to the project directory, separated by commas; [DRAW-50](https://berc.vhrd.tech/book/checks/draw/draw-50/) checks each `See N13` on a sheet against them |
| `drawing.font` | the font a text that names none is measured in ([text extents](https://berc.vhrd.tech/book/checks/draw/#text-extents)) |
| `drawing.fields.hide_defaults` | `in_the_way` (default) or `always`: when [`berc place-fields`](https://berc.vhrd.tech/book/place-fields/) hides a rating at its default |
| `drawing.fields.rating_rounding_max` | the most, in percent, that a rounded `Voltage` or `Power` text may differ from the rating it states ([BOM-12](https://berc.vhrd.tech/book/checks/bom/bom-12/)); default 1 |
| `drawing.note.colour.KIND` | a note kind's box colour for [DRAW-32](https://berc.vhrd.tech/book/checks/draw/draw-32/), over a legend box on a sheet; kinds are `todo`, `information`, `caution`, `debug`, `critical`, `layout`, `cost` and `ref` |
| `grounds.enclosure` | `none` (default), `metal_ground` or `metal_chassis`: what [GND-7](https://berc.vhrd.tech/book/checks/gnd/gnd-7/) expects connector shells and mounting holes to bond to |
| `i2c.bus_speed` | `100k` (default), `400k` or `1M`: the rise time and capacitance limits [I2C-8](https://berc.vhrd.tech/book/checks/i2c/i2c-8/) and [I2C-21](https://berc.vhrd.tech/book/checks/i2c/i2c-21/) hold the buses to |
| `i2c.cable_capacitance` | capacitance in pF of the cable, and of what is behind it, on a bus that reaches a connector; default 0 |
| `libraries.allowed` | the libraries that symbols and footprints may come from, by nickname, separated by commas, `*` at the end for any ending ([LIB-21](https://berc.vhrd.tech/book/checks/lib/lib-21/)) |
| `libraries.read` | `no` (default) or `yes`: read the KiCad libraries and 3D model files installed on the PC, for [LIB-17](https://berc.vhrd.tech/book/checks/lib/lib-17/), [LIB-22](https://berc.vhrd.tech/book/checks/lib/lib-22/), [LIB-23](https://berc.vhrd.tech/book/checks/lib/lib-23/), [LIB-24](https://berc.vhrd.tech/book/checks/lib/lib-24/) and [LIB-26](https://berc.vhrd.tech/book/checks/lib/lib-26/). What they find depends on what is installed, and the models of a large board take up to a minute to read |

The [DRAW checks overview](https://berc.vhrd.tech/book/checks/draw/) lists every `drawing.*` setting with its default, the [I2C checks overview](https://berc.vhrd.tech/book/checks/i2c/#shared-settings) every `i2c.*` one. `--set NAME=VALUE` on the command line wins over the file here too.

## States of the product

A product is not always whole and powered. Firmware switches a supply off, a person removes the battery, or a board is unplugged. Many faults show only then: a pull-up feeds a part whose supply is off, or a line floats once its board is gone.

A **state** is a set of **switches** that are not in their usual position. There are three kinds:

| Switch | Changed in a state | Key | In the project file |
|---|---|---|---|
| a linked board | detached: its parts and pull-ups are gone, and the power it brought | `board:display` | `detached` |
| a source: a connector or battery that brings power | absent | `source:J1` | `absent` |
| a supply that goes off by itself | off | `supply:+3V3_SENS` | `off` |

better_erc finds the switches in the schematic. What goes off together is one switch: a load switch with the regulators behind it that have no enable of their own, or two regulators with one enable signal. A regulator with an enable of its own is a switch of its own. It is also off when the supply before it is.

The checks run in the **listed** states, and in no other combination. Every project has two of them without a line in its file: **Off**, with every source absent, and **All on**. List the others that your product is used in. [SEQ-10](https://berc.vhrd.tech/book/checks/seq/seq-10/) names the switches that no listed state changes yet.

Each state is a table with its name:

```toml
[states.sleep]
description = "Firmware stops the sensors"
off = ["+3V3_SENS"]
voltages = { "+3V3" = 1.8 }

[states.bare]
detached = ["display"]
absent = ["BT1"]
```

| Key | What it holds |
|---|---|
| `description` | what the state is, for people |
| `detached` | linked boards, by their names in this file; the boards linked through them go too |
| `absent` | connectors and batteries, by designator |
| `off` | rails that are off, each by one of its nets |
| `voltages` | the rails whose voltage differs, in the same form as in `[nets]` |

What follows from the switches is worked out from the schematic: the rails behind them, and the parts without a supply. A rail in `off` that has no switch of its own is taken as off. A rail in `voltages` is taken as on, unless a switch of the state takes it down. A rail stays unknown where the schematic does not tell whether it is on. A name that the design does not have gets a note under the report.

`berc states` lists the switches and the states, and writes the states to this file:

```sh
berc states
berc states set sleep supply:+3V3_SENS --volts +3V3=1.8 --description "Firmware stops the sensors"
berc states set on-battery source:J1 --volts VBAT=3.0..4.2
berc states remove sleep
```

`berc check --state sleep` and `berc calc --state sleep` look at one state. Both take switches in place of a name too, to try a combination that is not listed: `--state source:J1 --state supply:+3V3_SENS`.

## Name the blocks of the diagram

The Blocks page and `berc blocks` find the blocks of a design themselves. Where another division says more, name a block and what it holds:

```toml
[blocks."Motor driver"]
kind = "other"
text = "Drives the two pumps"
sheets = ["/Motor/"]

[blocks."Motor driver".parts.U7]
value = "DRV8833"
footprint = "Package_SO:HTSSOP-16"
```

| Key | What it holds |
|---|---|
| `kind` | `mcu`, `supply`, `connector`, `interface`, `sensor`, `memory`, `protection`, or `other`; without it, the kind of the block's largest IC |
| `text` | what the block does, in a line |
| `sheets` | the sheets whose parts it holds, by their paths; the sheets below them belong to it too, and what serves a part on them comes along |
| `parts` | the parts it holds, by designator, each with the value and footprint it has; what serves a part comes along |
| `hide` | `true` leaves the block out of the diagram; its parts are listed as not in a block |

A part or a sheet can be named in one block only. Where one block names a sheet and another a sheet below it, each part goes to the block that names the nearest sheet. A part named by its designator goes before any sheet.

Designators change when a schematic is annotated again, so the diagram shows a note where a part has another value or footprint than the file says. A part, sheet, or board that the design does not have is noted too.

The panel of the Blocks page writes these entries. Select a block or parts, then **Name the selection…**. Each named block has buttons to add the selection, take it out, hide or show the block, and edit it. The dialog of a block renames or deletes it, sets its kind and text, and takes single parts out. A design without a project file gets one with the first entry.

### Blocks of a linked board

A [linked board](https://berc.vhrd.tech/book/linked-boards/) brings the blocks of its own project file along. In the diagram, the board's name comes before theirs: `Power` of the board `sensor` is `sensor/Power`.

The project file of the product can name what is on a linked board the same way:

```toml
[blocks."Sensor board"]
sheets = ["sensor/"]

[blocks."Bus drivers"]
sheets = ["/Bus/", "sensor/Bus/"]

[blocks."Bus drivers".parts."sensor/U3"]
value = "PCA9306"
```

`sensor/` alone is the root sheet of that board, so it stands for the whole board.

The product's file goes first. An entry `[blocks."sensor/Power"]` replaces the block `Power` of the linked board, and a part that the product's file puts into a block leaves the linked board's block. The diagram notes both. A change made on the Blocks page to a linked board's block is written this way, so the linked board's own file stays as it is.

## Report units and the parts snapshot

Messages write positions and lengths in millimetres. To match an editor set to mils or inches, set the units for the project; `--units` on the command line wins over it:

```toml
[report]
units = "mil"
```

The [parts snapshot](https://berc.vhrd.tech/book/parts/) is `parts.lock.toml` in the project directory. To keep it elsewhere, give its path relative to the project directory. A path outside the directory is refused.

```toml
[parts]
lock = "data/parts.lock.toml"
```

## Part files of the project

Part data are facts from a datasheet, such as the input range of a regulator. To add part data of your own, put TOML files in a directory named `parts` beside the project file:

```text
board.kicad_pro
board.berc.toml
parts/
  regulators.toml
```

`berc check` reads every `.toml` file directly in that directory, and needs no entry in the project file for it. It skips hidden files, subdirectories, and files ending in `.lock.toml`, because a parts snapshot may be kept there. A project has at most 256 part files of at most 4 MiB each; more files or a larger one stop the run.

## Pin roles of connectors and modules

A part's symbol field `Internals` names the connector pinout or the module it is; `[parts.REF]` sets pin roles by reference, and `[internals.NAME]` defines a pinout of your own. For a connector linked to another board, `[parts.REF]` also says how the pins pair: `map`, `mate` for a connector that mates more than one way, or `cable` for a flat cable. [Part internals](https://berc.vhrd.tech/book/part-internals/) describes them.

```toml
[parts.J5]
internals = "pc-fan-3pin"
value = "Conn_01x03"
```

## When the file has a mistake

A file that is not valid TOML, or a key with a wrong value, stops the run with exit code 2. The message names the file and the key:

```text
berc: error: board.berc.toml: derating.resistor_p: a factor from 1 to 10, not 0.8
```

A key better_erc does not know is only a warning, so a file written for a newer version still works with an older one. The warning shows under the report's notes:

```text
  project board.berc.toml: unknown key `intent.altitude`, ignored
```

## An example

```toml
[nets."+3V3"]
voltage = 3.3
[nets.VBAT]
voltage = { min = 3.0, max = 4.2, nominal = 3.7 }
current = "1.5 A"
kind = "battery"

[intent]
ambient = { min = -20, max = 60 }

[connectors.J5]
cable_length = "30 cm"

[derating]
ceramic_capacitor_v = 2.0

[checks]
disabled = ["NAME-5"]
severity = { "I2C-3" = "warning" }
[checks."I2C-9"]
min_pull_up = 2200

[drawing.fields]
hide_defaults = "always"

[parts]
lock = "parts.lock.toml"
[parts.J5]
internals = "pc-fan-3pin"
value = "Conn_01x03"
[parts.U4.functions]
GPIO0 = "power_good"

[functions."TPS6213*"]
7 = { function = "enable", active = "high" }

[[waiver]]
fingerprint = "I2C-1:net /SDA|part R5"
who = "Jane Doe"
date = 2026-11-25
reason = "the pull-up sits on the mating board"
expires = 2027-06-30
```

This file holds one entry of each kind. From Rust, `erc_checks::Project::open` reads the same file (`Project::file`).

<!-- berc:from-end -->
