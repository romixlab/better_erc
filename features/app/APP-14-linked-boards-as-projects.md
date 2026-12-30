---
id: APP-14
title: Linked boards as projects
status: done
summary: "Each board that a design links opens once as a project of its own, a tab behind the design."
code:
  - better_erc_app/src/session/linked.rs
  - better_erc_app/src/panels/projects.rs
  - better_erc/src/workspace/source.rs
related: [APP-1, NET-13, NET-31, VIEW-47]
---

A design that the person opened, or that the last run had open, opens the boards it links after each load of it,
straight or through another one. The design's tab stays in front.

- Each file is offered once for a design, and what was offered is saved with it. A tab that is closed stays closed after a
  reload, a restart and a change of the project file. A board linked later opens then.
- A design has one file, whichever of its files opens it: the `.kicad_pro` where there is one, else the root
  `.kicad_sch` (`design_file`). So a board that is open already, or linked twice, opens no second time.
- A project opened this way opens no boards itself, so two designs that link each other end there. When the person opens
  its file by hand, its tab comes to the front and counts as opened by the person.
- *Open linked boards* in the menu of a tab opens those that are not open. It is disabled with the reason when all are
  open, none is linked or the design is not read. The tooltip of a tab names the design that opened it.
- Closing the design closes nothing else. A design that is closed and opened again starts anew.
- *Open linked boards as projects* in the settings is on by default. Turned on, it opens those of the open designs too.
- The boards wait in the queue of the workspace, which loads two projects at a time.

A linked board that cannot be read fails the load of the design, which says why, and gets no tab.
