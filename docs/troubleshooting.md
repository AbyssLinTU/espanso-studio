# Troubleshooting

## The "Espanso Not Found" dialog appears

- The app looks for the executable on PATH, in `~/.local/bin`, `/usr/local/bin`, `/opt/homebrew/bin` and the macOS app bundle, and on Windows in Program Files and `%LOCALAPPDATA%`. It also accepts an existing Espanso config directory as proof of installation.
- Click "Install Now" or install Espanso manually (see [getting-started.md](getting-started.md)), then restart Espanso Studio. The check runs only at startup.
- Running the UI in a plain browser always shows this dialog because backend calls return null.

## "Installation failed: ..."

- Linux, "Download failed": check network access to github.com and that `curl` is installed.
- Linux Wayland: only the X11 AppImage is installed, so expansion may be limited in native Wayland apps. For full Wayland support install the official Wayland deb package from the Espanso releases page.
- macOS: without Homebrew the app opens the Espanso install page instead. Install Homebrew or follow the page. Grant Accessibility permission in System Settings.
- Windows: the bundled installer is only launched. Complete its wizard, then restart the app.

## The macro list is empty

- The match directory has no `.yml` or `.yaml` file. Create `base.yml` there (see [getting-started.md](getting-started.md)).
- The first file could not be parsed. Parse errors are not shown. Validate the YAML in an editor. Do not save from the app in this state, because it would write an empty list (the previous content is kept in the `.bak` file).
- Only the first file alphabetically is loaded. Macros in other files do not appear.

## A macro does not expand in other applications

- Confirm Espanso runs: `espanso status` in a terminal. Start it with `espanso start`.
- The app confirms "Saved & restarted!" even when the write or restart failed. Check the file in the match directory and run `espanso restart` manually.
- Check `espanso log` for a configuration error.
- Triggers with `word` enabled expand only at word boundaries.
- Linux X11 may need `xdotool` and `xclip` (general Espanso requirement).
- macOS: the app may be editing a directory that Espanso does not use, see [known-issues.md](known-issues.md), item 23. Check `espanso path`.

## My comments, imports or other keys disappeared

Espanso Studio rewrites the file with only the macros it understands. Restore from the `.bak` file next to the YAML if you have not saved again, since a second save overwrites it. See [known-issues.md](known-issues.md), item 1.

## Saving shows an error toast

- "Trigger and replacement are required": both fields must be non-empty.
- "Random variable needs choices" and form layout messages: fill the fields shown in the Variable Settings panel (exact wording in [user-guide.md](user-guide.md)).
- "No file selected – cannot save": no YAML file was loaded.
- "Save failed: ...": a serialization error. I/O errors do not reach this message.

## Blueprint mode shows "Window Too Small"

Enlarge the window to at least 600 pixels wide. Below 1024 pixels the side panels collapse; expand them with their toggles.

## Blueprint changes disappear or look different after switching modes

Switching from Quick to Blueprint rebuilds the canvas from the text, so manual layouts are lost. Disconnected nodes and extra branches are ignored when returning to Quick. Keep one chain from the trigger node.

## A form variable shows `.value.value`

This is a known round trip bug, see [known-issues.md](known-issues.md), item 6. Edit the replacement text in Quick mode and use `{{form.value}}` once.

## A shortcut does nothing

- Except for Ctrl+S, shortcuts are ignored while the cursor is in a text field. Click outside the field first.
- Ctrl+F works only on the home view.
- Undo and redo affect only the canvas graph.

## Assistant and Settings

- "No API key is set for the agent. Add it in Settings.": save a key for the Agent provider. Ollama and Custom presets work without one.
- "Refusing to send an API key over plain http": the Base URL uses http on a host other than localhost, 127.0.0.1 or ::1. Use https or a loopback address.
- "HTTP 401" or "403": the key is wrong or lacks access. "404": check the Base URL (it must be the API root, usually ending in /v1) and the model name. "429": rate limit or quota.
- "Cannot connect to <url>" or "Request timed out after 20 seconds": the server is not reachable. For Ollama, check that it is running.
- "Response has no completion choices" or "Unexpected response from provider": the endpoint is not OpenAI compatible for chat completions.
- "The response was cut off": the stream ended without a finish marker. Try again or use another model.
- "The provider stopped responding for 90 seconds": the provider stalled. Ask again.
- Saving or reading a key fails with a keychain error: on Linux a Secret Service provider (GNOME Keyring or KWallet) must be running and unlocked.
- Answers have no source chips and the hint says the index is empty: open Settings and press Rebuild. If it stays empty, the bundled docs folder was not found, see [known-issues.md](known-issues.md).
- "Text search index is ready, but embeddings failed: ...": the keyword index works. Fix the embeddings settings and press Rebuild, or leave embeddings unconfigured.
- "Embedding dimension changed from X to Y. Rebuild the index.": press Clear, then Rebuild.
- "The proposed macro could not be read": the assistant's JSON block is invalid. Ask it to repeat the block in the required format.
- Rebuild keeps showing "keyword search only": no embeddings key is saved (for presets that need one) or the embeddings call failed.

- To see which step fails, open Settings, scroll to Diagnostics and press Run self-test. The assistant calls list shows what each recent question retrieved and how it ended. See "Checking that it works" in [assistant.md](assistant.md).

## Development problems

- Port 5173 in use: the dev server uses a strict port and fails instead of choosing another. Stop the other process.
- Missing system libraries on Linux when building: run `scripts/setup-linux.sh` or install the Tauri 2 prerequisites listed in [development.md](development.md). The keyring crate is built with its vendored D-Bus option, which can also need `libdbus-1-dev`.
- `tsc -b` failures in `npm run build` block the bundle. Fix type errors first.
