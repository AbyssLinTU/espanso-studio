# Installer and Espanso Detection

Source: src-tauri/src/installer.rs and the commands in src-tauri/src/lib.rs.

## find_espanso

`candidate_binaries()` builds this ordered list:

1. `espanso` inside each directory of `PATH`.
2. `$HOME/.local/bin/espanso`.
3. `/usr/local/bin/espanso`.
4. `/opt/homebrew/bin/espanso`.
5. `/Applications/Espanso.app/Contents/MacOS/espanso`.

`find_espanso()` returns the first candidate for which `is_file()` is true, or `None`. It is used by `check_espanso_installed` and `restart_espanso` on non-Windows systems and by the macOS installer.

## check_espanso_installed

Windows, in order:

1. Run `cmd /C espanso --version` hidden; success means installed.
2. `C:\Program Files\espanso\espanso.exe` exists.
3. `%LOCALAPPDATA%\espanso\espanso.exe` exists.

Non-Windows: `find_espanso()` returns a path.

All platforms, as the last fallback: the Espanso config directory exists. This means a leftover config directory makes the app believe Espanso is installed even when the executable is missing.

## install_espanso

Dispatch in lib.rs:

- Windows: resolves `resources/espanso-installer.exe` from the bundled resources, launches it hidden with `spawn` and returns "The Espanso installer was launched" immediately. It does not wait or verify the result. The executable is committed to the repository at src-tauri/resources/espanso-installer.exe and bundled through `"resources": ["resources/*"]`.
- Linux and macOS: runs `installer::install_unix` with `spawn_blocking` so the UI thread is not blocked.
- Any other target: `install_unix` returns "Automatic installation is not supported on this system".

The frontend (`EspansoService.install`) calls `invoke` directly, so any `Err` becomes a rejected promise shown in the modal as "Installation failed: <message>".

## Linux

1. Requires `HOME`. Creates `~/.local/bin` if needed.
2. Chooses the asset by the `XDG_SESSION_TYPE` environment variable. Case-insensitive `wayland` selects `Espanso-Wayland.AppImage`; anything else selects `Espanso-X11.AppImage`.
3. Downloads `https://github.com/espanso/espanso/releases/latest/download/<asset>` with `curl -fL --retry 2 -o ~/.local/bin/espanso.download`. A failure here aborts with "Download failed: <stderr>" (or "Download could not start" if curl is missing).
4. Sets mode 0755 and renames to `~/.local/bin/espanso`.
5. Non-fatal steps, each collected as a note on failure:
   - Wayland only: `pkexec setcap cap_dac_override+p <binary>` (a graphical privilege prompt).
   - `espanso service register` with `APPIMAGE_EXTRACT_AND_RUN=1`.
   - `espanso start` with `APPIMAGE_EXTRACT_AND_RUN=1`.
6. Returns "Espanso installed to <path>" plus ". Needs attention: <notes joined by '; '>" when any step failed.

Requirements: `curl` on PATH, network access to GitHub, and for Wayland a polkit agent. `~/.local/bin` must be on PATH for a terminal to find `espanso`, although the app also searches that directory directly.

## macOS

1. Looks for `/opt/homebrew/bin/brew` then `/usr/local/bin/brew`.
2. Without Homebrew: runs `open https://espanso.org/docs/install/mac/` and returns the message "Homebrew was not found. The official macOS install page was opened in your browser" as a success.
3. With Homebrew: `brew install --cask espanso`. Failure aborts with "Homebrew install failed: <stderr>".
4. If `find_espanso()` now finds a binary, runs `<binary> service register`. A failure appends "Needs attention".
5. Appends a reminder to grant Accessibility access in System Settings.

## Windows restart and hidden windows

On Windows every spawned process uses the `CREATE_NO_WINDOW` flag (0x08000000) to avoid console flashes. `restart_espanso` runs `cmd /C "espanso restart"` and does not wait for completion.

## Command line helper

`run_step(label, command)` runs a command to completion and returns `Ok` on a zero exit. On a non-zero exit it returns "<label> failed: <stderr trimmed>", and on a spawn error "<label> could not start: <error>".
