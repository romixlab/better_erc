# Compare two revisions

A review of a changed board starts with one question: what is different? `berc diff` answers it for the circuit instead of the files. It lists the findings that are new or gone, the nets, the parts, and the lines of the bill of materials (BOM) that changed.

## Choose what to compare

`berc diff` compares two states of a design. A state is what is on disk, or a git revision: a commit, a branch, or a tag.

| Command | What it compares |
|---|---|
| `berc diff hw/board HEAD` | The last commit with the files on disk |
| `berc diff hw/board v1.0` | The tag `v1.0` with the files on disk |
| `berc diff hw/board v1.0 v1.1` | Two revisions, whatever is on disk |
| `berc diff old/board new/board` | Two designs, the older one first |

An existing file or directory is always taken as a design. If a branch has the same name as a directory, write `refs/heads/NAME`.

Git is only read: your checkout, your index, and your uncommitted changes stay as they are. The boards linked in [the project file](project-file.md) are compared too, each under its name.

Two designs with `--nets` alone are the exception, in text and JSON: only the nets of their own boards are compared, by their pins. This also works for designs from different programs, such as a schematic and a Smart PDF.

By default all four sections are compared. Name one or more to get only those: `--findings`, `--nets`, `--parts`, and `--bom`. Findings take the longest, because both states are checked.

## Read the result

Each change is one line, and the counts come last. Here `before` is the [demo board](start.md#get-the-demo-boards) as it was drawn, compared with the board after its resistor was corrected:

<!-- berc:run fixed | berc diff before sensor_node | width 150 -->

```console
$ berc diff before sensor_node
before -> sensor_node

Findings
  gone    error RAIL-2: +3V3 is named for 3.3 V but the divider R3 and R4 sets U2 to 3.933 V (net +3V3, part R3, part R4, part U2)
  gone    error RATE-11: U3 (STM32G0B1KBT6) VDD/VDDA gets up to 4.069 V from +3V3, above its absolute maximum of 4 V (net +3V3, part U3)
  gone    warning RATE-11: U4 (OPT4060DTSR) VDD gets up to 4.069 V from +3V3, above its operating maximum of 3.6 V (net +3V3, part U4)

Parts
  changed R4: Mpn RC0402FR-07120KL -> RC0402FR-07150KL; Value 120k -> 150k

BOM lines
  new     RC0402FR-07150KL: 1 part
  gone    RC0402FR-07120KL: 1 part

Findings: 3 gone, 46 the same
Nets: no change
Parts: 1 changed
BOM lines: 1 new, 1 gone
```

<!-- berc:run-end -->

One resistor was changed on purpose, and the report shows that nothing else did. It also shows what the change brought: an error is gone, and so are the two findings that followed from it.

A change is said once. When a part is new, its pins are listed with the part. The nets that gained only those pins are not repeated; a note says how many there are. When pins went from one net to another, that is one line and not a change of each net.

## Write a revision report

A revision report is the same comparison as a Markdown page, for a release or a pull request:

```sh
berc diff hw/board v1.0 v1.1 --format md > changes.md
```

The counts come first, so a reader sees the size of the change before its details. The findings follow, then the nets, the parts, and the BOM lines. For another program, `--format json` has the same content.

## Compare two saved reports

A continuous integration (CI) job often keeps the report of each run. Two reports of `berc check --format json` compare without checking anything again:

```sh
berc diff --findings old.json new.json
```

A finding is recognized by its fingerprint, so it stays the same finding when its text changes slightly. Waived findings are not listed as new.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Both states are the same in the sections compared |
| 1 | Something is different |
| 2 | A state could not be read, or a linked board could not be compared |

To see the changed lines of the KiCad files themselves, set up [readable git diffs](git-diffs.md).
