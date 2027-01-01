# Glossary

These words have a fixed meaning in better_erc. Each is explained where it first appears in the book, and collected here.

| Word | Meaning | More |
|---|---|---|
| Baseline | A saved report. Findings that are in it do not fail a run. | [Checks in CI](ci.md) |
| Block | A group of parts that do one job, in the block diagram | [Block diagram](blocks.md) |
| Candidate | A finding that better_erc suspects and cannot prove | [Read the report](first/report.md#what-a-finding-says) |
| Cause, consequence | One mistake can bring several findings. The cause is the one to correct, and the others are shown under it. | [Read the report](first/report.md#when-one-mistake-causes-several-findings) |
| Check | One rule that better_erc applies to a design, with an ID such as `RAIL-2` | [Catalogue](checks.md) |
| Fact | A value that a finding rests on, with its source | [Read the report](first/report.md#what-a-finding-says) |
| Finding | One thing that a check has to say about a design | [Your first check](start.md) |
| Finding id | A short name of one finding in a report, such as `#zk0` | [Read the report](first/report.md#what-a-finding-says) |
| Fingerprint | The full name of a finding: its check and the parts, pins, and nets that it is about. It stays the same when a sheet is drawn again. | [Waivers](waivers.md#when-a-waiver-stops-applying) |
| Harness | The nets that run together between two blocks | [Block diagram](blocks.md#harnesses) |
| Host | The board that you check, whose project file links the others | [Linked boards](linked-boards.md) |
| Input hash | A short code for the values that a finding judged. A waiver ends when it changes. | [Waivers](waivers.md#when-a-waiver-stops-applying) |
| Internals | What is behind the pins of a connector or a module | [Part internals](part-internals.md) |
| Linked board | A board that is checked together with the host, through the connectors that join them | [Linked boards](linked-boards.md) |
| MPN | Manufacturer part number: the code to order a part by | [Part facts](parts.md) |
| Not run | A check that lacks data about the design and therefore says nothing | [Read the report](first/report.md#when-a-check-does-not-run) |
| Part data, part file | What better_erc knows about a chip: its ratings, pins, and levels, each with the page of a datasheet | [Part database](part-database.md) |
| Parts snapshot | `parts.lock.toml`, a file with the ratings of the parts you order | [Part facts](parts.md) |
| Project file | `NAME.berc.toml`, a file beside the design that states facts, settings, and waivers | [The project file](project-file.md) |
| Rail | A net that supplies parts, such as `+3V3` | [The project file](project-file.md#give-a-net-its-voltage) |
| Severity | How bad a finding is when it is right: `error`, `warning`, `suggestion`, or `info` | [Read the report](first/report.md#what-a-finding-says) |
| State | A set of switches of the product that are not in their usual position, such as a board that is unplugged | [States of the product](project-file.md#states-of-the-product) |
| Switch | A linked board, a source, or a supply that can be there or not | [States of the product](project-file.md#states-of-the-product) |
| Waiver | The record that a person accepted a finding, with a reason | [Waivers](waivers.md) |
