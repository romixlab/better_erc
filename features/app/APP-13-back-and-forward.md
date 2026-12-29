---
id: APP-13
title: Back and forward
status: done
summary: "*Go back* and *Go forward* step through the pages, projects, sheets, selections, filters and trace starts, also with the side buttons of the mouse."
code:
  - better_erc_app/src/session/history.rs
  - better_erc_app/src/app.rs
related: [APP-2, APP-8, VIEW-6, VIEW-13]
---

*Alt+Left* and *Alt+Right*, the back and forward buttons of the mouse, and two actions in the *View* menu. At either end
the action is disabled and says why.

- A step is a change of the page, the project tab, the selection, the filters of the pages with the open sheet, or the
  start of the trace. All that changes in one frame is one step. The sheet that opens for a selection, and the rail that
  the Power page selects for its filter, belong to the step that led to them.
- Pan, zoom, hover, edits and the power state are no steps. A sheet comes back with the pan and zoom it was left with.
- A new step after a step back drops the later ones. The last 100 steps are kept, for this run of the app only.
- A place whose project is closed, or whose selected items, sheet or trace start are gone, is skipped. Of a selection
  that is partly gone the rest comes back.
- A text field keeps *Alt+Left* and *Alt+Right*, and so does the terminal of the Agent page while it has the keyboard.
  The buttons of the mouse work there too. A click in the list of the Trace page puts the keyboard into its field.

Missing: the filter of a view whose scope picker shows another project than the tab in front, the entry of the
Calculations page, and the mouse buttons over a view in a window of its own.
