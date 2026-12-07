# `WIRE-16` Bus mismatch

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The schematic (buses, bus entries, member names).

**What it catches.** A net joined to a bus it is not a member of, buses of different widths connected together, and members with indices outside the bus range (`D[0..7]` with an entry labelled `D8`).

**Why it matters.** A bus is drawing shorthand: what actually connects is each member by name. A member outside the bus definition connects to nothing through it, and two buses of different widths joined together leave the extra members open. The drawing shows a thick line going to the right place.

**Example.** A bus `A[0..15]` from the MCU sheet joined through a sheet pin to `A[0..16]` on the memory sheet: `A16` is open on the SRAM side and floats, so the upper half of the memory appears at random.

**How to check.** Expand buses to members, compare names and widths at every bus connection and entry.

**Fix.** One bus definition per group, entries labelled with members that exist.

**References.** KiCad sections "Buses" and "Bus members"; checks "Net is graphically connected to a bus but not a bus member" (`net_not_bus_member`), "Buses are graphically connected but share no bus members", "Invalid connection between bus and net items" (`bus_to_net_conflict`).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
