# Parsers

Location: src/parsers. The barrel file src/parsers/index.ts re-exports five modules. They convert between the `yaml` library's document nodes and the `MacroCard` model. Parsing uses `parseDocument` from `yaml` (in EspansoService), and serializing uses `stringify`.

## yamlNode.ts

- `readField(node, key)`: returns `node.get(key)` if `get` exists and yields a value, otherwise `node[key]`. This lets the same code handle `YAMLMap` nodes and plain objects. For a `YAMLMap`, `get(key)` returns the unwrapped scalar value for scalar entries (`get` is called without keepScalar) and a collection node for maps and sequences.
- `nodeItems(node)`: returns `node.items` if it is an array, or the node itself if it is an array, otherwise an empty array.

## paramsParser.ts

`parseParams(paramsNode)` returns a plain object.

- A falsy input gives `{}`.
- For a node with an `items` array (a `YAMLMap`), each pair becomes a property. For a pair whose value has an `items` array (a sequence or a nested map), the value is the items' `value` fields joined with ", ". For a scalar, it is the scalar's value.
- Observed results with real files: a list `choices: [a, b]` becomes the string `"a, b"`; a nested map such as form `fields` becomes a JSON string; numbers such as `offset: 3600` keep their numeric type.
- For inputs without `items` (plain objects), properties are copied as is.

The random list conversion here is the inverse of the splitting done in `serializeVariable`.

## variableParser.ts

- `parseVariable(node)`: `name` and `type` from the node (empty strings if missing), `id` equal to `name`, `params` from `parseParams`.
- `parseVariables(varsNode)`: maps `nodeItems` through `parseVariable`.

Two variables with the same name in one match would share an `id`, which breaks id-based editing in the UI.

## matchParser.ts

- `parseTriggerOptions(node)`: `word` from `word`, `case` from `case_sensitive`, `prop_case` from `propagate_case`, each coerced with `Boolean(x ?? false)`.
- `parseMatch(node)`: `trigger`, `replace`, `folder` as strings (empty string if absent), trigger options, and variables from `vars`.
- `parseMatches(matchesNode)`: maps `nodeItems` through `parseMatch`.

Only these keys are read. Everything else in a match is ignored, which is the cause of the data loss described in [known-issues.md](known-issues.md). A match with `triggers` (plural) gets an empty trigger. A top-level document without `matches` gives an empty list.

## matchSerializer.ts

- `serializeVariable(variable)`: output `{ name, type, params }` where params is a shallow copy with two transformations. A form variable with no `layout` and a `title` gets `layout: "[[title]]"` and the `title` key is deleted. A random variable whose `choices` is a string is split on commas, trimmed and filtered to a list.
- `serializeMatch(macro)`: key order is `trigger`, `replace`, `folder` (if non-empty), `word`, `case_sensitive`, `propagate_case` (each only when true), `vars` (only when non-empty).
- `serializeMatches(macros)`: maps `serializeMatch`.

Formatting such as quoting, block scalars (`|-` for multi-line strings) and indentation is chosen by `yaml`'s `stringify` with default options. Comments, anchors and the original key order are not preserved.

## utils/yamlProcessor.ts

A separate helper class `YamlProcessor` with `parse`, `updateYamlValue` and `stringify` that edits a YAML document in place, which would preserve comments and unknown keys. It is not imported anywhere in the application. It is the natural starting point for fixing the data-loss issues.

## Tests

The parsers are exercised indirectly through `EspansoService.parseYaml` and `stringifyYaml` in src/services/__tests__/EspansoService.test.ts. There are no separate parser test files.
