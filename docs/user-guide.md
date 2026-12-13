# User Guide

This guide describes every screen of Espanso Studio as implemented in the source. Labels in quotes are the exact strings shown in the UI.

## Window layout

The window opens at 800 by 600 pixels and is resizable (src-tauri/tauri.conf.json). It has up to three columns:

1. The icon sidebar on the left (always visible).
2. The main panel (Home, Help, Quick editor or Blueprint editor).
3. The Live YAML Preview on the right (editor views only).

### Icon sidebar

The sidebar is 220 pixels wide when the window is at least 900 pixels wide, and 64 pixels (icons only, with tooltips) when narrower. Items:

- Home: opens the Home screen.
- New Macro: clears the editor and opens it in Quick mode.
- Help & Guide: opens the built-in help.
- Assistant: opens the AI chat, see [assistant.md](assistant.md).
- Settings: opens the provider and index settings.
- Restart Espanso (bottom): runs the restart command and shows the toasts "Restarting Espanso...", then "Success: Espanso Reloaded!".

## Home screen

The title reads "My Matches (n)" where n is the number of macros currently shown after filtering. The subtitle is "Manage your expanding text snippets".

### Search

The search field has the placeholder "Search triggers or folders...". It matches case-insensitively against the trigger, the replacement text and the folder name. Press Ctrl+F on the Home screen to focus it.

### Test input

Below the title is a field with the placeholder "Test your macros here...". It is a plain text field with no logic of its own. Its purpose is to give you a place to type a trigger and watch Espanso expand it. An X button appears when the field has text and clears it.

### Folders

If any macro has a non-empty `folder` value, a row of tabs appears: "All Macros", one tab per folder (sorted alphabetically), and "Uncategorized" when some macros have no folder. Each tab shows a count. The folder is read from the `folder` key of each match in the YAML file. The app has no control for assigning a folder; see [known-issues.md](known-issues.md) for how folders are treated on save.

### Macro cards

Each card shows the trigger, a folder badge if present, and the replacement text. Two buttons appear:

- Pencil ("Edit Macro"): opens the macro in the Quick editor.
- Trash ("Delete Macro"): deletes immediately, with no confirmation. The macro list is saved to disk and Espanso is restarted. The toast reads "Macro deleted".

Deleting removes every macro whose trigger equals the card trigger, because macros are identified by trigger.

When no macros exist the screen shows "You haven't created any macros yet." and "Click the + button in the sidebar to get started." When a search or folder filter matches nothing it shows "No matches found for your search/filter."

## Creating a macro

Click New Macro or press Ctrl+N. The editor opens in Quick mode with empty fields, empty options and no variables.

The editor header contains:

- A title: "Create Macro" in Quick mode, "Blueprint Editor" in Blueprint mode.
- A Quick / Blueprint switch.
- A Trigger field with the placeholder ":trigger".
- Three option toggles: Word, Case, Prop.
- An information button that opens the Help screen.
- The Save button.

If the trigger you type equals the trigger of another existing macro, an orange label "Duplicate (Overwrite)" appears above the field. Saving then replaces the first macro with that trigger.

## Trigger options

The three toggles map to Espanso match options. They are written to the YAML only when switched on.

- Word (tooltip "Word Match"): writes `word: true`. The trigger only fires as a whole word, so `:it` does not fire inside "bitter".
- Case (tooltip "Case Sensitive"): writes `case_sensitive: true`. The trigger must be typed with the exact casing.
- Prop (tooltip "Propagate Case"): writes `propagate_case: true`. When the trigger is typed capitalized or in upper case, the replacement follows the same casing.

In Blueprint mode the same three options are available as checkboxes "Word Match", "Case Sensitive" and "Propagate Case" in the Properties panel when the trigger node is selected.

## Quick mode

Quick mode has three areas.

### Replacement Snippet

A text area titled "Replacement Snippet" with the description "Define your expansion text and insert dynamic variables". The placeholder is "Hello, my name is {{clipboard}}!". Multi-line text is allowed. Typing here also reconciles variables: any variable whose name no longer appears in the text as `{{name}}` (the part before the first dot is compared) is removed automatically.

### Insert Variables

Six buttons append a placeholder to the end of the text and create a matching variable with defaults:

- [D] Date: adds `{{date}}`, type date, format `%Y-%m-%d`.
- [$] Shell: adds `{{output}}`, type shell, cmd `echo "Hello"`.
- [C] Clipboard: adds `{{clipboard}}`, type clipboard, no params.
- [F] Form: adds `{{form.value}}`, type form, layout `Prompt: [[value]]`.
- [?] Random: adds `{{random}}`, type random, choices `A,B,C`.
- [#] Python: adds `{{python}}`, type shell, cmd `python "script.py"`.

If the name is taken, a counter is appended: `date2`, `date3` and so on. Each insertion always goes at the end of the text, not at the cursor.

### Variable Settings (Extensions)

Once variables exist, a card per variable appears under the heading "Variable Settings (Extensions)". Each card has:

- A remove button (the multiplication sign, tooltip "Remove variable"). It removes the variable but does not remove the placeholder from the text.
- A name field. Only letters, digits and underscores are accepted. Renaming also rewrites the matching `{{old}}` in the text. Dotted placeholders such as `{{form.value}}` are not rewritten because the regular expression matches the exact old name between the braces.
- The variable type as a badge.
- Type-specific fields:
  - date: "Format String" (hint "Examples: %Y-%m-%d, %H:%M:%S").
  - shell (not starting with `python`): "Shell Command".
  - shell starting with `python`: "Python Script Command".
  - random: "Choices (Comma separated)".
  - form: "Form Layout" (hint that bracketed fields are accessed as `{{name.field}}`).
  - script (legacy): "Script Path (Legacy)" with a note to prefer the Python button.
  - clipboard: the text "No advanced configuration required for this type."

The echo type has no editor card in Quick mode and no insert button. It is created only in Blueprint mode (Concat node) or read from an existing file, and it is listed in the cards without extra fields.

## Blueprint mode

Switch with the Blueprint button in the header or press Ctrl+B (when not typing in a field). Switching runs a synchronization:

- Quick to Blueprint rebuilds the whole canvas from the replacement text and the variables.
- Blueprint to Quick compiles the node chain back into replacement text and variables.

### Panels

- Left: "Nodes" palette, 260 pixels wide, with the hint "Drag onto canvas or click". Collapse with the chevron.
- Center: the canvas with dotted background, zoom controls at the bottom left and a minimap.
- Right: "Properties" panel, 320 pixels wide. With nothing selected it says "Select a node on the canvas to edit its properties."

Panels collapse automatically when the window is narrower than 1024 pixels. Below 600 pixels the editor shows "Window Too Small" and asks you to resize or use Quick mode.

### Palette

Eight node types are available: Text Output [T], Date Gen [D], Shell Cmd [$], Form Input [F], Clipboard [C], Random Pick [?], Python Script [#], Concat [&]. Drag one onto the canvas, or click it to add it at a fixed position (300, 200). Several nodes added by clicking stack at the same place, so move them apart.

The trigger node is created automatically. It is not in the palette.

### Building a chain

The compiled macro follows the chain that starts at the trigger node and follows one outgoing edge per node. To build a macro:

1. Connect the trigger node output (right handle) to the first node input (left handle).
2. Connect each following node to the next.
3. Select each node and fill in its fields in the Properties panel.

The order of nodes in the chain is the order of text in the replacement. Nodes that are not reachable from the trigger are ignored. If a node has several outgoing edges, only the first edge found in the edge list is followed. See [node-reference.md](node-reference.md) for each node.

Every edit of node data recompiles the macro immediately, so the Live Preview and the Quick editor stay current.

### Selecting and deleting

Click a node to select it. Click the pane to give the canvas keyboard focus, then press Backspace to remove selected nodes or edges (the React Flow default delete key; the app does not override it). Deleting the trigger node stops compilation, because the compiler needs it.

### Editing the trigger in Blueprint mode

Use the trigger node Properties ("Trigger Keyword"). The header Trigger field is also visible but the compiler copies the trigger node label over the trigger text whenever the label is not the placeholder "Trigger", so a header edit can be reverted on the next recompile or save. See [known-issues.md](known-issues.md).

## Live YAML Preview

The right panel, titled "Live YAML Preview", is only shown in the editor. Its default width is 360 pixels and you can drag the divider between 280 and 600 pixels. The chevron button collapses it to a 20 pixel strip; clicking the strip reopens it. It collapses automatically when the window is narrower than 1200 pixels.

The preview is rendered directly from the editor state and approximates the output. Differences from the saved file: the folder is not shown, all param values are shown quoted, and random choices are shown as the comma string rather than a list. The saved file uses the serializer described in [parsers.md](parsers.md).

## Saving

Save with the header button or Ctrl+S. In order:

1. In Blueprint mode the graph is compiled first.
2. Validation runs. Errors are toasts and nothing is saved:
   - "Trigger and replacement cannot be empty"
   - `Variable "x" (random) must have at least one choice.`
   - `Variable "x" (form) must have a prompt or layout.`
3. The macro is inserted at the top of the list (new) or replaces the existing one (edit). The toast reads "Macro created successfully" or "Macro updated successfully".
4. The app returns to Home and clears the trigger and replacement fields.
5. The whole list is written to the active file, a hidden sidecar file is written, and Espanso is restarted. See [canvas-and-yaml.md](canvas-and-yaml.md).

On the Home screen, Ctrl+S saves the current macro list without changing anything and shows "Saved & restarted!". If no file is active it shows "No file selected – cannot save".

The save button shows a spinner for 400 ms and then "Saved" for two seconds. This is only visual feedback and does not wait for the disk write.

## Editing and deleting

To edit, click the pencil on a card. The editor opens in Quick mode. The original trigger is remembered, so changing the trigger renames the macro instead of creating a second one. To delete, click the trash icon.

## Undo and redo

Undo and redo apply only to the Blueprint graph (nodes and edges), up to 50 steps. They are not available for the Quick text area or trigger field, which use the browser's native undo while focused.

## Keyboard shortcuts

Ctrl is Cmd on macOS. Shortcuts other than Ctrl+S are ignored while the cursor is in a text field.

- Ctrl+S: save. In the editor it saves the macro; elsewhere it saves the file. Works even inside text fields.
- Ctrl+B: switch between Quick and Blueprint (editor only). Toast "Switched to Quick Mode" or "Switched to Blueprint Mode".
- Ctrl+Z: undo graph change (toast "Undo").
- Ctrl+Shift+Z or Ctrl+Y: redo (toast "Redo").
- Ctrl+N: new macro (toast "New Macro").
- Ctrl+H: go to Home (toast "Returned Home").
- Ctrl+F: focus the search field (Home only).
- Esc: close the editor and return to Home (toast "Closed Editor"). Nothing is saved; the editor state stays in memory until you start a new macro or edit another one.

## Help screen

Help & Guide shows an in-app summary of the same features and the resolved path of `base.yml`.

## Assistant

The Assistant view has a "New chat" button, the message list and an input field (Enter sends, Shift+Enter inserts a new line). While a reply is streaming, the send button becomes a Stop button. Answers show the documentation files they used. When the assistant proposes a macro, a "Proposed macro" card appears with an Apply button that opens the macro in the Quick editor, unsaved. Cards for macros with shell or script variables show a warning. The full description is in [assistant.md](assistant.md).

## Settings

The Settings view has three sections.

- Agent: Provider, Base URL, Model, API key (Save key, Replace, Remove) and "Test connection".
- Embeddings: the same fields for the optional embeddings provider. Without it, documentation search uses keywords only.
- Index: the "Include my macros" checkbox, a status line, "Rebuild" and "Clear". After you change the embeddings model or base URL, Rebuild asks for "Confirm rebuild".

Keys are stored in the operating system keychain, not in a file. Other settings are saved automatically shortly after editing.

## Backups and sidecar files

Each save copies the previous file to a `.bak` file with the same base name before overwriting. The sidecar `.<file>.studio.json` stores the canvas nodes and edges. See [canvas-and-yaml.md](canvas-and-yaml.md) for details and limits.
