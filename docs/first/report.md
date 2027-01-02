# Read the report

This page explains the report of `berc check` from top to bottom, on the demo board of [the first check](../start.md). Each example was printed by `berc` in the folder `examples`.

## What a finding says

With `--only` the report has just the checks you name. This is the finding about the 3.3 V supply again:

<!-- berc:run drawn | berc check sensor_node --only RAIL-2 | from RAIL - | to Notes -->

```console
$ berc check sensor_node --only RAIL-2
...
RAIL - Rails and regulators
  error      RAIL-2 #3y9    +3V3 is named for 3.3 V but the divider R3 and R4 sets U2 to 3.933 V
                            net +3V3, part R3, part R4, part U2
                            U2 feedback reference = 800 mV (datasheet SLVSAG7F table 7.5 p. 5, PWM mode)
                            R3 = 470 kΩ (sch power.kicad_sch)
                            R4 = 120 kΩ (sch power.kicad_sch)
                            U2 output = 3.933 V (derived the reference of U2 (partdb builtin:ti/tps62130.toml TPS6213x) through its divider R3, R4)
                            +3V3 voltage by name = 3.3 V (derived voltage from the net name)
                            fix: resistors for the voltage the rail is meant to have, or a net name with the voltage they set
                            input in1:08019a4e3ef1a280
...
```

<!-- berc:run-end -->

A finding has these parts, from top to bottom:

- **Severity.** How bad it is when the finding is right: `error`, `warning`, `suggestion`, or `info`. A fifth one, `candidate`, marks something that better_erc suspects and cannot prove, so that a person looks at it.
- **Check ID.** `RAIL-2` is the check that reports it, made of a category and a number. The ID of a check never changes.
- **Finding id.** `#3y9` names this one finding. Use it to see only this finding (`--only '#3y9'`) or to waive it.
- **Message.** What is wrong on this design, with the values that were found.
- **Subjects.** The nets, parts, and pins that it is about, with their names from KiCad. Others that the message names follow as `related`.
- **Facts.** The values that the verdict rests on, and where each comes from: a sheet, a datasheet with its page, a default of the check, or a calculation. If a finding looks wrong, look here first.
- **Fix.** How such a mistake is usually corrected.
- **Input.** A short code for all the values above. A [waiver](../waivers.md#when-a-waiver-stops-applying) keeps it, so that it ends when one of them changes.

## When one mistake causes several findings

Several checks can report what one mistake does. On the demo board, the wrong resistor gives the rail 3.9 V, and two parts on that rail are made for 3.3 V. These are three findings, but one mistake:

```mermaid
flowchart LR
    R["R4 has the wrong value"] --> A["RAIL-2: +3V3 gets 3.9 V"]
    A --> B["RATE-11: too much for U3"]
    A --> C["RATE-11: too much for U4"]
```

The report shows the finding that names the cause, with what follows from it below:

<!-- berc:run drawn | berc check sensor_node --only RAIL-2,RATE-11 | from RAIL - | to Notes -->

```console
$ berc check sensor_node --only RAIL-2,RATE-11
...
RAIL - Rails and regulators
  error      RAIL-2 #3y9    +3V3 is named for 3.3 V but the divider R3 and R4 sets U2 to 3.933 V
                            net +3V3, part R3, part R4, part U2
                            U2 feedback reference = 800 mV (datasheet SLVSAG7F table 7.5 p. 5, PWM mode)
                            R3 = 470 kΩ (sch power.kicad_sch)
                            R4 = 120 kΩ (sch power.kicad_sch)
                            U2 output = 3.933 V (derived the reference of U2 (partdb builtin:ti/tps62130.toml TPS6213x) through its divider R3, R4)
                            +3V3 voltage by name = 3.3 V (derived voltage from the net name)
                            fix: resistors for the voltage the rail is meant to have, or a net name with the voltage they set
                            input in1:08019a4e3ef1a280
                            leads to error RATE-11 #89a: U3 (STM32G0B1KBT6) VDD/VDDA gets up to 4.069 V from +3V3, above its absolute maximum of 4 V
                            leads to warning RATE-11 #4x6: U4 (OPT4060DTSR) VDD gets up to 4.069 V from +3V3, above its operating maximum of 3.6 V
...
```

<!-- berc:run-end -->

Each line that starts with `leads to` is a consequence. The finding shown has the highest severity of all of them, and says so when its own is lower. Correct the cause first: the consequences go with it. A part that would not stand the right voltage either keeps a finding of its own, because the correction would not help it.

## When a check finds the same thing many times

One check often fires on many parts, such as a missing field on every resistor. The report shows findings of one check that say the same as one block. The message comes once, with `…` where the findings differ. Below it, each finding has a line with its id and with what is different in it:

<!-- berc:run drawn | berc check sensor_node --only DEC-11 | from DEC - | to Notes -->

```console
$ berc check sensor_node --only DEC-11
...
DEC - Decoupling and datasheet passives
  suggestion DEC-11 (2)     …: 100 nF (…) next to … µF (…), … apart with no value in between: an anti-resonance peak
                            fix: several of one value, or a graded set (10 µF, 2.2 µF, 470 nF, 100 nF); for fast rails a PDN target and a simulation
                            #054  +3V3 · C8 and C9 · 4.7 · C7 · 47×
                            #d3p  +5V_FUSED · C2 · 10 · C1 · 100×
...
```

<!-- berc:run-end -->

Findings of different severities are never in one block, so an error is not hidden among suggestions. A block leaves out the facts; `--no-merge` shows every finding in full.

## Drawing style comes last

Some checks judge only how the drawing looks, such as text that reads vertically, or a sheet that is nearly empty. Their findings come after all the others, under `Drawing style`, so that they do not stand between findings about the circuit. They count in the last line and in the exit code like any other finding.

## When a check does not run

Some checks need to know something that a schematic does not say, such as the current through a net. Such a check does not guess. The report lists it under `Not run`, with what it needs:

<!-- berc:run drawn | berc check sensor_node | from Not run | to PIN-11 | width 150 -->

```console
$ berc check sensor_node
...
Not run
  PIN-10   needs project file: nets.current: no better_erc project file (CFG-2): it would set `nets.current` (the check looks at: the hold current of …
...
```

<!-- berc:run-end -->

Most of these lines ask for one of three things:

| The line says | What it is | Where to read on |
|---|---|---|
| `needs project file` | A file beside the design in which you state facts about the board | [Answer a finding](answer.md#state-what-the-schematic-does-not-say) |
| `needs parts snapshot` | A file with the ratings of the parts you order | [Part facts](../parts.md) |
| `needs layout` | The KiCad board file, which a project without a layout does not have yet | Nothing to do: the check runs when there is a board |

Nobody needs all of them. Give the facts that matter for your board, and leave the rest.

## Read the summary line

The last line of the numbers sums the run up:

<!-- berc:run drawn | berc check sensor_node | from checks:  -->

```console
$ berc check sensor_node
...
1 error, 1 warning, 34 suggestions, 0 info, 1 candidate, 9 repeated on a sheet, 4 under their cause · checks: 591 ran, 119 not run, 1 planned · 300 ms
```

<!-- berc:run-end -->

Findings shown under their cause are not in the counts: `under their cause` says how many there are. A drawing fault that a sheet has at several places is one finding with the places below it, and `repeated on a sheet` counts the others. `planned` counts the checks of the catalogue that are not written yet.

The exit code of `berc check` is 1 when any finding is an error by itself, and 0 otherwise. [Checks in CI](../ci.md) shows how to change that limit.

## Learn what a check is about

Every check has a page in this book, and `berc explain` prints it in the terminal: what it looks at, what it leaves out, why it matters, and how to fix what it finds.

<!-- berc:run drawn | berc explain RAIL-2 | to What it leaves out | width 150 -->

```console
$ berc explain RAIL-2
RAIL-2 Feedback divider gives another voltage than the net states

error · impl: mid

Looks at. The output of each regulator with a feedback divider, computed from the reference voltage in the part data and the resistors, against the vo …

What it catches. An adjustable DC-DC or LDO whose output, computed as Vout = VFB · (1 + Rtop / Rbottom), is further than voltage_tolerance (5 %) from …
...
```

<!-- berc:run-end -->

`berc checks list --project sensor_node` lists every check with its severity and whether it runs on a design. Next, [answer some findings](answer.md).
