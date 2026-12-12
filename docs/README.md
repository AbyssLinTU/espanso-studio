# Espanso Studio Documentation

Espanso Studio is a desktop application for creating and editing Espanso text-expander macros without writing YAML by hand. It is built with Tauri 2 (Rust) and React 19 (Vite 7, TypeScript, Tailwind CSS 4, Zustand 5, @xyflow/react 12, the `yaml` library). The application version is 1.0.3 (package.json, src-tauri/tauri.conf.json, src-tauri/Cargo.toml).

The app offers two ways to author a macro:

- Quick mode: a trigger field, a replacement text area, and buttons that insert variables.
- Blueprint mode: a node canvas where a macro is a linear chain of nodes that is compiled to the same replacement text and variables.

Both modes edit the same state and produce the same YAML. A live YAML preview is shown next to the editor.

## How to read this documentation

Documentation for people who use the application:

- [getting-started.md](getting-started.md): installing the app and Espanso, first launch, the install modal.
- [user-guide.md](user-guide.md): every screen, button and keyboard shortcut, step by step.
- [node-reference.md](node-reference.md): every Blueprint node type, its fields, defaults and resulting YAML.
- [assistant.md](assistant.md): the AI assistant, provider and embeddings setup, the local index, proposals and privacy.
- [recipes.md](recipes.md): practical macros with the exact YAML the app writes.
- [troubleshooting.md](troubleshooting.md): symptoms, causes and fixes.
- [faq.md](faq.md): short answers to common questions.
- [glossary.md](glossary.md): terms used across the documentation.

Documentation for people who work on the code:

- [architecture.md](architecture.md): layers, data flow, state slices, Tauri commands and capabilities.
- [canvas-and-yaml.md](canvas-and-yaml.md): how the canvas, the YAML and the save pipeline fit together.
- [types-and-store.md](types-and-store.md): TypeScript types and Zustand slices.
- [parsers.md](parsers.md): the YAML parsers and serializers in src/parsers.
- [installer.md](installer.md): Espanso detection and installation in Rust.
- [development.md](development.md): prerequisites, scripts, building and bundling.
- [testing.md](testing.md): what the test suite covers.
- [known-issues.md](known-issues.md): verified limitations and defects, including data-loss cases.

## Repository map

- src/App.tsx: application shell, startup loading, global keyboard shortcuts, save pipeline.
- src/components: views (home, help, assistant, settings), layout (icon sidebar, install modal), editors (quick, blueprint, canvas, nodes, live preview).
- src/store: Zustand store composed of four slices.
- src/parsers: conversion between YAML nodes and the MacroCard model.
- src/services/EspansoService.ts: file and Espanso commands. src/services/AssistantService.ts and SettingsService.ts: assistant chat, settings, keys and index commands.
- src/types: shared TypeScript types.
- src-tauri/src/lib.rs: file and process commands. src-tauri/src/installer.rs: Espanso lookup and installation. src-tauri/src/{settings,connection,index,chunker,embeddings,assistant,prompt}.rs: the assistant backend.
- src/parsers/macroProposal.ts: parsing of macro proposals from assistant replies.
- src-tauri/capabilities/default.json and src-tauri/tauri.conf.json: permissions and app configuration.

## Important caveat

The application rewrites the whole YAML file from its own in-memory model every time it saves. Anything the model does not represent is lost on save. Read [known-issues.md](known-issues.md) before pointing the app at match files you care about. A single backup (`.bak`) is made on each save, but it is overwritten by the next save.
