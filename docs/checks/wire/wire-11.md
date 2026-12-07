# `WIRE-11` Unnamed net with many pins or crossing sheets

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** The netlist (net names, component sheet paths).

**What it catches.** An auto-named net (`Net-(R12-Pad2)`) with more than a few pins, or one that reaches parts on more than one sheet.

**Why it matters.** Auto names change when the schematic changes, so the net cannot be found again in a review, a layout comment, a test plan or a scope screenshot. A net that crosses sheets without a name is often an unintended join through a hierarchical pin or a power symbol.

**Example.** The feedback node of a buck converter, `Net-(U4-FB)`, after a part renumbering becomes `Net-(R31-Pad1)`: the bring-up note "probe Net-(U4-FB)" points at nothing.

**How to check.** Nets with auto-name patterns per tool and more than N pins (a project setting, 4 is a good default), or pins on more than one sheet path.

**Fix.** Give the net a label with a name that says what it carries.

**References.** KiCad sections "Labels" and "Net name assignment rules".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."WIRE-11"]`, or for one run with `--set WIRE-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `WIRE-11.max_pins` | 4 | the most pins an auto-named net may have |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-11` reports on it.

### `wire-11_unnamed_nets`

<div class="berc-sheet" markdown>
![The test schematic wire-11_unnamed_nets](../../assets/schematics/wire-11_unnamed_nets.svg#only-light){ width="928" }
![The test schematic wire-11_unnamed_nets](../../assets/schematics/wire-11_unnamed_nets-dark.svg#only-dark){ width="928" }
</div>

```text
  suggestion WIRE-11 #vxc   Net-(U1-FB) has no name (5 pins): it cannot be found again in a review, a layout note or a test plan
                            net Net-(U1-FB)
                            max_pins = 4 (derived WIRE-11 default)
                            fix: label the net with a name that says what it carries
```

<!-- berc:generated-end -->
