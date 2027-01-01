# Block diagram

A schematic of 20 sheets shows every resistor, but it does not show at a glance what the board does. The block diagram draws the whole design on one page as blocks with the connections between them. It answers the first questions about an unknown board: which controller it has, where its power comes from, and what is connected to what.

The diagram is made from the schematic, so there is nothing to draw and nothing to keep up to date. The app shows it on its Blocks page, and `berc blocks` prints it as text or JSON. When a design consists of several [linked boards](linked-boards.md), all of them are in the same diagram, each in a frame of its own.

![The Blocks page with the two demo boards](assets/app/blocks-light.png#only-light)
![The Blocks page with the two demo boards](assets/app/blocks-dark.png#only-dark)

On the [demo boards](start.md#get-the-demo-boards), the diagram says at once that a controller reads a sensor over I2C, that USB feeds the board, and that the same I2C bus goes on to the display board.

## What a block shows

A block is a group of parts that do one job. Each block has these properties:

- **A title**, which is the name of a sheet, or the reference and value of a part, such as `U3 TPS62130`
- **A kind**, which is controller, supply, connector, interface, sensor, memory, protection, or other
- **A line** that says what the block does
- **Its supplies**, which are the rails it makes and the rails it takes

The line is made from what the analyses of the design find, together with the [part facts](parts.md). The Description field of the symbol is used where they say nothing. These are typical lines:

| Block | Its line |
|---|---|
| Controller | STM32 controller with 2 CAN and USB |
| Converter | Buck 12 V to 5 V, 3 A |
| Memory | 128 Mbit flash on QSPI |
| Sensor | Temperature and humidity sensor on I2C |
| Level translator | I2C level translator between 1.8 V and 3.3 V |
| Connector | CAN and 5 V out |
| Connector to a linked board | To sensor: I2C and 3.3 V out |

The current of a converter is the rated output current from its part data. The size of a memory and the quantity that a sensor measures come from the Description field, because part data does not hold them. A block of which nothing is known has no line.

A sheet is described by its main parts. A controller comes first, then the other integrated circuits (ICs), and then the connectors. The line names at most three things and counts equal ones, as in "2 LDOs 5 V to 3.3 V". A sheet with more than three converters gets a summary, such as "5 supplies: 12 V, 5 V and 3.3 V from 24 V".

## The three levels

The level sets what one block stands for:

| Level | One block is | Use it to |
|---|---|---|
| Sheets | A sheet as drawn | See the main parts of a design |
| Functions | An IC or a connector, with the parts that serve it | See how the ICs work together |
| Parts | A single part | Look inside a small area |

At the functions level, a decoupling capacitor belongs to the IC it decouples, and a pull-up resistor belongs to the IC whose signal it holds. These parts are found by what they do in the circuit, so they can be drawn on any sheet. Equal functions around the same block are shown once with their count, such as `4 x U5 TCAN1044`.

A block can also be opened in place. The other blocks then stay as they are, and the open block shows what it holds. For example, open the sheet of the controller to see its parts between the closed sheets of the rest of the design.

## Harnesses

A harness is the group of nets that run together between two blocks. An SPI bus with four nets is one harness and not four lines. A harness has one of these kinds:

| Kind | What it holds |
|---|---|
| I2C, SPI, USB, CAN, and other interfaces | The nets of one interface |
| Bus | Nets with a common name and a number, such as `A0` to `A7` |
| Differential pair | The two nets of a pair that is on no known interface |
| Signals | The remaining nets between the two blocks |
| Supply | The supply rails that both blocks use |
| Board link | The nets that cross from one board to another through a connector |
| Contacts | The nets that cross between two boards through single contacts, such as the needles of a test fixture |

Almost every block is on a supply, so lines for the supplies would hide the rest of the diagram. For this reason the supplies are named on each block, and their lines are hidden until you ask for them.

A test fixture touches a board with many needles, and each needle is a part of its own. All needles between the same two blocks are one harness, named by what they carry, for example `SWD, 3 signals`. The list of its nets says which needle touches which pin. No setting is needed for this: every link that joins a single pin counts as a contact.

A net that joins more than two blocks is drawn from the block that controls or drives it to each of the others.

## Parts that are in no block

Every part of the design is either in one block or in the list "Not in a block". The list gives the reason for each part, for example that the part is not fitted, or that it is a mounting hole. No part is left out without a reason, so nothing is missing from the diagram unnoticed.

## Naming your own blocks

Sometimes the sheets and the ICs do not show the division that matters to you. A motor driver, for example, can be spread over two sheets. You can name such a block in the project file `berc.toml`, together with the sheets and the parts it holds:

```toml
[blocks."Motor driver"]
kind = "other"
text = "Drives the two pumps"
sheets = ["/Motor/"]
```

A kind or a text that you write there replaces the one that is found. [Name the blocks of the diagram](project-file.md#name-the-blocks-of-the-diagram) describes every key.

## The diagram on the command line

Give `berc blocks` a directory with one design in it, or a design file. The default is the current directory:

<!-- berc:run fixed | berc blocks sensor_node --level functions | to Sensors -->

```console
$ berc blocks sensor_node --level functions
Controllers (1)
  U3 STM32G0B1KBT6                  STM32 controller with USB and I2C
      5 parts; takes +3V3; to J1 (USB), J2 (SWD, NRST_N), J3 (I2C, BL_PWM), U1 (USB), U2 (PG_3V3), U4 (I2C, LIGHT_INT_N)

Supplies (1)
  U2 TPS62130RGTR                   Buck 5 V to 3.307 V
      11 parts; makes +3V3; takes +5V_FUSED; to U3 (PG_3V3)

Connectors (3)
  J1 USB4105-GR-A                   USB-C, 5 V in
      5 parts; makes +5V_FUSED, +5V_USB; to U1 (2 signals), U3 (USB)
  J2 SWD                            SWD/JTAG and 3.307 V out
      takes +3V3; to U3 (SWD, NRST_N)
  J3 Display                        I2C and 3.307 V out
      3 parts; takes +3V3; to U3 (I2C, BL_PWM)
...
```

<!-- berc:run-end -->

The blocks are grouped by kind. The first line of a block has its title and what it does. The second line has these items, separated by semicolons:

- The number of parts in the block
- The references of the equal parts, when the block stands for several
- The rails it makes and takes
- The blocks it is connected to, each with the names of the harnesses in parentheses

These options change what is shown:

| Option | What it does |
|---|---|
| `--level sheets`, `functions`, or `parts` | Sets the level; the default is `sheets` |
| `--open BLOCK` | Opens a block by its title or its id; repeat it to open several, an outer block before those in it |
| `--harnesses` | Adds a list of every harness with its nets |
| `--supplies` | Shows the supplies between blocks as connections too |
| `--variant V` | Uses the parts that are fitted in this variant |
| `--format json` | Prints the whole diagram as JSON, with every part and every net |

The JSON output suits scripts. This command lists the ends of each harness by their ids:

```sh
berc blocks hw/board --format json | jq '.harnesses[] | {name, a, b}'
```

`berc blocks` does not make a picture. To get one, open the Blocks page of the app and save the diagram as an SVG file.
