# Canvas and YAML

This document explains how a macro moves between the Quick form, the Blueprint canvas, the YAML text and the disk.

## The shared model

Both editors operate on four pieces of editor state (src/store/slices/editorSlice.ts): `triggerText`, `triggerOptions`, `replaceText` and `variables`. A macro in the list is a `MacroCard` with the same fields plus an optional `folder`. The canvas (`nodes`, `edges` in the flow slice) is a second representation of `replaceText` and `variables`. It is derived, not authoritative.

## Node data

Each canvas node has type `customNode` and a `data` object (`CustomNodeData` in src/types/editor.ts):

- `nodeType`: one of `trigger`, `T`, `D`, `$`, `F`, `C`, `?`, `#`, `&`.
- `label`: display label. For the trigger node it is the trigger text.
- `varName`: variable name for non-text nodes.
- Type-specific fields: `text`, `format`, `cmd`, `layout`, `title` (legacy), `choices`, `path`, `echo`.
- `originalText`: the token the node was created from (informational).

Field-by-field behavior is in [node-reference.md](node-reference.md).

## syncQuickToBlueprint

Defined in src/store/slices/flowSlice.ts and called by `setEditorMode('blueprint')` when leaving Quick mode.

1. Creates a trigger node with id `trigger-start` at (100, 150). Its label is the trigger text or `:keyword` when empty.
2. Splits `replaceText` with the pattern `/(\{\{[^}]+\}\})/g` and drops empty parts.
3. For each part, creates a node at y 150 and x starting at 450, advancing 350 per node. Node id: `node-<timestamp>-<index>`.
4. Placeholders are resolved against `variables` by the name before the first dot. The resulting type mapping is: date to D, shell to $ (or # when `cmd` starts with `python`), clipboard to C, form to F, random to ?, script to #, echo to &. An unknown name becomes a T node labelled "Var: <name>".
5. For variable nodes, the variable params are spread into the node data (so `format`, `cmd`, `layout`, `choices`, `echo` become node fields), `varName` is set to the full text inside the braces (for example `form.value`), and for # nodes `path` is taken from `params.path` or extracted from `cmd` with the pattern `python\s+"?([^"]+)"?`.
6. Creates an edge from each node to the next, forming one chain.
7. Replaces `nodes` and `edges` wholesale. Any previous canvas, including manual layout, is discarded.

## syncBlueprintToQuick

Called when leaving Blueprint mode, on every `updateNodeData` while in Blueprint mode, after undo and redo in Blueprint mode, and at the start of `saveMacro` in Blueprint mode.

1. Finds the node with `nodeType === 'trigger'`. If none exists, returns without changes.
2. If the trigger label is not `Trigger`, copies it into `triggerText`.
3. Walks from the trigger node: find the first edge whose `source` is the current id, take its target. Stops if there is no edge, no node, or a node already visited.
4. T nodes append `data.text`. Other nodes append `{{name}}` (`{{name.value}}` for F) and add a variable. The id of the variable is the node id.
5. Per-type defaults and the resulting variable types are listed in [node-reference.md](node-reference.md).
6. Sets `replaceText` to the compiled text and `variables` to the new list. Variables that exist in Quick mode but have no node are dropped.

Consequences:

- Only a single linear chain is supported. A node with several outgoing edges contributes only its first edge. Unconnected nodes are ignored.
- Compilation is lossy for Quick-only constructs: unknown placeholders are dropped, and `script` variables become `shell` variables.
- Round trips are covered for date, shell, clipboard, random and echo (src/store/__tests__/nodes.test.ts). They are not lossless for forms. A placeholder `{{f.value}}` becomes a node with `varName` `f.value`, and compiling back yields `{{f.value.value}}` and a variable named `f.value`. See [known-issues.md](known-issues.md).

## Undo and redo

The flow slice keeps `past` and `future` stacks of `{ nodes, edges }` snapshots, capped at 50. `takeSnapshot` runs before: node changes other than pure selection changes (this includes every position update during a drag), every edge change, `onConnect`, `addNode` and `updateNodeData`. Taking a snapshot clears `future`. Undo and redo swap the arrays and, in Blueprint mode, recompile.

Snapshots contain only the graph. Trigger text, options, text area content and variables are not part of history.

## The save pipeline

### 1. saveMacro (src/store/slices/filesSlice.ts)

1. In Blueprint mode call `syncBlueprintToQuick`.
2. In a `setTimeout(0)` callback, reread the state and validate:
   - trigger and replacement must be non-empty after trimming;
   - each `random` variable needs non-empty choices;
   - each `form` variable needs a layout different from `[[Input]]` or a title.
3. Build `newMacro` from `triggerText`, `replaceText`, `triggerOptions`, `variables`. It has no `folder`.
4. Find the existing index: by `originalTriggerText` when set, otherwise by `triggerText`. Replace in place, or prepend when not found.
5. Set `macros`, clear `originalTriggerText`, `triggerText`, `replaceText`, set `currentView` to home. `triggerOptions` and `variables` are not cleared here.
6. Dispatch `espanso-save`.

### 2. persistActiveFile (src/App.tsx)

1. Read `activeFile`, `macros`, `nodes`, `edges` from the store. Without an active file: toast "No file selected – cannot save" and return.
2. `EspansoService.stringifyYaml(macros)` builds the YAML.
3. `saveFile(activeFile, yaml)`.
4. `saveFile('.<activeFile>.studio.json', JSON.stringify({ nodes, edges }, null, 2))`.
5. `restart()`.
6. With `showToast` true (Ctrl+S outside the editor) a "Saved & restarted!" toast is shown. The catch block shows "Save failed: <err>" and rethrows, but since `safeInvoke` swallows I/O failures the catch is reached only on serialization errors.

### 3. serializeMatches (src/parsers/matchSerializer.ts)

Per macro: `trigger`, `replace`, then `folder` if non-empty, `word: true`, `case_sensitive: true`, `propagate_case: true` when enabled, and `vars` if any. Per variable: `name`, `type`, `params`. Two transformations apply to params:

- form: if there is no `layout` but a `title`, `layout` becomes `[[<title>]]` and `title` is removed.
- random: a string `choices` is split on commas, trimmed, filtered for empties, giving a list.

The top-level document is exactly `{ matches: [...] }`.

### 4. Rust save_file

Copies the existing file to `<name>.bak` (extension replaced) and writes the new content. The same happens for the sidecar, giving `.<name>.studio.bak` for `.<name>.studio.json`.

### 5. restart_espanso

Spawns `espanso restart` and returns immediately. Espanso reloads the match directory when it restarts.

## The .studio.json sidecar

- File name: `.<yaml file name>.studio.json`, for example `.base.yml.studio.json`, in the match directory.
- Content: `{ "nodes": [...], "edges": [...] }` with indentation of two spaces. It is the current canvas state at the time of the save, regardless of which macro was being edited, and regardless of mode.
- It is write-only. No code path reads it back (a search of src for `studio.json` finds only the write in App.tsx). When a macro is opened, the canvas is rebuilt from text by `syncQuickToBlueprint`.
- Espanso ignores it because it does not end in `.yml` or `.yaml`, and the app's file listing ignores it for the same reason.

## Known limits of the canvas

- Linear chain only; no branching, merging or conditions.
- The Concat node is just an `echo` variable string; it does not wire inputs from other nodes (the multi-input `TemplateNode` is unused).
- Form nodes always reference `.value`.
- Layout positions are not preserved between sessions.
- The canvas is rebuilt on each Quick to Blueprint switch.

More in [known-issues.md](known-issues.md).
