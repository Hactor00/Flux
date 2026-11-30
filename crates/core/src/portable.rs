use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn root_for(executable: &Path) -> Option<PathBuf> {
    let parent = executable.parent()?;
    if !parent.join(".flux-portable").is_file() {
        return None;
    }
    // PortableApps layout: FluxPortable/App/Flux/<executable>.
    let root = parent
        .parent()
        .and_then(Path::parent)
        .filter(|root| parent == root.join("App/Flux"))
        .unwrap_or(parent);
    Some(root.to_owned())
}

pub fn root() -> Option<PathBuf> {
    root_for(&std::env::current_exe().ok()?)
}

pub fn downloads() -> Option<PathBuf> {
    root().map(|root| root.join("Downloads"))
}

pub fn unpack_update(archive: &Path, destination: &Path, version: &str) -> Result<()> {
    use anyhow::{ensure, Context};
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
    let prefix = format!("Flux-{version}-windows-x64/");
    ensure!(zip.len() <= 20000, "Too many update files");
    let mut bytes = 0u64;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let name = entry
            .name()
            .strip_prefix(&prefix)
            .context("Unexpected update layout")?;
        let path = Path::new(name);
        ensure!(
            !path.is_absolute()
                && path
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_))
                        && !c.as_os_str().to_string_lossy().ends_with(['.', ' ']))
                && !name.contains(['\\', ':']),
            "Invalid update path"
        );
        ensure!(
            !path.components().next().is_some_and(|c| {
                let name = c.as_os_str().to_string_lossy();
                name.eq_ignore_ascii_case("Data") || name.eq_ignore_ascii_case("Downloads")
            }),
            "Update contains user data"
        );
        ensure!(
            entry.unix_mode().is_none_or(|m| m & 0o170000 != 0o120000),
            "Update contains a symbolic link"
        );
        bytes = bytes
            .checked_add(entry.size())
            .context("Update size overflow")?;
        ensure!(bytes <= 256 * 1024 * 1024, "Expanded update is too large");
        let output = destination.join(path);
        if entry.is_dir() {
            std::fs::create_dir_all(&output)?;
            continue;
        }
        std::fs::create_dir_all(output.parent().context("Missing update parent")?)?;
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&output)?;
        std::io::copy(&mut entry, &mut file)?;
        file.sync_all()?;
    }
    ensure!(
        destination.join("flux-desktop.exe").is_file()
            && destination.join("flux-native-host.exe").is_file()
            && destination.join(".flux-portable").is_file(),
        "Incomplete portable update"
    );
    Ok(())
}

pub(crate) fn relocate(value: &mut serde_json::Value, old: &Path, new: &Path) {
    match value {
        serde_json::Value::String(text) => {
            if let Ok(relative) =
                Path::new(text.strip_prefix("\\\\?\\").unwrap_or(text)).strip_prefix(old)
            {
                *text = new.join(relative).to_string_lossy().into_owned();
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                relocate(item, old, new);
            }
        }
        serde_json::Value::Object(items) => {
            for item in items.values_mut() {
                relocate(item, old, new);
            }
        }
        _ => {}
    }
}

pub(crate) async fn restore_location(store: &crate::store::Store, data: &Path) -> Result<()> {
    let Some(root) = root() else {
        return Ok(());
    };
    // Explicit --data test/CLI directories must never be migrated as portable data.
    if tokio::fs::canonicalize(root.join("Data/Flux"))
        .await
        .ok()
        .as_deref()
        != Some(data)
    {
        return Ok(());
    }
    restore_location_at(store, data, &root).await
}

async fn relocate_torrent_destinations(data: &Path, old: &Path, new: &Path) -> Result<()> {
    if let Ok(mut entries) = tokio::fs::read_dir(data.join("torrents")).await {
        while let Some(entry) = entries.next_entry().await? {
            if entry
                .file_name()
                .to_string_lossy()
                .ends_with(".destination.json")
            {
                let mut value = serde_json::from_slice(&tokio::fs::read(entry.path()).await?)?;
                relocate(&mut value, old, new);
                tokio::fs::write(entry.path(), serde_json::to_vec(&value)?).await?;
            }
        }
    }
    Ok(())
}

async fn restore_location_at(store: &crate::store::Store, data: &Path, root: &Path) -> Result<()> {
    let record = data.join("portable-root.json");
    let mut previous: Option<PathBuf> = match tokio::fs::read(&record).await {
        Ok(bytes) => Some(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    if previous.is_none() {
        if let Some(downloads) = store.settings().await?.download_directory {
            let text = downloads.to_string_lossy();
            let downloads = Path::new(text.strip_prefix("\\\\?\\").unwrap_or(&text));
            if downloads.ends_with("Data/Downloads") {
                previous = downloads
                    .parent()
                    .and_then(Path::parent)
                    .map(Path::to_owned);
            }
        }
    }
    if let Some(previous) = previous.filter(|previous| previous != root) {
        store
            .relocate_portable(previous.clone(), root.to_owned())
            .await?;
        relocate_torrent_destinations(data, &previous, root).await?;
    }
    tokio::fs::write(record, serde_json::to_vec(&root)?).await?;
    let old_downloads = root.join("Data/Downloads");
    let new_downloads = root.join("Downloads");
    let empty_destination = new_downloads.is_dir()
        && !std::fs::symlink_metadata(&new_downloads)?
            .file_type()
            .is_symlink()
        && std::fs::read_dir(&new_downloads)?.next().is_none();
    if old_downloads.is_dir()
        && (!new_downloads.exists() || empty_destination)
        && !std::fs::symlink_metadata(&old_downloads)?
            .file_type()
            .is_symlink()
    {
        if empty_destination {
            tokio::fs::remove_dir(&new_downloads).await?;
        }
        tokio::fs::rename(&old_downloads, &new_downloads).await?;
        if let Err(error) = store
            .relocate_portable(old_downloads.clone(), new_downloads.clone())
            .await
        {
            tokio::fs::rename(&new_downloads, &old_downloads).await?;
            return Err(error);
        }
        relocate_torrent_destinations(data, &old_downloads, &new_downloads).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_updates_reject_user_data_and_path_aliases() {
        for name in [
            "data/history.sqlite",
            "DOWNLOADS/file.bin",
            "../outside",
            "Data./file",
            "nested /file",
            "C:/file",
        ] {
            let temp = tempfile::tempdir().unwrap();
            let archive = temp.path().join("update.zip");
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
            zip.start_file(
                format!("Flux-3.0.0-windows-x64/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            std::io::Write::write_all(&mut zip, b"invalid").unwrap();
            zip.finish().unwrap();
            assert!(
                unpack_update(&archive, &temp.path().join("stage"), "3.0.0").is_err(),
                "{name}"
            );
            assert!(!temp.path().join("outside").exists());
        }
    }

    #[tokio::test]
    async fn old_portable_downloads_and_torrent_paths_move_together() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("FluxPortable");
        let data = root.join("Data/Flux");
        std::fs::create_dir_all(data.join("torrents")).unwrap();
        std::fs::create_dir_all(root.join("Data/Downloads")).unwrap();
        std::fs::create_dir(root.join("Downloads")).unwrap();
        std::fs::write(root.join("Data/Downloads/movie.bin"), b"keep").unwrap();
        let store = crate::store::Store::open(&data.join("tasks.sqlite")).unwrap();
        store
            .save_settings(crate::Settings {
                download_directory: Some(root.join("Data/Downloads")),
                ..Default::default()
            })
            .await
            .unwrap();
        let descriptor = data.join("torrents/test.destination.json");
        std::fs::write(
            &descriptor,
            serde_json::to_vec(
                &serde_json::json!({"destination":root.join("Data/Downloads/movie.bin")}),
            )
            .unwrap(),
        )
        .unwrap();
        restore_location_at(&store, &data, &root).await.unwrap();
        assert_eq!(
            std::fs::read(root.join("Downloads/movie.bin")).unwrap(),
            b"keep"
        );
        assert_eq!(
            store.settings().await.unwrap().download_directory,
            Some(root.join("Downloads"))
        );
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(descriptor).unwrap()).unwrap();
        assert_eq!(
            Path::new(value["destination"].as_str().unwrap()),
            root.join("Downloads/movie.bin")
        );
        restore_location_at(&store, &data, &root).await.unwrap();
    }
    #[test]
    fn portable_layout_and_path_relocation() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("FluxPortable");
        std::fs::create_dir_all(root.join("App/Flux")).unwrap();
        assert!(root_for(&root.join("App/Flux/flux-desktop.exe")).is_none());
        std::fs::write(root.join("App/Flux/.flux-portable"), []).unwrap();
        assert_eq!(
            root_for(&root.join("App/Flux/flux-native-host.exe")),
            Some(root.clone())
        );
        std::fs::write(root.join(".flux-portable"), []).unwrap();
        assert_eq!(root_for(&root.join("flux-desktop.exe")), Some(root.clone()));
        let moved = temp.path().join("Moved");
        let external = temp.path().join("external/file.mp4");
        let mut value = serde_json::json!({"destination":root.join("Data/Downloads/movie.mp4"),"external":external});
        relocate(&mut value, &root, &moved);
        assert_eq!(
            value["destination"],
            moved
                .join("Data/Downloads/movie.mp4")
                .to_string_lossy()
                .as_ref()
        );
        assert_eq!(value["external"], external.to_string_lossy().as_ref());
    }
}
