use anyhow::{ensure, Context, Result};
use tauri::{Emitter, Manager};

#[tauri::command]
pub async fn update_portable(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> Result<(), String> {
    if window.label() != "main" && !window.label().starts_with("settings-") {
        return Err("Update must be started from Flux settings".into());
    }
    apply(&app).await.map_err(|e| format!("{e:#}"))
}

async fn apply(app: &tauri::AppHandle) -> Result<()> {
    ensure!(
        cfg!(windows),
        "Portable self-update is available on Windows"
    );
    let root = flux_core::portable::root().context("This is not a portable installation")?;
    let executable = std::env::current_exe()?;
    let application = executable
        .parent()
        .context("Missing portable application folder")?
        .to_owned();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()?;
    let mut response = client
        .get("https://github.com/Hactor00/Flux/releases/latest/download/latest.json")
        .send()
        .await?
        .error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= 65536,
            "Update metadata is too large"
        );
        bytes.extend_from_slice(&chunk);
    }
    let manifest: serde_json::Value = serde_json::from_slice(&bytes)?;
    let version = manifest["version"]
        .as_str()
        .context("Missing update version")?;
    ensure!(
        flux_core::browser_connection::valid_version(version),
        "Invalid update version"
    );
    let numbers = |text: &str| {
        text.split('.')
            .map(|v| v.parse::<u16>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    ensure!(
        numbers(version) > numbers(env!("CARGO_PKG_VERSION")),
        "Flux is already up to date"
    );
    let package = &manifest["platforms"]["windows-x86_64-portable"];
    let url = package["url"]
        .as_str()
        .context("Portable update is not published yet")?;
    ensure!(url == format!("https://github.com/Hactor00/Flux/releases/download/v{version}/Flux-{version}-windows-x64.zip"), "Unexpected portable update address");
    let signature = package["signature"]
        .as_str()
        .context("Portable update is not signed")?;
    let stage = root
        .join("Data/Flux/updates")
        .join(uuid::Uuid::new_v4().to_string());
    tokio::fs::create_dir_all(&stage).await?;
    let archive = stage.join("update.zip");
    let mut response = client.get(url).send().await?.error_for_status()?;
    let total = response.content_length();
    use tokio::io::AsyncWriteExt;
    let mut file = tokio::fs::File::create(&archive).await?;
    let mut downloaded = 0u64;
    while let Some(chunk) = response.chunk().await? {
        downloaded += chunk.len() as u64;
        ensure!(
            downloaded <= 128 * 1024 * 1024,
            "Portable update is too large"
        );
        file.write_all(&chunk).await?;
        let _ = app.emit(
            "portable-update-progress",
            serde_json::json!({"downloaded":downloaded,"total":total}),
        );
    }
    file.sync_all().await?;
    drop(file);
    let key = include_str!("../tauri.conf.json");
    let config: serde_json::Value = serde_json::from_str(key)?;
    flux_core::signing::verify_update(
        &archive,
        config["plugins"]["updater"]["pubkey"]
            .as_str()
            .context("Missing updater key")?,
        signature,
        Some(version),
    )?;
    let payload = stage.join("app");
    let archive_copy = archive.clone();
    let payload_copy = payload.clone();
    let version = version.to_owned();
    tokio::task::spawn_blocking(move || {
        flux_core::portable::unpack_update(&archive_copy, &payload_copy, &version)
    })
    .await??;
    let helper = stage.join("apply.ps1");
    tokio::fs::write(&helper, include_bytes!("../portable-update.ps1")).await?;
    app.state::<crate::Backend>()
        .engine
        .prepare_update()
        .await?;
    let mut command = std::process::Command::new("powershell.exe");
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&helper)
        .arg("-FluxProcessId")
        .arg(std::process::id().to_string())
        .arg("-Application")
        .arg(&application)
        .arg("-Stage")
        .arg(&payload)
        .arg("-Executable")
        .arg(&executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    if let Err(error) = command.spawn() {
        let _ = app.state::<crate::Backend>().engine.abort_update().await;
        return Err(error.into());
    }
    Ok(())
}
