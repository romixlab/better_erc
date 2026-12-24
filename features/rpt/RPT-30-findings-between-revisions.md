---
id: RPT-30
title: Findings between revisions
status: done
summary: "The findings that are new and gone between two revisions of a design, or two saved reports: `berc diff --findings`."
code:
  - better_erc/src/diff/revision_findings.rs
  - better_erc/src/diff/git.rs
  - berc/src/cli/diff.rs
related: [RPT-18, VIEW-50]
---

Both sides are checked by the same better_erc, each with its own project file. Findings match by their fingerprints. A
waived finding is not new; one that is waived in one of the two only is told as that.

A git revision is written to a temporary directory for the check and removed after it: the design, its linked boards, its
libraries and its parts snapshot, within limits on the files and their size. No checkout changes. A linked board outside
the repository has no older state, so the findings cannot be compared then.

`berc diff --findings old.json new.json` compares two reports of `berc check --format json` without a new run.
