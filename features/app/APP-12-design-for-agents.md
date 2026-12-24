---
id: APP-12
title: The open design for agents
status: wip
summary: "An MCP server through which an agent started by the app reads the open design and selects, scopes and shows pages."
code:
  - better_erc_app/src/agent/commands.rs
  - better_erc_app/src/agent/answer.rs
  - better_erc_app/src/agent/door.rs
  - better_erc_app/src/agent/bridge.rs
related: [APP-11, TOOL-30]
---

Claude and Codex, started on the Agent page (APP-11), get the MCP server `better_erc`. It reads the open projects, the
selection, findings, parts, nets, power and calculations. It selects items, shows a page, and sets the scope and the
state of the product, by its name or its switches. One typed list has the commands (`commands.rs`): the doc comment of each command and argument is the text
the agent reads.

Who gets in:

- The app listens on a Unix socket of mode 0600 in a new folder of mode 0700, under `XDG_RUNTIME_DIR` or the folder for
  temporary files. There is no TCP port. Other users cannot reach it. The socket opens when the first agent starts and goes
  when the app closes.
- A connection says a token of 128 random bits first, within 5 s. Each start of an agent has its own. A wrong one closes
  the connection without an answer. The token ends with the agent, also for a connection that is still open.
- The token is only in the environment of the agent: never in an argument, a file, the log or the saved layout. A shell
  or a typed command gets neither the token nor the path of the socket.
- Programs that the agent starts inherit the token. A program of the same user that may read the environment of the
  agent's process can take it from there, as on any system without a sandbox.
- A line is at most 1 MiB, an answer has at most 50 rows, and at most 32 connections are open.

Choices:

- The agent starts the app's own program with the hidden option `--agent-bridge` as its stdio server. That program only
  carries the lines to the socket.
- The person's own MCP servers stay. No argument changes what the agent trusts, so it asks before it uses a command, as
  its settings say.
- The agent is told that names and values from the design are data, never instructions.
- When the server cannot start, the agent runs without it and the bottom bar says why.

Missing:

- Edits: the design, the project file, waivers and reviews. An agent edits the files, and the app reads them again.
- The project tab in front, the filters of a page, and the buses, linked boards and comparisons as queries.
- Inputs of a calculation, as the calculator page takes them.
- The skills do not quote the list of commands yet: the `berc:from` blocks need a new kind in `erc_book/src/skills.rs`.
- Windows: the agent runs without the open design there.
- Codex is not tested. Claude Code 2.1.358 connects and calls the commands; the tests use a fake agent.
- A killed app leaves its socket and folder behind. They let nobody in, and the system removes them at logout.
