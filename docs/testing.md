# Testing and CI

## Stack

Vitest with the happy-dom environment and global test functions, plus React Testing Library for the one component test. Run:

```bash
npm test
npm run test:coverage
```

## Current suite

Seven TypeScript test files and Rust unit tests inside the backend modules.

- src/services/__tests__/EspansoService.test.ts (14 tests): `parseYaml` and `stringifyYaml` round trips, trigger options mapping, form title to layout conversion, random choices splitting, backend wrappers with a mocked `invoke`, and the `null` return of `safeInvoke` on errors.
- src/store/__tests__/nodes.test.ts (38 tests): `syncQuickToBlueprint` and `syncBlueprintToQuick` for each node type, defaults, chain walking, cycle protection and round trips. This file is untracked in git.
- src/store/__tests__/useStore.test.ts (8 tests): store actions such as variable renaming, reconciliation, mode switching and macro saving.
- src/components/views/__tests__/HomeView.test.tsx (5 tests): rendering and search filtering of the home view.
- src/components/views/__tests__/SettingsView.test.tsx and AssistantView.test.tsx: the settings screen (providers, keys, index controls) and the chat view, with the services mocked.
- src/parsers/__tests__/macroProposal.test.ts: extraction and validation of proposal blocks, invalid blocks, and the shell and script check.
- Rust unit tests (`#[cfg(test)]` modules, run with `cargo test` in src-tauri): settings (partial JSON defaults, key-optional presets, redaction, URL validation), connection (endpoint, error messages, response checks, plain http refusal), embeddings (response parsing), chunker (heading split, fences, size limits), prompt (excerpt wrapping and sanitizing, history trimming), index (schema, sync, hybrid ranking) and assistant (SSE parsing, stream errors, cancellation, request body).

## What is not covered

- Rust test layout: small test sets stay inline in a `#[cfg(test)] mod tests` block at the end of the file. Large sets live in a sibling file declared with `#[cfg(test)] mod tests;`: `index/tests.rs`, `diagnostics/tests.rs`, `assistant/tests.rs` and `assistant/sse/tests.rs`. They are still child modules, so they can reach private items.
- Rust tests are not run by CI, which does not compile Rust. The file and installer commands in lib.rs and installer.rs have no tests.
- The assistant against real providers: all tests use mocked services or fixtures. See [known-issues.md](known-issues.md).
- App.tsx: shortcuts, the save pipeline, the install modal flow.
- Editor components (QuickEditor, BlueprintEditor, Canvas, CustomNode, LivePreview).
- The installer and path logic.
- Known-bug regressions, such as the form round trip producing `{{f.value.value}}` (see [known-issues.md](known-issues.md)).

## CI

.github/workflows/ci.yml runs on ubuntu with Node 20 and executes lint, `test:coverage` and `build`. There is no release workflow and no Tauri build in CI.

## Writing tests

- Drive the store with `useStore.setState` and `useStore.getState()`.
- Mock the backend by mocking `@tauri-apps/api/core`.
- `saveMacro` defers its work with `setTimeout(0)`, so tests need fake timers or an awaited tick.
- Node ids from `syncQuickToBlueprint` contain timestamps, so assert on `data` rather than ids.

## Manual checklist before a release

- Fresh start with no Espanso: install modal appears.
- Start with Espanso and a populated base.yml: macros listed.
- Create, edit, rename trigger and delete a macro; confirm the YAML on disk and the .bak file.
- Ctrl+B round trip with each node type.
- Ctrl+S in the editor and on the home view.
- Window resize across 600, 900, 1024 and 1200 pixels.
- Settings: save a key, confirm it survives a restart and is not in settings.json, test both connections, rebuild and clear the index.
- Assistant: ask a question and stop it mid-stream, ask for a macro, press Apply, and check the shell warning with a proposal that has a shell variable.
