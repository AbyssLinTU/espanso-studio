<div align="center">

# ⚡ Espanso Studio Pro `v1.1.0`

> **The Ultimate Visual Environment for Espanso.**  
> Built with **Rust (Tauri)** and **React (Vite 6)** for maximum performance and a premium desktop experience.

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-0078D4?style=for-the-badge&logo=linux" alt="Platform">
  <img src="https://img.shields.io/badge/Rust-Tauri%202.0-F74C00?style=for-the-badge&logo=rust" alt="Rust">
  <img src="https://img.shields.io/badge/Frontend-React%2019-61DAFB?style=for-the-badge&logo=react" alt="React">
  <img src="https://img.shields.io/github/license/AbyssLinTU/espanso-studio?style=for-the-badge" alt="License">
</p>

<!-- 🎨 Dynamic Hero Banner -->
<div style="background: linear-gradient(135deg, #1e1e2d 0%, #0f0f11 100%); padding: 60px; border-radius: 24px; border: 1px solid #333; margin: 40px 0;">
  <h1 style="color: #6366F1; font-size: 48px; margin-bottom: 10px;">ES</h1>
  <p style="color: #A1A1AA; font-size: 20px;">Premium YAML Visual Orchestrator</p>
</div>

</div>

---

We've reached a stable milestone! Espanso Studio has migrated from a legacy Python bridge to a **native Rust engine** using Tauri. This ensures high-speed execution, minimal memory footprint, and native security.

## Version 1.1.0: AI Assistant, Linux Installer and Docs

The `v1.1.0` release adds a built-in macro assistant and finishes Linux support.

### AI macro assistant
- **Settings tab**: separate provider settings for the chat agent and for embeddings. API keys are stored in the OS keychain and never reach the webview, files or logs.
- **Any OpenAI-compatible provider**: presets for OpenAI, Gemini, Anthropic, Ollama and OpenRouter, plus a custom endpoint. Plain http is allowed only for loopback addresses.
- **Answers grounded in the docs**: the bundled `docs/*.md` are indexed in a local SQLite database (FTS5 plus sqlite-vec) and searched with hybrid ranking. Without an embeddings key the search falls back to keywords.
- **Streaming chat**: replies arrive piece by piece over SSE, parsed in Rust, with a Stop button and a short-term memory of the last 12 messages. History is kept in memory only.
- **Macro proposals**: when the assistant suggests a macro, a card appears with an Apply button that opens it in the editor. Proposals are strictly validated, and macros that run code are flagged.
- **Diagnostics**: a self-test of the embeddings and agent connections and a local call log of the last 50 requests, kept in memory.

### Linux
- **Installer**: downloads the X11 AppImage, verifies it and guards against double starts. The Wayland AppImage does not exist for Espanso 2.4.1.
- **Setup script**: `scripts/setup-linux.sh` installs the system libraries needed to build the app.

### Under the hood
- Rust data types moved to a dedicated `types/` module, and the assistant is split into `mod`, `sse` and `prompt` files.
- Large Rust test sets live in sibling `tests.rs` files.
- New tests for node types, and a fix for cycles in the flow graph.
- Documentation: 16 files in `docs/` and an `AGENTS.md` guide for contributors.

## 🐧 Version 1.0.3: Linux & Cross-Platform Expansion

The `v1.0.3` release expands compatibility by adding native **Linux support** alongside Windows, ensuring dynamic Espanso config path resolution and system binary verification on Linux:

### 🐧 Linux Support & OS Adaptability
- **🌐 Dynamic Path Resolution**: Replaced OS-hardcoded path lookup with intelligent config folder resolution (`APPDATA` on Windows and `$XDG_CONFIG_HOME` / `~/.config/espanso` on Linux).
- **🔍 Native Binary Verification**: Updated Espanso detection mechanisms to dynamically verify binaries using OS-native inspection (`which espanso` on Linux vs `where espanso` on Windows).
- **💡 Dynamic UI Integration**: Updated Help View and UI panels to automatically reflect the exact config path for the current OS (`base.yml` path resolution).

## 🏗️ Version 1.0.2: The Core & Logic Evolution

The `v1.0.2` release marks a complete structural overhaul, moving from prototype to a production-ready **Native Rust Engine**. This update addresses critical stability issues and unlocks advanced Espanso features:

### 🐍 Python & Scripting (Windows-Optimized)
- **⚡ Native Process Spawning**: Fixed script execution on Windows by transitioning from generic shell calls to explicit `python` command invocation. 
- **✨ Seamless UX**: Implemented trigger clearing logic; the macro trigger is now immediately replaced with the script output (or an empty string if requested), preventing residual characters from remaining in the document.
- **🛠️ Script Path Resolution**: Improved handling of absolute and relative paths for `.py` scripts within the `shell` and `script` variable types.

### 🧠 Logic & Variable Engine
- **💎 Advanced Form variables**: Added full support for `.value` property access. Users can now use `{{myform.value}}` for simple inputs or define complex **Form Layouts** (e.g., `[[topic]]`) and access specific fields via `{{myform.topic}}`.
- **🎲 Random Pick (Array Serialization)**: Resolved a critical bug where random choices were saved as strings. The engine now correctly serializes choices as true YAML arrays (`- choice1`), ensuring 100% compatibility with the Espanso daemon parser.
- **🔍 Smarter Reconciler**: Developed a new dependency-tracking algorithm for variables. The editor now understands object-property syntax and will no longer accidentally delete "orphaned" variables while typing complex tags.

### 🏗️ Architecture (Native Rust Migration)
- **🦀 Tauri 2.0 Integration**: Completely removed legacy Python dependencies for core app logic. File I/O for `base.yml` and Espanso process management are now handled by high-performance Rust handlers.
- **🛡️ Secure IPC Layers**: All filesystem operations are now encapsulated in secure Tauri commands, preventing direct frontend access to sensitive configuration directories.
- **📦 Sidecar Onboarding**: Integrated the official Espanso installer as a sidecar resource for seamless setup.

### 🎨 Visual & UX Refinement
- **⚡ Real-time YAML Sync**: Refactored `LivePreview.tsx` to use reactive state subscriptions. The YAML preview now updates instantly as you change variable properties or trigger options.
- **🧩 Blueprint 2.0 Engine**:
  - Added visual `.value` decorators for form-type nodes.
  - Improved node-to-macro compilation logic for bi-directional synchronization.
  - Redesigned the Properties Panel to include contextual help for bracket interpolation (`[[field]]`).
- **💫 Fluid Interface**: Implemented Framer Motion spring-based animations for node spawning and UI transitions.
- **📅 Standardized Dates**: Added automatic formatting string defaults (`%Y-%m-%d`) to new Date variables to ensure immediate functionality.

## ✨ Key Features

| Feature | Description |
| :--- | :--- |
| **🎨 Blueprint Mode** | A visual nodes editor to build complex text expansion logic (Variable chaining). |
| **⚡ Quick Mode** | Speed-oriented editor for simple replacements with instant variable injection. |
| **👁️ Live Preview** | Real-time formatted YAML generation as you construct your logic. |
| **🔄 Hybrid Sync** | Seamlessly switch between Blueprint and Quick modes with bi-directional synchronization. |
| **🛡️ Auto-Restart** | Instant propagation of changes to the Espanso engine directly from the UI. |
| **📦 Autonomous Onboarding** | Built-in installer support to help new users set up the Espanso engine directly from the app. |

## 🛠️ Tech Stack

- **Backend:** [Rust](https://www.rust-lang.org/) + [Tauri 2.0](https://tauri.app/)
- **Frontend:** [React 19](https://react.dev/) + [Vite 6](https://vitejs.dev/)
- **State:** [Zustand](https://github.com/pmndrs/zustand)
- **Visuals:** [React Flow](https://reactflow.dev/) (xyflow) + Framer Motion
- **Styling:** Tailwind CSS (Glassmorphism & Dark Mode)

## 📖 Usage Instructions

### 1. Home Dashboard
When you launch the app, you'll see all your existing matches from your `base.yml`. 
- **Search**: Use the top search bar to find triggers quickly.
- **Edit**: Click the pencil icon to modify a macro.
- **Delete**: Click the trash icon to remove a snippet permanently.

### 2. Creating Macros (Quick Mode)
Click the **"+"** icon in the sidebar.
1. Enter a **Trigger** (e.g., `:id`).
2. Type your **Replacement** text in the main area.
3. Use **Quick Add** buttons to insert dynamic variables (Date, Clipboard, Shell).
4. Configure variable settings in the cards that appear below.
5. Hit **"Save"** in the top bar.

### 3. Blueprint Editor (Visual Mode)
Toggle to **Blueprint** in the header for advanced logic.
- **Nodes**: Drag and drop output types (Text, Shell, Date) from the left palette.
- **Connections**: Connect the "Trigger" node to various output nodes to chain text together.
- **Properties**: Select a node to edit its specific values on the right sidebar.

### 4. Live Preview
The right-hand panel shows the exact YAML code that will be written to your configuration. You can toggle this panel with the expand/collapse handle.

---

## 🛠️ Development & Build

### Prerequisites
1. Installed **[Node.js](https://nodejs.org/)** (LTS)
2. Installed **[Rust Toolchain](https://rustup.rs/)**
3. Installed and running **[Espanso](https://espanso.org/)**

### Steps
1. **Clone & Install:**
   ```bash
   git clone https://github.com/AbyssLinTU/espanso-studio.git
   cd espanso-studio
   npm install
   ```

2. **Run Dev:**
   ```bash
   npm run tauri dev
   ```

3. **Build:**
   ```bash
   npm run tauri build
   ```

---

<p align="center">Made with ❤️ for productivity lovers by AbyssLinTU.</p>
