# Calculations

A schematic shows two resistors, but the question is usually a different one: what voltage does the microcontroller see, and how far can it be off? better_erc finds such circuits in a design by itself and works out their figures. Each figure comes with its tolerance and with the source of every value it was computed from.

A **calculation** covers one kind of circuit, such as voltage dividers. Each circuit that it finds is an **entry**: a title, the parts and nets it is about, and its figures.

## Calculations on the command line

`berc calc` shows the figures of a design. The design is the current directory unless you name one. This is the divider on the [demo board](start.md#get-the-demo-boards) that sets the 3.3 V:

<!-- berc:run fixed | berc calc sensor_node --only divider | to It rests on | width 120 -->

```console
$ berc calc sensor_node --only divider
State: All on

Voltage dividers

  /USB and power/FB_BUCK from +3V3
    Tap voltage                 800 mV    762.1 mV to 839.5 mV
    Top voltage                 3.307 V   3.198 V to 3.418 V
    Ratio                       0.2419    0.2383 to 0.2456
    Coefficient                 4.133     4.071 to 4.197
    Source impedance            113.7 kΩ  112.6 kΩ to 114.8 kΩ
    Divider current             5.333 µA  5.108 µA to 5.568 µA
    Shift by leakage            unknown   No source states the leakage current of U2.5: a part file for its MPN would.
    Highest voltage, resistors  65.64 V
    Highest voltage, pins       unknown   No source states the highest voltage of U2.5: a part file for its MPN would.
    Resistors
      Part  Value                          Voltage                        Power                            Highest top v …
      R3    470 kΩ (465.3 kΩ to 474.7 kΩ)  2.507 V (2.413 V to 2.603 V)   13.37 µW (12.38 µW to 14.43 µW)  65.64 V
      R4    150 kΩ (148.5 kΩ to 151.5 kΩ)  800 mV (762.1 mV to 839.5 mV)  4.267 µW (3.911 µW to 4.652 µW)  203.6 V
...
```

<!-- berc:run-end -->

The top voltage is the output of the converter: 3.307 V, and between 3.198 V and 3.418 V with the tolerances of the resistors and of the reference.

These options choose what you see:

| Option | What it does |
|---|---|
| `--list` | lists the calculations with their inputs, without reading a design |
| `--only NAME` | shows one calculation; repeat it for more |
| `--part R12` | shows only the circuits with this part |
| `--net FB_BUCK` | shows only the circuits with this net |
| `--all` | shows the entries without a known figure too, instead of only their number and what they lack |
| `--state NAME` | gives the figures in a [state of the product](project-file.md#states-of-the-product); takes switches such as `source:J1` too, repeat it for more |
| `--variant NAME` | counts the parts that this variant fits |
| `--set KEY=VALUE` | gives an input to the one calculation in `--only` |
| `--format text`, `json`, or `md` | selects text for the terminal, JSON for a program, or Markdown for a design document |

An input replaces a value that the design would give. For example, this command shows the dividers with 5.25 V on top:

```sh
berc calc --only divider --set top=5.25
```

## Calculations in the app

![The Calculations page with the divider that sets the 3.3 V of the demo board, its figures, and a plot](assets/app/calc-light.png#only-light)
![The Calculations page with the divider that sets the 3.3 V of the demo board, its figures, and a plot](assets/app/calc-dark.png#only-dark)

The Calculations page (Ctrl+9) has the same figures. The list on the left groups the entries by calculation. A click on an entry shows it on the right and selects its parts and nets in every other view. The names on the right work in the same way, one part or net at a time.

A click on the title of a calculation shows its inputs. Type a value and press Enter. An input that takes a net or a part can also use the one that is selected in another view. The figures hold in the state that the bottom bar shows.

## How to read a figure

The first number is the nominal value: every part has exactly the value that is written on it. The two numbers after it are the lowest and the highest values when every part is somewhere within its tolerance. A figure without them has no tolerance.

Each entry ends with the values it rests on. A resistance usually comes from the schematic, and a tolerance comes from a field of the symbol, the order code, or the [part facts](parts.md). When no source states the tolerance of a resistor, better_erc assumes 5 % and says so. State the tolerance in the schematic to get narrower ends.

A figure that better_erc cannot work out is `unknown`, and the reason stands beside it. The reason names the missing value and where you can state it. An unknown figure is never shown as zero.

## Entries without a known figure

Some circuits lack so much data that better_erc cannot work out any figure for them. These entries come last and are folded into one group for each calculation, so that they do not hide the entries that have results. The group shows how many entries it holds and which data most of them lack:

```text
  3 entries without a known figure (--all shows them)
    Missing most often, in 3 of 3: No source gives the voltage of +BATT: the project file can state it as `voltage` of the net.
```

State the missing data where the line says, and the entries move up to the others. To see the entries themselves, use `--all` on the command line, or click the group on the Calculations page. The options `--part` and `--net` and the filter of the page also show them.

The JSON output always has every entry. Its field `has_known` is `false` for an entry without a known figure, and the field `missing` of a calculation has the line about the missing data.

## Which circuits it knows

better_erc has calculations for voltage dividers, filters, op-amps, current shunts, Zener diodes across dividers, revision resistors, DC-DC converters, decoupling, rails that fall, consumption, the resistance between nets, passive parts, and logic truth tables. [Calculations by circuit](calculations-reference.md) explains the figures of each and the inputs it takes.
