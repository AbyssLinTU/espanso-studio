# Development

## Prerequisites

- Node.js 20 or newer (CI uses Node 20) and npm.
- Rust stable, minimum 1.77.2, installed with rustup.
- Tauri 2 system dependencies. On Debian and Ubuntu these are typically: `libwebkit2gtk-4.1-dev`, `build-essential`, `curl`, `wget`, `file`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev` and `librsvg2-dev`. The assistant adds `libdbus-1-dev` for the keyring crate (vendored Secret Service build). `scripts/setup-linux.sh` installs all of them. This list comes from the general Tauri 2 prerequisites guide, not from this repository. On Windows, the WebView2 runtime and the MSVC build tools are needed.
- Espanso itself is optional for UI work. Without it the app shows the install modal.

## Install and run

```bash
npm install
npm run tauri dev
```

`tauri dev` runs `npm run dev` (Vite on port 5173, strict) as `beforeDevCommand` and opens the desktop window against http://localhost:5173.

Running only `npm run dev` serves the UI in a browser. In that mode every backend call fails inside `safeInvoke` and returns null, so the app finds no Espanso and shows the install modal. It is useful only for layout work.

## Scripts (package.json)

- `dev`: `vite`.
- `build`: `tsc -b && vite build`.
- `lint`: `eslint .`.
- `preview`: `vite preview`.
- `test`: `vitest run`.
- `test:coverage`: `vitest run --coverage`.
- `tauri`: `tauri`, used as `npm run tauri <subcommand>`.

## Build a release

```bash
npm run tauri build
```

Output is under src-tauri/target/release/bundle. Targets are "all" for the current platform. The version is 1.1.0 and must be kept consistent in package.json, src-tauri/tauri.conf.json and src-tauri/Cargo.toml.

## Project layout

```
src/
  App.tsx, main.tsx, index.css
  components/{editor,home,layout,views}
  hooks/
  parsers/
  services/
  store/{slices,__tests__}
  types/
  utils/
src-tauri/
  src/{main.rs,lib.rs,installer.rs}
  capabilities/default.json
  resources/espanso-installer.exe
  tauri.conf.json, Cargo.toml
docs/
```

## Tooling configuration

- Vite (vite.config.ts): React plugin, Tailwind 4 plugin, port 5173 with `strictPort`, watch ignoring src-tauri, and the Vitest configuration (happy-dom environment, globals enabled). There is no setup file.
- TypeScript: project references with tsconfig.app.json (strict) and tsconfig.node.json.
- ESLint: flat config in eslint.config.js with typescript-eslint, react-hooks and react-refresh rules.
- CI: .github/workflows/ci.yml. See [testing.md](testing.md).

## Conventions in this repository

- No code comments in source.
- State lives in the Zustand slices; components should read it through selectors (many currently do not, see [known-issues.md](known-issues.md)).
- All I/O goes through `EspansoService`; do not call `invoke` from components.
- Adding a node type touches: the palette in BlueprintEditor, the rendering in CustomNode, `syncQuickToBlueprint` and `syncBlueprintToQuick` in flowSlice, the Quick insert buttons in QuickEditor, the `Variable` type union, and the tests in nodes.test.ts.
- Adding a Tauri command: implement it in lib.rs, register it in `generate_handler!`, wrap it in EspansoService, and add a test with a mocked `invoke`.

## Working tree notes

At the time of writing, src/store/__tests__/nodes.test.ts is untracked and src/store/slices/flowSlice.ts has an uncommitted change (the loop guard in `syncBlueprintToQuick` is `if (!nextNode || visited.has(nextNode.id)) break;`).
