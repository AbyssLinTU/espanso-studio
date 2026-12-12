# Node Reference

This page documents every node type in Blueprint mode. Sources: src/components/editor/BlueprintEditor.tsx (palette and properties), src/components/editor/CustomNode.tsx (appearance), src/store/slices/flowSlice.ts (compilation).

## How compilation works

`syncBlueprintToQuick` starts at the node whose `data.nodeType` is `trigger` and walks the chain, following the first edge whose source is the current node. For each node it appends to the replacement text and, for non-text nodes, creates a variable. It stops when there is no outgoing edge, when the target node does not exist, or when it reaches a node it has already visited (cycles are safe).

For every non-text node:

- The variable name is `data.varName` or, if empty, `var_<suffix>` where suffix is the part of the node id after the last hyphen. A node dropped from the palette gets an id like `D-1797070795227`, so its default name is `var_1797070795227`.
- The variable id is the node id.
- The placeholder written into the text is `{{name}}`, except for Form nodes which write `{{name.value}}`.

Variable names entered in the Properties panel are filtered to letters, digits and underscores.

All fallback values below apply when the corresponding field is empty or missing.

## Summary

- trigger: sets the trigger text. Not in the palette.
- T: Text Output, static text.
- D: Date Gen, variable type date.
- $: Shell Cmd, variable type shell.
- F: Form Input, variable type form.
- C: Clipboard, variable type clipboard.
- ?: Random Pick, variable type random.
- #: Python Script, variable type shell with a python command.
- &: Concat, variable type echo.

## Trigger node

- Appearance: header "Trigger", green accent. The body shows the trigger text.
- Created automatically: when Blueprint mode is entered from Quick mode, a node with id `trigger-start` and the current trigger as label. If the canvas is empty on mount, a node labelled "Trigger" is added.
- Properties: "Trigger Keyword" and three checkboxes under "Options": "Word Match", "Case Sensitive", "Propagate Case". Editing the keyword sets the trigger text and the node label (empty input resets the label to "Trigger").
- Compilation: if the label is not exactly "Trigger", the trigger text is set to the label. A node still labelled "Trigger" leaves the existing trigger text untouched.
- YAML: `trigger: <label>` plus `word`, `case_sensitive`, `propagate_case` when enabled.

## T: Text Output

- Appearance: header "Text Output", indigo, body shows the quoted text or "Empty text".
- Fields: Static Text (multi-line text area, placeholder "Type text here..."). No variable name.
- Default: empty text contributes nothing.
- Compilation: appends the text verbatim to the replacement.
- YAML: no variable. A chain trigger, T("Hello "), T("world") produces `replace: Hello world`.

Note: a T node containing `{{something}}` writes the braces as typed. Espanso will try to resolve `something` as a variable name defined on the match, so the name must exist as another node's variable name.

## D: Date Gen

- Appearance: header "Date Gen", violet, body shows the format.
- Fields: Variable Name, Date Format (placeholder `%Y-%m-%d`, hint "Examples: %Y-%m-%d, %H:%M").
- Default format: `%Y-%m-%d`.
- Text: `{{name}}`.

Example with name `today` and format `%d.%m.%Y`:

```yaml
matches:
  - trigger: :today
    replace: "{{today}}"
    vars:
      - name: today
        type: date
        params:
          format: "%d.%m.%Y"
```

## $: Shell Cmd

- Appearance: header "Shell Cmd", orange, body shows `$ <cmd>` or `$ echo ...`.
- Fields: Variable Name, Shell Command (placeholder `echo 'hello'`).
- Default command: `echo "hello"`.
- Text: `{{name}}`.

Example with name `host` and command `hostname`:

```yaml
matches:
  - trigger: :host
    replace: "{{host}}"
    vars:
      - name: host
        type: shell
        params:
          cmd: hostname
```

A shell node whose command starts with `python` is turned into a Python node when the canvas is rebuilt from Quick mode.

## F: Form Input

- Appearance: header "Form Input", pink, body shows the layout, the legacy title as `[[title]]`, or "Input Field".
- Fields: Variable Name, Form Layout (placeholder `Prompt [[value]]`, hint that fields in brackets are accessed as `{{name.value}}`).
- Default layout: the legacy `title` wrapped as `[[title]]` if a title exists on the node data, otherwise `Prompt: [[value]]`.
- Text: always `{{name.value}}` with the suffix `.value` appended by the compiler.

Because the compiler always appends `.value`, the layout needs a field named `value` (`[[value]]`) for the placeholder to resolve. A form with differently named fields can be written in Quick mode, where you type the placeholders yourself, but not in Blueprint mode. The node card also shows `{{name.value}}` in its Preview line.

Example with name `form` and layout `Your name: [[value]]`:

```yaml
matches:
  - trigger: :hello
    replace: Hello {{form.value}}
    vars:
      - name: form
        type: form
        params:
          layout: "Your name: [[value]]"
```

The serializer also converts a legacy `title` param into `layout: "[[title]]"` when no layout is set (src/parsers/matchSerializer.ts).

## C: Clipboard

- Appearance: header "Clipboard", blue, body "System Clipboard".
- Fields: Variable Name only.
- Params: none (written as `params: {}`).
- Text: `{{name}}`.

```yaml
matches:
  - trigger: :paste
    replace: "{{clip}}"
    vars:
      - name: clip
        type: clipboard
        params: {}
```

## ?: Random Pick

- Appearance: header "Random Pick", teal, body shows `Options: <choices>`.
- Fields: Variable Name, Choices (comma separated; placeholder "Choice 1, Choice 2, Choice 3").
- Default choices: `A,B,C`.
- Text: `{{name}}`.
- The comma string is split on commas, trimmed, and empty entries are dropped when written, producing a YAML list.

Example with choices `Hello, Hi, Hey`:

```yaml
matches:
  - trigger: :greet
    replace: "{{random}}, friend"
    vars:
      - name: random
        type: random
        params:
          choices:
            - Hello
            - Hi
            - Hey
```

Choices that contain commas cannot be expressed. When reading a file, a list is joined back with ", ".

## #: Python Script

- Appearance: header "Python Script", yellow, body shows `# <path>` or "# empty path...".
- Fields: Variable Name, Script Path / Name (placeholder `script.py`).
- Default path: `script.py`.
- Variable type: `shell`, with `cmd` set to `python "<path>"`.
- Text: `{{name}}`.

The command uses the literal interpreter name `python`. On systems that only provide `python3` the command fails at expansion time.

```yaml
matches:
  - trigger: :py
    replace: "{{python}}"
    vars:
      - name: python
        type: shell
        params:
          cmd: python "C:/scripts/hello.py"
```

When a Quick-mode variable of type `script` (legacy, with a `path` param) is moved to the canvas it appears as a Python node, and when compiled back it becomes a `shell` variable with the python command. The type change is permanent.

## &: Concat

- Appearance: header "Concat", slate, body shows `Concat: <echo>`.
- Fields: Variable Name, Concat String (placeholder `First {{name}} Last`).
- Default string: `concat`.
- Variable type: `echo` with param `echo`.
- Text: `{{name}}`.

This node builds an Espanso `echo` variable whose value may refer to other variables.

```yaml
matches:
  - trigger: :sub
    replace: "{{full}}"
    vars:
      - name: full
        type: echo
        params:
          echo: Dear {{name}}
```

## Connections and layout

- Every node has one input handle on the left and one output handle on the right.
- Edges are created by dragging from an output handle to an input handle.
- Only one linear path is compiled. Branching is not supported; see [known-issues.md](known-issues.md).
- `src/components/editor/TemplateNode.tsx` defines a multi-input node but it is not registered with the canvas and is not reachable from the UI.

## Rebuilding the canvas from Quick mode

When switching from Quick to Blueprint, the replacement text is split on `{{...}}` tokens. Each token becomes a node:

- Plain text becomes T.
- A placeholder whose base name (text before the first dot) matches a variable becomes the node for the variable type: date to D, shell to $ (or # when cmd starts with `python`), clipboard to C, form to F, random to ?, script to #, echo to &.
- A placeholder with no matching variable becomes a T node labelled "Var: <name>" with no text. Its content is lost when compiled back.

Nodes are placed left to right on one row, 350 pixels apart, starting at x 450, with the trigger node at x 100.
