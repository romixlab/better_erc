# Waivers

Some findings are right in general and wrong for one board: a pull-up that sits on the mating board, a value chosen on purpose outside the usual window. A waiver records that a person looked at such a finding and accepted it, with the reason. The finding stays visible in the report but no longer fails the run.

The first answer to a finding is a better design. A waiver is for what holds on this design only.

## Waive a finding

Every finding in a text report has a finding id, such as `#zk0`. Pass that id to `berc waive` with a reason. This is the finding of the [demo board](start.md#get-the-demo-boards) about its connectors:

```sh
berc waive sensor_node '#zk0' --reason "Both connectors are inside the closed housing" --expires 2027-06-30
```

`berc waive` checks the design first, picks the finding, and appends a waiver to the [project file](project-file.md). It creates `<name>.berc.toml` when there is none, and leaves the rest of the file as it is:

```toml
[[waiver]]
fingerprint = "PIN-3:net +3V3|pin J2.1|pin J3.1"
who = "Jane Doe"
date = 2027-01-01
reason = "Both connectors are inside the closed housing"
expires = 2027-06-30
```

`who` comes from `git config user.name` unless you pass `--who`. Commit the file with the design, so every run sees the waiver.

## What a waived finding looks like

The next run still shows the finding, marked `[waived]`, with who accepted it and why:

<!-- berc:run waived | berc check sensor_node --only PIN-3 | from PIN - | to Notes -->

```console
$ berc check sensor_node --only PIN-3
...
PIN - Power input and output protection
  warning    PIN-3 #zk0     J2.1 (Pin_1) and J3.1 (Pin_1) hand +3V3 out to the connectors directly: a short there pulls down the rail U3 and U4 run from [waived]
                            net +3V3, pin J2.1, pin J3.1
                            related: part U3, part U4
                            fix: a current-limited load switch or eFuse per output (TPS2553, TPS25947 class) with its fault output read by the MCU, or a separate regulator for the outputs
                            waived by Jane Doe on 2027-01-01: Both connectors are inside the closed housing
...
```

<!-- berc:run-end -->

A waived finding does not count in the error and warning totals and does not fail the run; the summary counts it as waived. SARIF marks it as an accepted external suppression.

## Waive a finding in the app

Open the finding on the Findings page and choose "Waive…". The form asks for the reason and for who accepts the finding, at first the `user.name` of git. If the waiver should end, type its last day as `2027-06-30`. The "Waive" button writes the same entry to the project file as `berc waive`, and the design is checked again. The button is off until there is a reason, a name, and a valid day, and its hover text says what is missing.

The waived finding leaves the list. "Waived" in the toolbar shows it again, with who accepted it, when, and why. "Remove waiver" takes the entry out of the project file.

When a waiver has expired, or when what the check judged has changed, the open finding says so. "Waive again…" starts with the old reason and replaces the old entry.

In a design with linked boards the waiver names its board.

## Waivers and linked boards

A link does not change the fingerprint of a finding on the host. A joined net keeps the host's own name in it: the finding on `+3V3 = sensor/+3V3` has the fingerprint of `+3V3`. A waiver written before the board was linked therefore still applies, and so does a waiver or a baseline with the joined name of an older version.

The waivers in a linked board's own project file apply to what lies inside that board: findings that it has by itself, on nets that do not cross a link. They never cover a finding with a part or net of the host, or one that only the joined boards have. Waive such a finding in the host's file.

In the host's file, a waiver of a finding on a linked board needs its `board`, because the same designator can be on both boards. `berc waive` writes it.

## Causes and consequences

A finding shown [under its cause](first/report.md#when-one-mistake-causes-several-findings) has a fingerprint and an id of its own, and is waived like any other. It then stays under its cause and no longer raises the severity.

Waiving the cause does not waive its consequences. They appear as findings of their own, since accepting a rail's name does not accept a regulator without headroom.

Repeats of one drawing fault on one sheet are folded the same way: one finding stands for the sheet and lists the other places. Waiving it leaves the other places, folded under the next one; errors and waived findings are never folded as repeats.

## Pick a finding without its id

The finding id is the shortest way to name a finding, but there are two others:

- A check ID with subject names that pick one finding: `berc waive hw/board I2C-1 R5`.
- The full fingerprint, as the JSON report gives it: `berc waive hw/board 'I2C-1:net /SDA|part R5'`.

When several findings match, `berc waive` refuses and lists them. `--all` waives every finding that matches instead. `--variant V` picks the finding in a variant.

## When a waiver stops applying

```mermaid
stateDiagram-v2
    [*] --> Applied: berc waive
    Applied --> Stale: a value that it judged changes
    Applied --> Expired: its last day is over
    Applied --> Unmatched: the finding is gone
    Stale --> Applied: waive again
    Expired --> Applied: waive again
    Unmatched --> [*]: remove the waiver
```

While a waiver is stale or expired, its finding counts again.

A waiver is keyed on the finding's fingerprint: the check ID and the sorted names of its subjects. The fingerprint does not change when a sheet is redrawn or parts move, only when the subjects change.

So a waiver could outlive what it judged. A capacitor accepted at 6.3 V on a 3.3 V rail would stay accepted after the rail became 5 V. To prevent that, checks that judge values (ratings, part data against requirements) give their findings an input hash: a hash of every value the verdict rests on, written `in1:` and 16 hex digits. `berc waive` stores it in the waiver.

A waiver with an input hash applies only while the finding's hash is the same. When any input changes, the waiver is stale, the finding counts again, and the report says so:

```text
project board.berc.toml: waiver of RATE-1:part C4 (Jane Doe, 2026-11-25) is stale, the finding stands: its inputs changed (in1:3f0c... then, in1:91aa... now)
```

A waiver also stops applying after its `expires` day. A waiver that matches no finding, because the finding was fixed or its subjects renamed, is listed as a note, so the file can be cleaned up. Only a check that ran can say so: a run with `--only` stays silent about the waivers of the other checks.

## Waivers in the JSON report

The JSON report lists every waiver with what it matched (`waivers`). Each waived finding carries its waiver with a status: `applied`, `stale` or `expired`.

## Reference

### Waiver keys

| Key | Required | Meaning |
|---|---|---|
| `fingerprint` | yes | the finding's fingerprint, as the JSON report gives it |
| `who` | yes | who accepted it |
| `date` | yes | when (`2026-11-25`) |
| `reason` | yes | why it holds on this design |
| `input_hash` | no | the finding's input hash when it was judged |
| `expires` | no | the last day it applies |
| `board` | no | only on this board, for a design with several; a finding on a linked board needs it |

### berc waive

```sh
berc waive PROJECT FINDING [SUBJECT...] --reason TEXT [--who NAME] [--expires DATE] [--variant V] [--all]
```

| Exit code | Meaning |
|---|---|
| 0 | written |
| 1 | no finding matches, it is already waived, or several match without `--all` |
| 2 | usage, import or write error |
