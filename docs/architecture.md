# Architecture

## Overview

Espanso Studio is a Tauri 2 application. A Rust backend exposes seven commands for file access and process control and ten more for the AI assistant (settings, keys, connection test, index, chat). A React 19 frontend, built by Vite 7, renders the UI in the system webview and calls those commands through a single service module. There is no server. Network access at runtime is limited to the Espanso download in the Linux installer, the Google Fonts stylesheet referenced from index.html, and the requests to the AI providers you configure for the assistant (see [assistant.md](assistant.md)).

```
React UI (src/components)
   |  reads and writes
Zustand store (src/store, four slices)
   |  calls
EspansoService (src/services/EspansoService.ts)  --uses-->  parsers (src/parsers) and the yaml library
   |  invoke(...)
Tauri commands (src-tauri/src/lib.rs, installer.rs)
   |  std::fs, std::process
Espanso match directory and the espanso executable
```

## Layers

### Rust backend (src-tauri)

- src-tauri/src/main.rs: entry point, calls `app_lib::run()`. On Windows release builds the console window is suppressed.
- src-tauri/src/lib.rs: path resolution, file commands, restart, install detection, plugin registration.
- src-tauri/src/installer.rs: executable lookup and Linux/macOS installation. See [installer.md](installer.md).
- Cargo crate name `espanso-studio-pro`, library name `app_lib`, crate types staticlib, cdylib and rlib, minimum Rust 1.77.2.
- Dependencies: tauri 2.10, tauri-plugin-shell, tauri-plugin-fs, tauri-plugin-log, serde, serde_json, log, plus for the assistant: reqwest (rustls, streaming), tokio (sync, time), futures-util, rusqlite (bundled SQLite) with sqlite-vec, sha2 and keyring 3 (Secret Service, Keychain, Credential Manager; features sync-secret-service, vendored, crypto-rust).

### Assistant modules

- settings.rs: the `Settings` and `ProviderConfig` structs (camelCase JSON, defaulted fields), `settings.json` in the app config directory, keyring access (service `espanso-studio`, entries `agent` and `embeddings`), `validate_base_url` (https anywhere, http only on loopback), `redact` and `read_limited` (size-capped body reading). An unparsable settings file falls back to defaults, and the next save keeps a `settings.json.bak` copy of it.
- connection.rs: `test_connection`, a one-shot request to `chat/completions` or `embeddings` with a 20 second timeout and an 8 MiB body cap.
- chunker.rs: Markdown split by level 2 headings outside code fences, pieces of at most 3200 characters. Long sections are cut into bodies of up to 2800 characters, and each piece after the first starts with the tail (up to 400 characters, from a line start) of the previous piece as overlap.
- embeddings.rs: batched (64 inputs) calls to `/embeddings`, response parsing sorted by index, count check.
- index.rs: the SQLite index (`assistant-index.sqlite` in the app data directory), build, status, clear and hybrid search.
- prompt.rs: the system prompt, excerpt wrapping and sanitizing, source deduplication, history trimming to 12 messages.
- assistant/mod.rs: the streaming chat command, request building and cancellation.
- types/: all plain data types of the Rust side, one file per area (assistant, chunker, diagnostics, index, settings). The modules re-export them, so paths such as index::Chunk still work.
- assistant/sse.rs: the SSE parser and the helpers that read deltas, errors and finish markers.

Plugins registered in `run()`: shell, fs, and log (log only when `debug_assertions` is on, at level Info). The frontend does not import the shell or fs plugin packages; all I/O goes through custom commands.

### Tauri commands

All commands are registered in `tauri::generate_handler!` in lib.rs.

- `get_espanso_path()` returns the match directory as a string (config dir plus `match`). Config dir: `%APPDATA%\espanso` on Windows; on other systems `$XDG_CONFIG_HOME/espanso` if set and non-empty, else `$HOME/.config/espanso`. Fails with a message if the needed environment variable is missing.
- `list_yaml_files()` returns the sorted names of regular files ending in `.yml` or `.yaml` in the match directory. Non-recursive. A missing directory yields an empty list, not an error.
- `read_file(filename)` returns the file content as a string. Error: "Failed to read <name>: <os error>".
- `save_file(filename, content)` copies an existing target to a `.bak` file (extension replaced), then overwrites the target. Error strings come from the OS.
- `restart_espanso()` spawns `espanso restart` without waiting. Windows: `cmd /C "espanso restart"` with the CREATE_NO_WINDOW flag. Other systems: the executable from `find_espanso()` or plain `espanso` from PATH.
- `check_espanso_installed()` returns a boolean. See [installer.md](installer.md).
- `install_espanso(app)` is async. Windows launches the bundled `resources/espanso-installer.exe`. Linux and macOS run `installer::install_unix` on a blocking thread.
- `get_settings()` returns the settings plus `agentKeySet` and `embeddingsKeySet` booleans. `save_settings(settings)` writes `settings.json`.
- `set_api_key(kind, key)` and `clear_api_key(kind)` store or delete a key in the OS keychain. `kind` is `agent` or `embeddings`; an empty key is rejected.
- `test_connection(kind)` tests the saved settings of the agent or embeddings provider.
- `index_status()`, `rebuild_index(macros)` and `clear_index()` manage the documentation index. Rebuild and clear hold a mutex (`IndexLock`) so only one runs at a time.
- `assistant_ask(messages, onEvent)` streams a chat answer through a Tauri `Channel`. `assistant_cancel()` aborts the running request.

### Capabilities and security configuration

src-tauri/capabilities/default.json applies to the window `main` and grants: `core:default`, `shell:allow-execute` restricted to the command name `espanso` with cmd `espanso`, `fs:allow-read-text-file`, `fs:allow-write-text-file` and `shell:allow-open`. Custom commands defined in lib.rs are not governed by these entries. The shell and fs grants are not used by the frontend code. The assistant commands are custom commands and make their HTTP requests from Rust, so no webview network permission is involved.

src-tauri/tauri.conf.json sets `app.security.csp` to `null`, which disables the Content Security Policy. See [known-issues.md](known-issues.md).

Other configuration: product name EspansoStudio, identifier `com.abysslintu.espanso-studio`, window title "Espanso Studio Pro", initial size 800 by 600, `frontendDist` ../dist, dev URL http://localhost:5173, bundle targets "all", bundled resources `resources/*` and `../docs/*.md` (the documentation the assistant indexes), icons in src-tauri/icons.

### Service layer

src/services/EspansoService.ts exposes:

- `safeInvoke(cmd, args)`: dynamic-imports `@tauri-apps/api/core`, calls `invoke`, and on any error logs a warning and returns `null`. Outside Tauri (plain browser dev server) every call therefore returns null.
- `EspansoService.listFiles, readFile, saveFile, restart, checkInstalled` wrap commands through `safeInvoke`. `checkInstalled` returns true only when the result is exactly `true`.
- `EspansoService.install()` calls `invoke` directly so errors propagate to the install modal.
- `parseYaml(content)`: `parseDocument` then `parseMatches(doc.get('matches'))`. Rethrows after logging.
- `stringifyYaml(macros)`: `stringify({ matches: serializeMatches(macros) })`.

### Parsers

src/parsers converts between YAML nodes and the `MacroCard` model. See [parsers.md](parsers.md).

### State

src/store/useStore.ts builds one Zustand store from four slices. See [types-and-store.md](types-and-store.md).

### UI

- src/main.tsx mounts `App`.
- src/App.tsx: startup loading, install modal, global shortcuts, the save pipeline, layout of the three columns, view switching with Framer Motion transitions (variants in src/utils/animations.ts), toasts (sonner, bottom right, dark theme).
- src/components/layout: `IconSidebar`, `InstallModal`, `Sidebar` (not mounted anywhere).
- src/components/views: `HomeView`, `HelpView`, `AssistantView` (chat store, message bubbles, proposal card) and `SettingsView` (providers, keys, index controls).
- src/services/AssistantService.ts and SettingsService.ts: invoke wrappers for the assistant commands, including the channel handler for streamed events.
- src/parsers/macroProposal.ts: extracts and validates the `json` proposal block from a reply.
- src/components/home/MacroPlayground.tsx: the "Test your macros here..." field.
- src/components/editor: `EditorHeader`, `QuickEditor`, `BlueprintEditor`, `Canvas`, `CustomNode`, `LivePreview`, `TemplateNode` (not registered).
- src/hooks: `useWindowSize` (tracks window dimensions) and `useResize(initial, min, max)` (drag-resize of the preview column).
- src/utils/yamlProcessor.ts: a `YamlProcessor` class for AST-preserving updates. Nothing imports it.
- Styling: Tailwind CSS 4 through `@tailwindcss/vite`, with inline hex color classes in a dark palette.

## Runtime flows

### Startup

1. App mounts and shows the spinner until `ready`.
2. `fetchFiles` calls `checkInstalled`. If false, the install modal opens and loading stops.
3. Otherwise `listFiles`. If the list is non-empty it stores `fileList`, sets `activeFile` to the first entry, reads it, parses it and stores `macros`. A parse exception is swallowed.
4. `ready` becomes true and the UI renders.

### Editing

Home to editor: `editMacro(macro)` or `resetEditor()` fills the editor slice and sets `currentView` to editor and `editorMode` to quick. Quick edits write `replaceText` and `variables` directly. Blueprint edits write `nodes` and `edges` and recompile to `replaceText` and `variables` on every node data change. Details in [canvas-and-yaml.md](canvas-and-yaml.md).

### Saving

`saveMacro` validates and updates `macros`, then dispatches a `CustomEvent('espanso-save')` on `window`. App.tsx listens for it and runs `persistActiveFile(false)`, which serializes, writes the YAML, writes the sidecar and restarts Espanso. Ctrl+S outside the editor runs `persistActiveFile(true)` directly. `deleteMacro` uses the same event.

### Assistant question

1. `AssistantView` sends the conversation (history plus the new question) to `assistant_ask` together with a Tauri `Channel`.
2. Rust keeps only user and assistant messages with text, trims to the last 12, takes the newest user message as the search query, and checks the key and base URL (https, or http on loopback).
3. If the index file does not exist it is built from the bundled docs (no macros). A failure here is logged and ignored.
4. `hybrid_search` returns the top 5 chunks. The system prompt is built from the fixed rules plus the chunks wrapped in `<excerpt>` tags, marked as untrusted.
5. Rust POSTs `{base}/chat/completions` with `stream: true` and reads the response as server-sent events: it parses `data:` blocks, extracts `choices[0].delta.content`, stops on `[DONE]` or a `finish_reason`, and fails with "The response was cut off" if the stream ends without either. A 90 second idle timeout, a 32 MiB stream cap and a 1 MiB event buffer cap apply.
6. Each piece is sent to the UI as a channel event with a `type` of `delta`, then `sources`, then `done`, or `error` with a message (the key is redacted). The UI appends deltas to the message.
7. `assistant_cancel` signals the running request; the command stops waiting for the provider and sends the error event "Cancelled", which the UI ignores because it initiated the stop. Starting a new question also cancels any previous one.
8. When streaming has finished, the UI extracts a macro proposal from the reply. Apply calls `applyProposal`, which fills the editor slice and switches to the editor view in Quick mode.

### Index and hybrid search

The index is one SQLite file with these objects:

- `chunks` (id, source, heading, text, hash, origin where origin is `doc` or `macro`), `meta` (key and value: embedding model, base URL, dimension, update time).
- `chunks_fts`: an FTS5 virtual table over source, heading and text, kept in sync by triggers on insert and delete.
- `chunks_vec`: a sqlite-vec `vec0` virtual table with a float vector column, created on the first stored vector with the dimension of the embeddings model. sqlite-vec is registered once as an auto extension.
- A schema from an older layout (chunks table without AUTOINCREMENT) is dropped and recreated.

Search runs two queries and merges them with Reciprocal Rank Fusion with constant 60 (score is the sum of 1 / (60 + rank)): an FTS5 match using the question's words joined by OR, ordered by bm25, and a sqlite-vec nearest neighbour query (k = 20) when vectors are usable. The vector side is skipped when the stored model or base URL differs from the current setting, when no key is available for a preset that needs one, or when embedding the question fails.

Rebuild syncs chunks by a key of origin, source, heading and content hash, so unchanged chunks keep their vectors. Only chunks without a vector are embedded. A failed embeddings call leaves the keyword index usable and reports "Text search index is ready, but embeddings failed: ...".

The docs folder is found at runtime as the `docs` or `_up_/docs` resource of the bundle, or, in development, the `docs` directory next to src-tauri.

### Window events used as an internal bus

- `espanso-save`: store to App.
- `focus-search`: App (Ctrl+F) to HomeView.

## Responsive behavior

- Window width under 1200: live preview collapses automatically.
- Window width under 1024: Blueprint side panels collapse automatically.
- Window width under 600: Blueprint editor shows "Window Too Small".
- Window width under 900: icon sidebar shrinks to icons only.
