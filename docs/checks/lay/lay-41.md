# `LAY-41` Fast track along the edge of its plane

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The fast nets (`NET-37`) and the edge of the plane beside each stretch of them.

**What it catches.** A clock or another fast net that runs along the edge of its reference plane or of the board.

**Why it matters.** Near the edge the field of the track is not held by the plane any more and leaks out. Long parallel runs there are a common cause of failed emission tests.

**Example.** A 25 MHz clock runs for 40 mm at 0.6 mm from the edge of the board.

**How to check.** Add up the length of each track that runs closer to the edge of its plane than a set distance. A track that only crosses the edge belongs to `LAY-26`. 2 mm is the limit of a commercial tool.

**Fix.** Move the track inwards, or extend the plane with a row of ground vias along its edge.

**References.** NEC EMIStream, design rule check ([necam.com](https://www.necam.com/en_US/docs/34901B6B-0047-4562-B236-8CDB173167E4.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
