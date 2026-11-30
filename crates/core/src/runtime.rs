use anyhow::{ensure, Context, Result};
use futures_util::StreamExt;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::io::AsyncWriteExt;

#[derive(Deserialize)]
struct Bundle {
    url: String,
    files: BTreeMap<String, String>,
}

pub fn directory() -> Result<PathBuf> {
    Ok(crate::default_data_directory()?
        .join("runtime")
        .join(env!("CARGO_PKG_VERSION")))
}

pub fn executable(name: &str) -> Option<PathBuf> {
    let root = directory().ok()?;
    ["media", "extractor", "torrent"]
        .into_iter()
        .map(|group| root.join(group).join(name))
        .find(|path| path.is_file())
}

pub async fn ensure(name: &str) -> Result<()> {
    if !cfg!(windows) {
        return Ok(());
    }
    let file = if name.ends_with(".dll") {
        name.to_owned()
    } else {
        format!("{name}.exe")
    };
    if std::env::var_os(format!("FLUX_{}", name.to_uppercase())).is_some()
        || executable(&file).is_some()
    {
        return Ok(());
    }
    let bundles: BTreeMap<String, Bundle> =
        serde_json::from_str(include_str!("../resources/runtime-windows.json"))?;
    let (group, bundle) = bundles
        .into_iter()
        .find(|(_, bundle)| bundle.files.contains_key(&file))
        .context("Unknown runtime component")?;
    if let Some(path) = crate::bundled_runtime(&file) {
        // Extractors from an older installation must not shadow the current one.
        if name != "yt-dlp"
            || file_hash(&path)?
                == *bundle
                    .files
                    .get(&file)
                    .context("Missing extractor checksum")?
        {
            return Ok(());
        }
    }
    ensure!(
        bundle.files.contains_key(&file),
        "Unknown runtime component"
    );
    static DOWNLOAD: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = DOWNLOAD.lock().await;
    let destination = directory()?.join(&group);
    tokio::fs::create_dir_all(destination.parent().context("Missing runtime parent")?).await?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(destination.with_extension("lock"))?;
    let mut acquired = false;
    for _ in 0..1200 {
        match fs2::FileExt::try_lock_exclusive(&lock) {
            Ok(()) => {
                acquired = true;
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                tokio::time::sleep(Duration::from_millis(250)).await
            }
            Err(error) => return Err(error.into()),
        }
    }
    ensure!(acquired, "Runtime setup is busy; try again shortly");
    if destination.join(&file).is_file() {
        return Ok(());
    }
    let stage = destination.with_extension(format!("{}-tmp", uuid::Uuid::new_v4()));
    tokio::fs::create_dir(&stage).await?;
    let result = async {
        let archive = stage.join("runtime.zip");
        if let Some(local) = std::env::var_os("FLUX_RUNTIME_ARCHIVE") {
            let mut local = PathBuf::from(local);
            if local.is_dir() { local = local.join(format!("Flux-{}-{group}-windows-x64.zip",env!("CARGO_PKG_VERSION"))); }
            ensure!(tokio::fs::metadata(&local).await?.len() <= 128*1024*1024,"Runtime archive exceeds the size limit");
            tokio::fs::copy(local,&archive).await?;
        } else {
        let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(15)).timeout(Duration::from_secs(300)).build()?;
        let response = client.get(&bundle.url).send().await?.error_for_status()?;
        ensure!(response.url().scheme() == "https", "Runtime download must use HTTPS");
        let mut stream = response.bytes_stream();
        let mut output = tokio::fs::File::create(&archive).await?;
        let mut total = 0usize;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?; total += chunk.len();
            ensure!(total <= 128*1024*1024, "Runtime archive exceeds the size limit");
            output.write_all(&chunk).await?;
        }
        output.sync_all().await?; drop(output);
        }
        let extraction = stage.clone();
        tokio::task::spawn_blocking(move || unpack(&archive, &extraction, &bundle.files)).await??;
        // Each file is verified before the directory becomes visible to callers.
        ensure!(!destination.exists(), "Runtime folder is incomplete; close Flux and remove only its versioned runtime cache before retrying");
        tokio::fs::rename(&stage, &destination).await?;
        anyhow::Ok(())
    }.await;
    if result.is_err() {
        let _ = tokio::fs::remove_dir_all(&stage).await;
    }
    result.context("Could not prepare optional download tools. Check the connection and try again")
}

fn file_hash(path: &Path) -> Result<String> {
    let mut input = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(hex::encode(hash.finalize()))
}

fn unpack(archive: &Path, destination: &Path, files: &BTreeMap<String, String>) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
    ensure!(
        zip.len() == files.len(),
        "Unexpected runtime archive contents"
    );
    for (name, hash) in files {
        ensure!(
            !name.contains(['/', '\\']) && name != "." && name != "..",
            "Invalid runtime filename"
        );
        let mut entry = zip.by_name(name)?;
        ensure!(
            entry.size() <= 128 * 1024 * 1024 && !entry.is_dir(),
            "Invalid runtime entry"
        );
        let path = destination.join(name);
        let mut output = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)?;
        std::io::copy(&mut entry.by_ref().take(128 * 1024 * 1024 + 1), &mut output)?;
        output.sync_all()?;
        drop(output);
        ensure!(
            file_hash(&path)? == *hash,
            "Runtime checksum mismatch: {name}"
        );
    }
    std::fs::remove_file(archive)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verified_runtime_is_extracted_with_its_license() {
        let root = tempfile::tempdir().unwrap();
        let archive = root.path().join("runtime.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        let mut files = BTreeMap::new();
        for (name, contents) in [
            ("node.exe", b"verified tool".as_slice()),
            ("Node-LICENSE.txt", b"license".as_slice()),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut zip, contents).unwrap();
            files.insert(name.to_owned(), hex::encode(Sha256::digest(contents)));
        }
        zip.finish().unwrap();
        unpack(&archive, root.path(), &files).unwrap();
        assert!(!archive.exists());
        assert_eq!(
            std::fs::read(root.path().join("node.exe")).unwrap(),
            b"verified tool"
        );
        assert_eq!(
            std::fs::read(root.path().join("Node-LICENSE.txt")).unwrap(),
            b"license"
        );
    }
    #[test]
    fn corrupt_runtime_is_never_installed() {
        let root = tempfile::tempdir().unwrap();
        let archive = root.path().join("runtime.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        zip.start_file(
            "ffmpeg.exe",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
        std::io::Write::write_all(&mut zip, b"wrong tool").unwrap();
        zip.finish().unwrap();
        assert!(unpack(
            &archive,
            root.path(),
            &BTreeMap::from([("ffmpeg.exe".into(), "0".repeat(64))])
        )
        .is_err());
        assert!(!root.path().join("../ffmpeg.exe").exists());
    }
}
