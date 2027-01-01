# The Agent page

The Agent page runs Claude Code, Codex, your shell, or a command that you type. The program runs in a terminal, in the folder of the project in front. The page shows that folder before anything starts.

A program that the app cannot find stays in the list, and the page names the folders searched. After an install, choose "Search again".

While you type in the terminal, the program gets the keys first. To use a shortcut of the app there, add Shift: Ctrl+Shift+K opens the search as Ctrl+K does elsewhere. Ctrl+Shift+O stays "Open folder…", so choose "Open…" in the File menu. On macOS, the shortcuts with Command stay with the app.

The program goes on while you look at another page or project. When you close its project or the app, the app asks first. Then it hangs up, as closing a terminal does, and kills the program after 3 seconds if it still runs.

When a program has ended, its text stays on the page. "Resume" goes on with the agent's last conversation, and "Start again" begins a new one. After a restart of the app, "Resume Claude…" and "Resume Codex…" show the agent's own list of conversations.

The app saves nothing of a program: not its command line, its environment, or its text. It does not change what an agent may do. The agent itself asks for your permission, as it does in any terminal.

## What the agent sees of the open design

Claude Code and Codex can ask the app about the open projects: their findings, parts, nets, power tree, and calculations, and what you have selected. They can also select items, show a page, and set the scope or the state. So you can ask "what is wrong with the net I selected?" or "show me the converter that feeds this part".

The agent cannot change the design, the project file, waivers, or reviews through the app. When it edits the files in the folder, the app reads them again.

Only an agent that the app started gets this access, and only while it runs. A shell or a command that you type gets none. The access is local to your computer, and other users of the computer cannot use it. Programs that the agent starts can use it too.

This access does not work on Windows yet. The agent runs there without it.
