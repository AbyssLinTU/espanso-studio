mod assistant;
mod chunker;
mod connection;
mod diagnostics;
mod embeddings;
mod index;
mod installer;
mod prompt;
mod settings;
mod types;

use std::fs;
use std::path::PathBuf;
#[allow(unused_imports)]
use tauri::Manager;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn get_espanso_config_dir() -> Result<PathBuf, String> {
    #[cfg(target_os = "windows")]
    {
        let appdata = std::env::var("APPDATA").map_err(|e| format!("Could not find APPDATA: {}", e))?;
        let mut path = PathBuf::from(appdata);
        path.push("espanso");
        Ok(path)
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg_config) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg_config.is_empty() {
                let mut path = PathBuf::from(xdg_config);
                path.push("espanso");
                return Ok(path);
            }
        }
        let home = std::env::var("HOME").map_err(|e| format!("Could not find HOME: {}", e))?;
        let mut path = PathBuf::from(home);
        path.push(".config");
        path.push("espanso");
        Ok(path)
    }
}

#[tauri::command]
fn get_espanso_path() -> Result<String, String> {
    let mut path = get_espanso_config_dir()?;
    path.push("match");
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
fn list_yaml_files() -> Result<Vec<String>, String> {
    let path_str = get_espanso_path()?;
    let path = PathBuf::from(path_str);
    
    let mut files = Vec::new();
    if path.exists() && path.is_dir() {
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                if let Ok(file_type) = entry.file_type() {
                    if file_type.is_file() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.ends_with(".yml") || name.ends_with(".yaml") {
                            files.push(name);
                        }
                    }
                }
            }
        }
    }
    files.sort();
    Ok(files)
}

#[tauri::command]
fn read_file(filename: String) -> Result<String, String> {
    let mut path = PathBuf::from(get_espanso_path()?);
    path.push(&filename);
    fs::read_to_string(path).map_err(|e| format!("Failed to read {}: {}", filename, e))
}

#[tauri::command]
fn save_file(filename: String, content: String) -> Result<(), String> {
    let mut path = PathBuf::from(get_espanso_path()?);
    path.push(&filename);
    
    // Create backup if file exists (.bak)
    if path.exists() {
        let mut bak_path = path.clone();
        bak_path.set_extension("bak");
        fs::copy(&path, &bak_path).map_err(|e| e.to_string())?;
    }
    
    fs::write(path, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn restart_espanso() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    std::process::Command::new("cmd")
        .args(["/C", "espanso restart"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| e.to_string())?;

    #[cfg(not(target_os = "windows"))]
    {
        let binary = installer::find_espanso().unwrap_or_else(|| PathBuf::from("espanso"));
        std::process::Command::new(binary)
            .arg("restart")
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
fn check_espanso_installed() -> bool {
    #[cfg(target_os = "windows")]
    {
        let output = std::process::Command::new("cmd")
            .args(["/C", "espanso --version"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        if output.is_ok() && output.unwrap().status.success() {
            return true;
        }

        let common_path = "C:\\Program Files\\espanso\\espanso.exe";
        if std::path::Path::new(common_path).exists() {
            return true;
        }

        let local_appdata = std::env::var("LOCALAPPDATA").unwrap_or_default();
        if !local_appdata.is_empty() {
            let user_path = std::path::Path::new(&local_appdata).join("espanso\\espanso.exe");
            if user_path.exists() {
                return true;
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if installer::find_espanso().is_some() {
            return true;
        }
    }

    if let Ok(config_path) = get_espanso_config_dir() {
        if config_path.exists() {
            return true;
        }
    }

    false
}

#[tauri::command]
async fn install_espanso(app: tauri::AppHandle) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let resource_path = app.path().resolve("resources/espanso-installer.exe", tauri::path::BaseDirectory::Resource)
            .map_err(|e| format!("Could not find installer: {}", e))?;
        std::process::Command::new(resource_path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {}", e))?;
        Ok("The Espanso installer was launched".to_string())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        tauri::async_runtime::spawn_blocking(installer::install_unix)
            .await
            .map_err(|e| e.to_string())?
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_shell::init())
    .plugin(tauri_plugin_fs::init())
    .manage(assistant::AssistantState::default())
    .manage(index::IndexLock::default())
    .manage(diagnostics::TraceStore::default())
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
        get_espanso_path,
        list_yaml_files,
        read_file,
        save_file,
        restart_espanso,
        check_espanso_installed,
        install_espanso,
        settings::get_settings,
        settings::save_settings,
        settings::set_api_key,
        settings::clear_api_key,
        connection::test_connection,
        index::index_status,
        index::rebuild_index,
        index::clear_index,
        assistant::assistant_ask,
        assistant::assistant_cancel,
        diagnostics::run_diagnostics,
        diagnostics::assistant_traces,
        diagnostics::clear_assistant_traces
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
