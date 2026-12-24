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

Each change is one line, and the counts come last:

```text
v1 -> v2

Parts
  changed R1: Value 10k -> 22k

BOM lines
  new     22k, R_0402_1005Metric: 1 part
  gone    10k, R_0402_1005Metric: 1 part

Nets: no change
Parts: 1 changed
BOM lines: 1 new, 1 gone
```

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
