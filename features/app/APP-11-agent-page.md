---
id: APP-11
title: Agent page
status: wip
summary: "Claude Code, Codex, a shell or a typed command in a terminal of the app, in the folder of the design in front."
code:
  - better_erc_app/src/agent/mod.rs
  - better_erc_app/src/views/agent/mod.rs
related: [APP-1, APP-12]
---

The start page offers *Claude*, *Codex*, *Shell* and *Command*. A program that is not found stays listed, with its
buttons off and the folders searched. *Search again* finds one that was installed meanwhile. *Resume Claude…* and
*Resume Codex…* open the agent's own list of conversations.

Choices:

- One program for each open project. It belongs to the session, not to a tile: it goes on while another page or project
  shows, and when its tile is closed. A second tile on the same project offers to take the program over, as two tiles
  would fight over the size of the screen.
- The programs are searched in `PATH` of the login shell, then in the folders of the agents' installers, npm and
  Homebrew. A relative folder in `PATH` is skipped, as it would run a file that came with a design.
- The login shell is asked for its environment once, when the page first shows, on a thread and for at most 5 s. Without
  an answer the programs get the app's environment, and the page says why. No value is logged.
- A typed command is split at spaces and quotes. No shell reads it.
- Closing the project or the window while a program works asks once, in one dialog. After
  *Keep open* the terminal has the keyboard again. Else the program is hung up and killed
  after 3 s; the app waits for that before it exits.
- An ended program keeps its text until something else starts. *Resume* goes on with the same conversation of Claude,
  and with the last one of the folder in Codex.
- Nothing is saved: no command line, environment, text or conversation id. After a restart of the app *Resume Claude…*
  leads to the old conversations. Nothing starts by itself.
- While the terminal has the keyboard, the program gets the keys before the app: Ctrl+O, Ctrl+W, Ctrl+Tab, Escape and
  F1 to F12 too. The app keeps the chords with Ctrl+Shift (on macOS those with Command). Ctrl+Shift+K reaches its
  action on Ctrl+K, as nothing else has that chord; Ctrl+Shift+O stays *Open folder…*. Ctrl+Shift+C, V and F copy, paste and search in the terminal. After the program ended all keys
  are the app's.
- No argument changes what an agent trusts, its sandbox or its permissions. The agent asks for those itself.

Missing:

- More than one program for a project.
- A sign on the page's icon when an agent waits for an answer, its notices and its bell.
- On Windows the search and the start are written but not tested.
