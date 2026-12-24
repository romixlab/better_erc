---
id: CFG-14
title: Settings and findings of linked boards
status: done
summary: "A linked board brings its own project file, waivers and parts snapshot; what it has by itself is counted, not listed ([docs/part-internals.md](docs/part-internals.md#findings-a-linked-board-has-by-itself))."
code:
  - erc_checks/src/link/own.rs
  - erc_checks/src/link/settings.rs
  - erc_checks/src/link/names.rs
  - erc_checks/src/link/project.rs
  - erc_checks/src/project_file/waiver.rs
related: [NET-13, NET-29, NET-31, CFG-11]
---

The host's report lists what concerns the host or a joint. What a linked board has by itself is counted for that board in one line, in JSON marked with `linked_own`, and listed with `berc check --linked` or "Linked boards" on the Findings page.

How "by itself" is known: each linked board is checked alone, with its own files, and the findings are compared by fingerprint. The subjects of a finding do not tell. An input inside the linked board can be open only because the host leaves its connector open, and that is a finding for the host. The run alone is one more analysis per linked definition, however many instances it has, and the definitions run side by side.

A finding of the joined boards counts as the linked board's own only when all of this holds:

- All its subjects are on that board, on nets that cross no link. A net that is a ground on every board it joins does not count as crossing one.
- The run alone has the same fingerprint, the same states, and the same confidence.
- It is not of a worse severity than alone, unless a project file sets the severity.

The host's file goes over the linked board's, fact by fact. Two stated voltages of one joined net that cannot both hold give a note.

A joined net has the host's own name in a fingerprint. Waivers and baselines with the older joined names still match. A waiver in a linked board's file covers only what lies inside that board.

Missing:

- The checks on the joined boards use the host's settings. A threshold that only the linked board's file relaxes gives a finding on the host's report.
- The counts per part and the item pages of the app include what a linked board has by itself.
