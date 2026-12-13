# Agent Instructions

Guidance for AI agents and contributors working on Espanso Studio (Tauri 2 + React 19).

## Linux build prerequisites

`npm run tauri dev` and `npm run tauri build` link against GTK and WebKit. If the Rust build fails with errors like the following, the system development libraries are missing:

```
rust-lld: error: unable to find library -lgtk-3
rust-lld: error: unable to find library -lwebkit2gtk-4.1
rust-lld: error: unable to find library -lsoup-3.0
rust-lld: error: unable to find library -ljavascriptcoregtk-4.1
```

`cargo check` passes without them because it does not link, so a green check does not prove the app builds.

Install them on Debian and Ubuntu:

```
./scripts/setup-linux.sh
```

The script runs `sudo apt install` for `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libjavascriptcoregtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxdo-dev`, `libssl-dev`, `libdbus-1-dev`, `build-essential`, `curl`, `wget` and `file`.

Rules for agents:

- Never run `sudo` yourself. If the libraries are missing, ask the user to run `./scripts/setup-linux.sh` in a normal terminal (a terminal is required for the password prompt).
- Do not treat this link error as a code defect and do not change Rust code to work around it.
- Fedora and Arch use different package names; see https://v2.tauri.app/start/prerequisites/.

The assistant stores API keys with the `keyring` crate (`sync-secret-service` with `vendored`, see `src-tauri/Cargo.toml`). That build compiles D-Bus support and may need the D-Bus development headers, which is why `libdbus-1-dev` is in the script. If linking fails on dbus or `libdbus-sys`, run the script again or install `libdbus-1-dev`.

## Rust modules

All in `src-tauri/src`:

- `lib.rs`: file and Espanso process commands, plugin setup, managed state, command registration.
- `installer.rs`: Espanso lookup and installation.
- `settings.rs`: settings.json, keyring access, base URL validation (https, or http on loopback only), key redaction, size-limited body reading.
- `connection.rs`: the Test connection command for the agent and embeddings providers.
- `chunker.rs`: Markdown chunking by level 2 headings.
- `embeddings.rs`: batched calls to an OpenAI-compatible `/embeddings` endpoint.
- `index.rs`: SQLite index with FTS5 and sqlite-vec, rebuild, status, clear, hybrid search with Reciprocal Rank Fusion.
- `prompt.rs`: system prompt, excerpt sanitizing, history trimming.
- `assistant/mod.rs`: streaming chat command through a Tauri Channel, cancellation. `types/`: all plain Rust data types (structs and enums), one file per area; put new data types there. `assistant/sse.rs`: SSE parser.

The frontend counterparts are `src/components/views/AssistantView.tsx`, `SettingsView.tsx`, `src/services/AssistantService.ts`, `SettingsService.ts` and `src/parsers/macroProposal.ts`. Details are in `docs/assistant.md` and `docs/architecture.md`. The assistant indexes `docs/*.md`, so keep those files accurate.

## Verification before reporting work as done

- `npx tsc -b`
- `npx eslint src`
- `npx vitest run`
- `cargo check` in `src-tauri`
- `cargo test` in `src-tauri` (needs the system libraries above)
- Rust unit tests: keep short sets inline in `#[cfg(test)] mod tests`; move sets of about ten tests or more to a sibling `tests.rs` declared with `#[cfg(test)] mod tests;`

## Conventions

- No code comments, except eslint-disable directives where required.
- No emojis in code, docs or commit messages.
- Types live in `src/types`; the store is split into slices in `src/store/slices`; YAML parsing and serialization live in `src/parsers`.
- Documentation is in `docs/`. Update it when behavior changes.
