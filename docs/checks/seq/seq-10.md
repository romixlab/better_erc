# `SEQ-10` Switch that no listed state changes

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The switches of the product (linked boards, connectors and batteries that bring power, supplies that go off by themselves) and the states the project file lists.

**What it catches.** A switch that is in its usual position in every state the checks look at. The checks read only the listed states: All on, Off, and those of the project file. A sensor supply that firmware switches off, with no state that has it off, is never checked while it is off.

**Why it matters.** Most backfeed and leakage faults show only while one supply is off and another is on. Without a state for that, a board with such a fault gets a clean report.

**Example.** A sensor on `+3V3_SENS`, behind an LDO that the microcontroller enables, with its I2C pull-ups on `+3V3`. All on is fine and so is Off. While the board sleeps, the pull-ups feed the sensor through its inputs. `BKF-8` reports it once the project file lists the state.

**How to check.** One finding per board names every such switch, with the rails it takes down. A state counts for a switch when it changes it and the change has an effect there (a supply behind an absent source has none), or when the switch alone gives every rail the level it has in that state: the only source of a board is covered by Off, a connector that brings nothing by All on. A second source that keeps some rails up is not. A rail that no source is known for does not count here. A rail behind a transistor or regulator whose control is not known is named too: only the project file can say that it is off. The core supply that a chip makes for itself, with only capacitors on it, is not. Sources that each keep a rail on alone are named as a group, `J1 + J2 absent together`, when another rail stays on without all of them. So are several supplies of one rail, and a source with a supply. Other switches are not combined: which combinations the product is used in is for its designer to say.

**Fix.** List the states the product is used in, such as sleep, running from the battery, or without the display board. Each is a table in the [project file](../../project-file.md), and `berc states set` writes one:

```toml
[states.sleep]
off = ["+3V3_SENS"]
absent = ["J1"]
```

Where a combination never happens, waive the finding. It comes back when the board gets another switch.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
