# `DRAW-39` Group of related nets labelled in many places, with no bus

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-21, NET-26 |

<!-- berc:facts-end -->

**Looks at.** Labels, wires and buses (drawing).

Rule: [buses for groups of signals that go to many places](../../drawing-guide.md#buses-for-groups-of-signals-that-go-to-many-places). A dozen labels of one group scattered over a sheet make the reader collect the group by name; a bus says it once. Found as nets whose names share a stem with indices (`D0`..`D7`, `P0_3`, `DQ[n]`) or one prefix (`I2C1_SDA`, `I2C1_SCL`), at least `drawing.bus_hint.members` of them, each with labels or pins in at least `drawing.bus_hint.places` places (parts or label positions), none of them on a bus. Only a hint: a group whose members go to different places each is not a bus.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
