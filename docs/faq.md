# FAQ

## What is Espanso Studio?

A desktop editor for Espanso text expansion macros. It reads the YAML files in your Espanso match directory, lets you edit macros in a form (Quick mode) or as a node chain (Blueprint mode), and saves them back and restarts Espanso.

## Is it an official Espanso project?

No evidence of that in the repository. It is an independent app that calls the `espanso` command line tool.

## Which platforms are supported?

Windows and Linux have full code paths. macOS has install and restart code but the config path is not macOS-specific (see [known-issues.md](known-issues.md)).

## Where are my macros stored?

In the Espanso match directory: `%APPDATA%\espanso\match` on Windows, otherwise `$XDG_CONFIG_HOME/espanso/match` or `~/.config/espanso/match`. The app edits the first YAML file alphabetically, usually `base.yml`.

## Can I edit several files?

Not from the UI at the moment. Only the first file is loaded.

## Will my comments and other settings be kept?

No. Saving writes only `matches` with the fields the app supports. Keep a copy of complex files. The previous version is stored once as a `.bak` file.

## What is the `.studio.json` file?

A hidden sidecar written next to the YAML with the canvas nodes and edges. The app never reads it. It is safe to delete.

## What do the three trigger options mean?

- Word: expand only when the trigger is typed as a whole word (`word: true`).
- Case sensitive: match the exact letter case (`case_sensitive: true`).
- Propagate case: adapt the replacement to the case typed (`propagate_case: true`).

## What are the shortcuts?

Ctrl+S save, Ctrl+B switch mode, Ctrl+Z undo, Ctrl+Shift+Z or Ctrl+Y redo, Ctrl+H home, Ctrl+N new macro, Ctrl+F search, Esc close the editor. On macOS the Cmd key works in place of Ctrl. Full list in [user-guide.md](user-guide.md).

## Does Ctrl+S restart Espanso?

Yes. Saving runs `espanso restart` after writing the file.

## Can I use several fields in one form?

In Quick mode, yes: write `{{form.name}}` and `{{form.body}}` and use a layout like `Name: [[name]] Message: [[body]]`. See [recipes.md](recipes.md). The Blueprint form node always emits `.value`.

## Why does the Python node not run on my system?

It runs the literal command `python`. Change the command in the shell node to `python3 ...` if needed.

## Does the app need the internet?

Only for the Linux installer download, the web font in index.html, and the Assistant, which sends requests to the AI providers you configure (a local server such as Ollama keeps them on your machine). Editing macros works offline. See [assistant.md](assistant.md) for what the assistant sends.

## How do I report or fix a bug?

See [known-issues.md](known-issues.md) first, then [development.md](development.md) and [testing.md](testing.md).
