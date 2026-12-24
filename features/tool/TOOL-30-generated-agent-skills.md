---
id: TOOL-30
title: Agent skills from one source
status: done
summary: "The agent skills in `.agents/skills`, written from the command definitions, the checks and the book ([docs/development.md](docs/development.md))."
code:
  - erc_book/src/skills.rs
  - erc_checks/src/meta.rs
  - berc/src/cli/mod.rs
tests:
  - berc/tests/docs.rs
related: [TOOL-4, TOOL-24]
---

Each skill is a few hand-written sentences around `berc:from` blocks. `just skills-text` writes the blocks, and
`just lint` fails when one is stale, or when a command or a finished feature is in no skill.

`Need::give` says how to provide data that a check lacks, for the report and the skill alike. A test parses every
`berc` command line in the book and the skills with the command definitions.
