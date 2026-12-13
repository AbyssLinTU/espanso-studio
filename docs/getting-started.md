# Getting Started

## What you need

- A desktop OS: Windows, Linux or macOS. The Rust code contains platform-specific code for all three.
- Espanso installed and running. If it is missing, the app offers to install it (see below).
- A Python interpreter named `python` on the PATH only if you plan to use Python script macros.

## Installing Espanso Studio

Release installers are not described in this repository. To run the app you build it from source, which is covered in [development.md](development.md). In short:

```bash
git clone https://github.com/AbyssLinTU/espanso-studio.git
cd espanso-studio
npm install
npm run tauri dev
```

To produce an installable bundle use `npm run tauri build`. The bundle targets are set to "all" in src-tauri/tauri.conf.json, so Tauri produces every format available on the host platform.

## First launch

On startup the app shows a spinner with the text "Waking up Tauri..." and then runs this sequence (src/App.tsx, function `fetchFiles`):

1. It asks the backend whether Espanso is installed (command `check_espanso_installed`).
2. If not installed, it shows the install modal and stops loading files.
3. If installed, it lists the `.yml` and `.yaml` files in the Espanso match directory (command `list_yaml_files`).
4. If at least one file exists, the first file in alphabetical order becomes the active file. It is read and parsed, and its matches appear on the Home screen.
5. If the directory has no YAML files, the Home screen is empty and no active file is set. Saving then fails with the message "No file selected – cannot save". Create a file such as `base.yml` in the match directory first.

The match directory is resolved as follows (src-tauri/src/lib.rs, `get_espanso_config_dir`):

- Windows: `%APPDATA%\espanso\match`
- Linux and macOS: `$XDG_CONFIG_HOME/espanso/match` when `XDG_CONFIG_HOME` is set and not empty, otherwise `$HOME/.config/espanso/match`.

The app does not special-case macOS. If your Espanso installation reads a different directory, run `espanso path` in a terminal and compare. The Help screen also shows the resolved path of `base.yml`.

Only the first file is edited. The file list is not shown anywhere in the current UI (see [known-issues.md](known-issues.md)).

## The install modal

When Espanso is not found, a modal titled "Espanso Not Found" appears with the text that Espanso is required and that the app can install it: the bundled installer on Windows, Homebrew on macOS, or the official AppImage on Linux.

Buttons:

- Install Now: starts the platform installer. While running, the button shows a spinner and is disabled. On success a toast shows the result message for 8 seconds. On failure a toast reads "Installation failed: <reason>" for 10 seconds.
- I'll do it later: closes the modal.
- The X in the corner and a click on the dark backdrop also close the modal.

A note under the buttons says: "After installation, please restart Espanso Studio to apply changes." The app only checks for Espanso once at startup, so restart the app after installing.

What each platform does is described in [installer.md](installer.md):

- Windows: launches the bundled `espanso-installer.exe` and returns immediately. You finish the installation in that installer.
- Linux: downloads the X11 AppImage to `~/.local/bin/espanso` with `curl`, then tries to register and start the service. On Wayland the X11 build is still used and a note about limited expansion is shown.
- macOS: runs `brew install --cask espanso` if Homebrew exists, otherwise opens the official install page in the browser. Grant Accessibility access when macOS asks.

## Installing Espanso manually

If you prefer to install Espanso yourself, follow the official instructions at https://espanso.org/docs/install/. After installation, verify in a terminal:

```bash
espanso --version
espanso path
```

Then start Espanso Studio. Note that on non-Windows systems the app treats Espanso as installed when it finds an executable named `espanso` in the PATH, in `~/.local/bin`, `/usr/local/bin`, `/opt/homebrew/bin` or the macOS application bundle. On every platform the app also treats Espanso as installed if the config directory already exists.

## Your first macro

1. Click the plus icon (label "New Macro") in the left sidebar.
2. Type a trigger such as `:hi` in the Trigger field in the header.
3. Type "Hello there" in the Replacement Snippet text area.
4. Click Save, or press Ctrl+S.

The app shows "Macro created successfully", returns to Home, writes the YAML file, writes a sidecar file, and restarts Espanso. Type `:hi` in any application to test it, or use the "Test your macros here..." field on the Home screen.

Continue with [user-guide.md](user-guide.md).
