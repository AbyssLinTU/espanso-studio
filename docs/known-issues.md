# Known Issues and Limitations

Each item was confirmed by reading the code or by running it. Severity is a judgment.

## Data loss and integrity

1. Save rewrites the whole file (high). `stringifyYaml` emits only `{ matches: [...] }` with the keys the app understands. Lost on the first save: comments, other top-level keys such as `imports` and `global_vars`, and match keys such as `label`, `markdown`, `image_path`, `regex` and `triggers`. A match using `triggers: [":a", ":b"]` is loaded with an empty trigger and written back as `trigger: ""`, so the original triggers are gone. Nested params are mangled: a form `fields` map becomes a JSON string, and lists are joined with commas. The backup mitigates this only once, because a second save overwrites the single `.bak` file with the already-modified content.
2. Macro identity is the trigger (high). `deleteMacro` removes every macro with the same trigger, and saving a macro whose trigger equals another's overwrites that other macro. Editing finds its target by the original trigger.
3. Folder lost on edit (medium). `editMacro` does not load `folder`, and `saveMacro` builds the new macro without it, so editing a macro drops its `folder` value.
4. Triggers and variables not reset after save (low). `saveMacro` clears trigger text and replacement but not `triggerOptions` or `variables` (a later `resetEditor` does clear them).
5. Canvas to text is lossy (medium). Only one linear chain is compiled. Variables with no node are dropped. Legacy `script` variables become `shell` variables running `python`. Unknown variables become a "Var: name" text node and lose their content.
6. Form round trip bug (medium). A Quick text `Hi {{f.value}}!` with form variable `f` becomes `Hi {{f.value.value}}!` with a variable named `f.value` after Quick, Blueprint, Quick. Blueprint form nodes always emit `.value`, so multi-field forms cannot be built on the canvas.
7. Header trigger edits in Blueprint mode are overwritten by the trigger node label on sync or save.
8. The `.studio.json` sidecar is written on every save but never read (low). It costs I/O and adds a hidden file next to the user's configs.

## Error handling

9. I/O errors are swallowed (high). `safeInvoke` returns null on failure, so `saveFile` and `restart` never throw. The toast "Saved & restarted!" and the "Success: Espanso Reloaded!" toast in the sidebar appear even when nothing was written or Espanso failed to restart. The try/catch around `toast.promise` in IconSidebar cannot trigger for the same reason.
10. Startup parse errors are swallowed. An unparsable file leaves the macro list empty without a message, and a following save would overwrite the file with an empty list (the backup holds the original).
11. The save button's feedback is a timer of 400 ms, not the result of the save.
12. Undo and redo show their toast regardless of whether anything changed, and they cover the graph only.

## Security

13. `read_file` and `save_file` accept any file name without validation (high for a shared webview, low for the current closed UI). A name containing `../` or an absolute path escapes the match directory. The path is built with `PathBuf::join`, which also replaces the base entirely for absolute names.
14. `csp` is `null` in tauri.conf.json (medium). No Content Security Policy is applied to the webview.
15. Unused plugin permissions. The shell and fs plugins are registered and granted (`shell:allow-execute`, `fs:allow-read-text-file`, `fs:allow-write-text-file`, `shell:allow-open`), but the frontend uses only custom commands. They widen the attack surface without use.
16. The Windows installer executable is a committed binary run without signature or checksum verification, and the Linux installer downloads from the GitHub "latest" URL without checksum verification.

## Files and UI

17. Only the first file (alphabetically) is loaded (high for users with several match files). `fetchFiles` selects `files[0]`, and the component that would allow switching (src/components/layout/Sidebar.tsx) is not mounted. Macros in other files are unreachable from the UI and are untouched on disk.
18. Dead code: src/utils/yamlProcessor.ts, src/components/editor/TemplateNode.tsx, src/components/layout/Sidebar.tsx and the ambient module declaration for `react-resizable-panels`.
19. Live Preview approximates the saved YAML: it omits folder, quotes params, and shows random choices as a string.
20. `parserError` in the editor slice is never displayed.
21. Backup collision: `a.yml` and `a.yaml` would both back up to `a.bak`.
22. Window title is "Espanso Studio Pro" while the product name is EspansoStudio.

## Platform

23. macOS config path is not special-cased. The code uses `$XDG_CONFIG_HOME` or `~/.config/espanso`, whereas Espanso on macOS uses `~/Library/Application Support/espanso` (general Espanso knowledge, not verified here). On macOS the app may therefore edit a directory Espanso does not read.
24. The Python node runs the literal command `python`, which may not exist on systems that only provide `python3`.
25. Windows installation returns as soon as the installer is launched; the app does not wait or recheck.
26. "Installed" is reported when the Espanso config directory exists, even without the binary.
27. The README says "Vite 6" and "Windows | Linux" while the project pins Vite 7 and has macOS code paths.

## Performance and maintenance

28. Nine components call `useStore()` without a selector and re-render on every state change: App, HomeView, LivePreview, Canvas, EditorHeader, Sidebar, QuickEditor, BlueprintEditor and IconSidebar.
29. Rust unit tests exist for the assistant modules but CI does not run them, and there is no Tauri build in CI.
30. `nodes.test.ts` is untracked and the flowSlice.ts loop guard change is uncommitted.

## Assistant and Settings

31. Not verified against real providers. The chat, streaming, connection test and embeddings code is covered by unit tests and fixtures only. Behavior with OpenAI, Gemini, Anthropic, OpenRouter or a local Ollama server has not been confirmed end to end. Providers that do not expose an OpenAI-compatible `/chat/completions` and `/embeddings` at the configured Base URL will fail; the Anthropic and Gemini presets point to their compatibility endpoints.
32. Bundled docs path. The index is built from the docs folder found as a bundle resource (`docs` or `_up_/docs`) or, in development, next to src-tauri. If none is found, the index is built empty and answers have no sources. Bundled paths were not checked on every platform.
33. Plain http rule. Plain http is allowed only for loopback hosts (localhost, 127.0.0.1, ::1 and other loopback IPs). A server on another machine of your network over http, such as http://192.168.1.5, is refused, even for a keyless Custom preset. Use https there. The Settings warning only recognizes localhost and 127.0.0.1 as safe hosts.
34. A hostname other than `localhost` that resolves to a loopback address is not accepted for http.
35. Privacy. Questions, up to 12 messages of history and documentation excerpts are sent to the agent provider, and with "Include my macros" your triggers and replacements can be sent too. The index file and settings.json are not encrypted.
36. Chat history is in memory only and is lost on restart. Each question is answered from at most 5 excerpts, so broad questions can be incomplete.
37. Changing the embeddings model needs a manual Rebuild. Until then vector search is skipped and keyword search is used.
38. Macros in the index are a snapshot from the last Rebuild; saving or deleting macros does not update it.
39. The index status line is not refreshed automatically after the first-question auto build; reopen Settings to see it.

## Suggested priorities

1. Preserve unknown YAML by editing the parsed document in place (the unused `YamlProcessor` is a starting point) and keep timestamped backups.
2. Make `safeInvoke` failures visible for write operations.
3. Validate file names in the Rust commands.
4. Give macros a stable identity independent of the trigger and keep `folder`.
5. Restore file switching.
