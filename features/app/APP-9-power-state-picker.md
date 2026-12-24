---
id: APP-9
title: State selector
status: wip
summary: "The state of each project, shown and changed in the bottom bar, applies to every view."
code:
  - better_erc_app/src/views/states/selector.rs
  - better_erc_app/src/session/request.rs
related: [NET-5, NET-29, VIEW-57]
---

The bottom bar says the state now in a few words: `Everything on`, the name of a named state, or what is switched, such
as `sensor detached, 2 supplies off`. It is marked when it is not Everything on.

A click opens Everything on, the named states, then the switches in their three groups, each to turn. A long list has a
filter. A combination is never an entry of its own. The last line opens the States page.

There is one state for each project. Every page follows it, and it opens again with the project.

Missing: until the first full check of the change.
