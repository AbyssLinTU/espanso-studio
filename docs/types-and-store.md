# Types and Store

## Types (src/types)

src/types/index.ts re-exports the modules below.

### macro.ts

- `MacroCard`: `trigger: string`, `replace: string`, optional `folder`, optional `triggerOptions`, optional `variables`.
- `TriggerOptions`: `word`, `case`, `prop_case` (all boolean). They map to the YAML keys `word`, `case_sensitive` and `propagate_case`.
- `Variable`: `id`, `name`, `type` (`'date' | 'shell' | 'clipboard' | 'form' | 'random' | 'script' | 'echo'`) and `params: Record<string, any>`. When parsed from a file, `id` equals `name`. Quick mode generates ids like `var_date`. Blueprint compilation uses the node id.

### editor.ts

- `CustomNodeData`: `nodeType: string` plus optional `label`, `varName`, `text`, `format`, `cmd`, `layout`, `title`, `choices`, `path`, `echo` and an index signature.

### store.ts

- `CurrentView`: `'home' | 'editor' | 'help'`.
- `EditorMode`: `'quick' | 'blueprint'`.
- Interfaces for each slice (below) and `AppState`, the intersection of all four.

### yaml.ts

- `YamlItemNode`: a loose record with optional `items`, `get` and the known match keys. It models both `yaml` library nodes and plain objects.
- `YamlParamItem`: shape of a pair in a params map.

### window.ts

- `WindowSize`: `width`, `height`.

### react-resizable-panels.d.ts

An ambient declaration file for the `react-resizable-panels` module. That package is not listed in package.json, and no source file imports it.

## Store (src/store)

`useStore` is created with `create<AppState>()` and spreads four slice creators. Every slice creator has the signature `StateCreator<AppState, [], [], Slice>`, so a slice can call actions of another slice through `get()`.

### navigationSlice

State: `currentView` (initially home), `editorMode` (quick), `previewCollapsed`, `nodesCollapsed`, `propsCollapsed` (all false).

Actions: `setCurrentView`, `setEditorMode`, `setPreviewCollapsed`, `setNodesCollapsed`, `setPropsCollapsed`, `togglePreview`, `toggleNodes`, `toggleProps`.

`setEditorMode(m)` is where the mode synchronization happens: quick to blueprint calls `syncQuickToBlueprint`, blueprint to quick calls `syncBlueprintToQuick`, then the mode is set.

### filesSlice

State: `activeFile` (null), `fileList` ([]), `macros` ([]).

Actions:

- `setActiveFile`, `setFileList`, `setMacros`: plain setters.
- `deleteMacro(trigger)`: filters out every macro with that trigger, toasts "Macro deleted", dispatches `espanso-save`.
- `editMacro(macro)`: loads the macro into the editor slice (`originalTriggerText` is the trigger), sets mode quick and view editor. `triggerOptions` and `variables` default to empty values if missing. Note that `folder` is not copied into the editor state.
- `resetEditor()`: clears the editor slice, mode quick, view editor.
- `saveMacro()`: described in [canvas-and-yaml.md](canvas-and-yaml.md).

### editorSlice

State: `originalTriggerText` (null), `triggerText`, `triggerOptions` (all false), `replaceText`, `variables`, `parserError` (null, declared and settable but not read by any component).

Actions:

- `setTriggerText`, `setTriggerOptions(partial)` (merges), `setReplaceText` (also calls `reconcileVariables`), `setVariables`.
- `addVariable`: appends unless a variable with the same id exists.
- `updateVariable(id, key, value)`: sets one param.
- `renameVariable(id, newName)`: ignores empty or unchanged names; renames the variable and rewrites exact `{{oldName}}` occurrences in `replaceText` (regular-expression-escaped).
- `removeVariable(id)`.
- `reconcileVariables`: scans `replaceText` for `{{...}}`, takes the part before the first dot of each, and removes variables whose base name is not present.
- `setParserError`.

### flowSlice

State: `nodes`, `edges`, `past`, `future`.

Actions: `takeSnapshot`, `undo`, `redo`, `onNodesChange`, `onEdgesChange`, `onConnect` (React Flow handlers wired to the canvas), `setNodes`, `setEdges`, `addNode(type, position, label?)`, `updateNodeData(id, data)`, `syncQuickToBlueprint`, `syncBlueprintToQuick`.

`addNode` creates a node with id `<type>-<Date.now()>`, React Flow type `customNode`, `data: { label: label || type, nodeType: type }`, selected, and deselects all others.

### Selector usage

Every component reads the store with `useStore()` and no selector, so it re-renders on any state change. See [known-issues.md](known-issues.md).

## Test access

Tests drive the store through `useStore.setState` and `useStore.getState()`; no React rendering is needed except in the HomeView test. See [testing.md](testing.md).
