use std::path::PathBuf;
use std::process::Command;

pub fn candidate_binaries() -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = Vec::new();

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            list.push(dir.join("espanso"));
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        list.push(PathBuf::from(&home).join(".local/bin/espanso"));
    }

    list.push(PathBuf::from("/usr/local/bin/espanso"));
    list.push(PathBuf::from("/opt/homebrew/bin/espanso"));
    list.push(PathBuf::from("/Applications/Espanso.app/Contents/MacOS/espanso"));
    list
}

pub fn find_espanso() -> Option<PathBuf> {
    candidate_binaries().into_iter().find(|p| p.is_file())
}

fn run_step(label: &str, cmd: &mut Command) -> Result<(), String> {
    match cmd.output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(format!(
            "{} failed: {}",
            label,
            String::from_utf8_lossy(&out.stderr).trim()
        )),
        Err(e) => Err(format!("{} could not start: {}", label, e)),
    }
}

#[cfg(target_os = "linux")]
static INSTALLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(target_os = "linux")]
pub fn install_unix() -> Result<String, String> {
    use std::sync::atomic::Ordering;
    if INSTALLING.swap(true, Ordering::SeqCst) {
        return Err("An installation is already in progress".to_string());
    }
    let result = install_linux_inner();
    INSTALLING.store(false, Ordering::SeqCst);
    result
}

#[cfg(target_os = "linux")]
fn install_linux_inner() -> Result<String, String> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let home = std::env::var("HOME").map_err(|e| format!("Could not find HOME: {}", e))?;
    let bin_dir = PathBuf::from(&home).join(".local/bin");
    fs::create_dir_all(&bin_dir).map_err(|e| format!("Could not create {}: {}", bin_dir.display(), e))?;

    let wayland = std::env::var("XDG_SESSION_TYPE")
        .map(|v| v.eq_ignore_ascii_case("wayland"))
        .unwrap_or(false);
    let asset = "Espanso-X11.AppImage";
    let url = format!("https://github.com/espanso/espanso/releases/latest/download/{}", asset);

    let target = bin_dir.join("espanso");
    let partial = bin_dir.join("espanso.download");

    run_step(
        "Download",
        Command::new("curl")
            .args(["-fsSL", "--retry", "2", "-o"])
            .arg(&partial)
            .arg(&url),
    )?;

    fs::set_permissions(&partial, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Could not mark installer executable: {}", e))?;
    fs::rename(&partial, &target).map_err(|e| format!("Could not place binary: {}", e))?;

    let mut notes: Vec<String> = Vec::new();

    if wayland {
        notes.push("The official release has no Wayland AppImage, so the X11 build was installed; text expansion may be limited in native Wayland apps".to_string());
    }

    if let Err(e) = run_step(
        "Service registration",
        Command::new(&target).env("APPIMAGE_EXTRACT_AND_RUN", "1").args(["service", "register"]),
    ) {
        notes.push(e);
    }

    if let Err(e) = run_step(
        "Start",
        Command::new(&target).env("APPIMAGE_EXTRACT_AND_RUN", "1").arg("start"),
    ) {
        notes.push(e);
    }

    let mut message = format!("Espanso installed to {}", target.display());
    if !notes.is_empty() {
        message.push_str(&format!(". Needs attention: {}", notes.join("; ")));
    }
    Ok(message)
}

#[cfg(target_os = "macos")]
pub fn install_unix() -> Result<String, String> {
    let brew = ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file());

    let brew = match brew {
        Some(path) => path,
        None => {
            let _ = Command::new("open").arg("https://espanso.org/docs/install/mac/").spawn();
            return Ok("Homebrew was not found. The official macOS install page was opened in your browser".to_string());
        }
    };

    run_step("Homebrew install", Command::new(&brew).args(["install", "--cask", "espanso"]))?;

    let mut message = "Espanso installed with Homebrew".to_string();
    if let Some(binary) = find_espanso() {
        if let Err(e) = run_step("Service registration", Command::new(binary).args(["service", "register"])) {
            message.push_str(&format!(". Needs attention: {}", e));
        }
    }
    message.push_str(". Grant Accessibility access to Espanso in System Settings when macOS asks");
    Ok(message)
}

#[cfg(all(not(target_os = "linux"), not(target_os = "macos"), not(target_os = "windows")))]
pub fn install_unix() -> Result<String, String> {
    Err("Automatic installation is not supported on this system".to_string())
}
