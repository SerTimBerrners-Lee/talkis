use std::fs;
use std::io::{BufReader, Read};
use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tokio::io::AsyncWriteExt;

use crate::disk_space::{self, write_error, TransferSpace};
use crate::download_cancel;
use crate::logger;
use crate::stt_packages::{self, Archive, SttPackage};

use super::{
    emit_download_progress, emit_model_download_progress_message, model_download_progress,
};

const ONNX_WINDOWS: (&str, &str, u64) = (
    "https://files.pythonhosted.org/packages/c0/b4/569d298f9fc4d286c11c45e85d9ffa9e877af12ace98af8cab52396e8f46/onnxruntime-1.23.2-cp312-cp312-win_amd64.whl",
    "25de5214923ce941a3523739d34a520aac30f21e631de53bba9174dc9c004435",
    13_470_528,
);
const ONNX_MAC: (&str, &str, u64) = (
    "https://files.pythonhosted.org/packages/1b/9e/f748cd64161213adeef83d0cb16cb8ace1e62fa501033acdd9f9341fff57/onnxruntime-1.23.2-cp312-cp312-macosx_13_0_arm64.whl",
    "b8f029a6b98d3cf5be564d52802bb50a8489ab73409fa9db0bf583eabb7c2321",
    17_195_929,
);
const ONNX_LINUX: (&str, &str, u64) = (
    "https://files.pythonhosted.org/packages/ef/88/9cc25d2bafe6bc0d4d3c1db3ade98196d5b355c0b273e6a5dc09c5d5d0d5/onnxruntime-1.23.2-cp312-cp312-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl",
    "0f9b4ae77f8e3c9bee50c27bc1beede83f786fe1d52e99ac85aa8d65a01e9b77",
    17_382_649,
);
static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn cancelled(model: &SttPackage) -> Result<(), String> {
    if download_cancel::is_cancel_requested(model.id) {
        Err(download_cancel::CANCELLED_MESSAGE.into())
    } else {
        Ok(())
    }
}

fn io_error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut reader = BufReader::new(fs::File::open(path).map_err(io_error)?);
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let bytes = reader.read(&mut buffer).map_err(io_error)?;
        if bytes == 0 {
            break;
        }
        digest.update(&buffer[..bytes]);
    }
    Ok(hex::encode(digest.finalize()))
}

async fn download(
    client: &reqwest::Client,
    model: &SttPackage,
    asset: (&str, &str, u64),
    path: &Path,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let (url, expected_hash, expected_bytes) = asset;
    cancelled(model)?;
    if path
        .metadata()
        .is_ok_and(|meta| meta.len() == expected_bytes)
    {
        let source = path.to_path_buf();
        let hash = tokio::task::spawn_blocking(move || sha256_file(&source))
            .await
            .map_err(io_error)?;
        if hash.as_deref() == Ok(expected_hash) {
            progress(expected_bytes);
            return Ok(());
        }
    }

    let directory = path.parent().ok_or("Не найдена папка модели.")?;
    let mut space = TransferSpace::new(directory, Some(expected_bytes))?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(io_error)?
        .error_for_status()
        .map_err(io_error)?;
    let partial = path.with_extension("download");
    let result = async {
        let mut file = tokio::fs::File::create(&partial).await.map_err(io_error)?;
        let mut digest = Sha256::new();
        let mut bytes = 0;
        let mut reported = 0;
        loop {
            cancelled(model)?;
            let chunk = tokio::select! {
                result = response.chunk() => result.map_err(io_error)?,
                _ = tokio::time::sleep(Duration::from_millis(400)) => continue,
            };
            let Some(chunk) = chunk else { break };
            space.before_write(bytes, chunk.len())?;
            bytes += chunk.len() as u64;
            if bytes > expected_bytes {
                return Err("Файл модели больше ожидаемого.".into());
            }
            digest.update(&chunk);
            file.write_all(&chunk).await.map_err(write_error)?;
            if bytes - reported >= 2 * 1024 * 1024 || bytes == expected_bytes {
                progress(bytes);
                reported = bytes;
            }
        }
        if bytes != expected_bytes || hex::encode(digest.finalize()) != expected_hash {
            return Err("Контрольная сумма файла модели не совпала.".into());
        }
        file.flush().await.map_err(write_error)?;
        file.sync_all().await.map_err(write_error)?;
        drop(file);
        cancelled(model)?;
        tokio::fs::rename(&partial, path).await.map_err(io_error)
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&partial).await;
    }

    result
}

fn extract_runtime(archive: &Path, directory: &Path) -> Result<(), String> {
    let mut archive =
        zip::ZipArchive::new(fs::File::open(archive).map_err(io_error)?).map_err(io_error)?;
    let library = stt_packages::runtime_library_name();
    for (entry, file_name) in [
        ("onnxruntime/LICENSE".to_string(), "LICENSE"),
        (
            "onnxruntime/ThirdPartyNotices.txt".to_string(),
            "ThirdPartyNotices.txt",
        ),
        (format!("onnxruntime/capi/{library}"), library),
    ] {
        let mut input = archive.by_name(&entry).map_err(io_error)?;
        let length = input.size();
        let mut space = TransferSpace::new(directory, Some(length))?;
        let mut output = tempfile::NamedTempFile::new_in(directory).map_err(write_error)?;
        space.copy(&mut input, &mut output)?;
        output.as_file().sync_all().map_err(write_error)?;
        output
            .persist(directory.join(file_name))
            .map_err(|e| write_error(e.error))?;
    }
    Ok(())
}

fn unpack_model_archive(
    path: &Path,
    models: &Path,
    model: &SttPackage,
    layout: &Archive,
) -> Result<(), String> {
    let mut archive = tar::Archive::new(fs::File::open(path).map_err(io_error)?);
    let mut extracted = std::collections::HashSet::new();
    for entry in archive.entries().map_err(io_error)? {
        cancelled(model)?;
        let mut entry = entry.map_err(io_error)?;
        let Some((_, suffix)) = layout
            .members
            .iter()
            .find(|(name, _)| entry.path_bytes().as_ref() == name.as_bytes())
        else {
            continue;
        };
        let asset = model
            .assets
            .iter()
            .find(|asset| asset.suffix == *suffix)
            .ok_or("Неизвестный файл в архиве GigaAM.")?;
        if !entry.header().entry_type().is_file()
            || entry.size() != asset.bytes
            || !extracted.insert(*suffix)
        {
            return Err("Некорректный файл в архиве GigaAM.".into());
        }

        let mut space = TransferSpace::new(models, Some(asset.bytes))?;
        let destination = model.path(models, suffix);
        let partial = destination.with_extension("download");
        let result = (|| {
            let mut output = fs::File::create(&partial).map_err(io_error)?;
            space.copy(&mut entry, &mut output)?;
            output.sync_all().map_err(write_error)?;
            drop(output);
            if sha256_file(&partial)? != asset.sha256 {
                return Err("Контрольная сумма файла из архива GigaAM не совпала.".into());
            }
            fs::rename(&partial, destination).map_err(io_error)
        })();
        if result.is_err() {
            let _ = fs::remove_file(partial);
        }
        result?;
    }
    if extracted.len() != layout.members.len() {
        return Err("В архиве GigaAM не хватает файлов модели.".into());
    }
    Ok(())
}

async fn ensure_model_archive(
    app: &AppHandle,
    client: &reqwest::Client,
    models: &Path,
    model: &'static SttPackage,
    layout: &'static Archive,
    total: u64,
) -> Result<(), String> {
    let directory = models.to_path_buf();
    let files_ready = tokio::task::spawn_blocking(move || {
        layout.members.iter().all(|(_, suffix)| {
            let path = model.path(&directory, suffix);
            model
                .assets
                .iter()
                .find(|asset| asset.suffix == *suffix)
                .is_some_and(|asset| {
                    path.metadata()
                        .is_ok_and(|meta| meta.is_file() && meta.len() == asset.bytes)
                        && sha256_file(&path).as_deref() == Ok(asset.sha256)
                })
        })
    })
    .await
    .map_err(io_error)?;
    if files_ready {
        return Ok(());
    }

    let extracted: u64 = model
        .assets
        .iter()
        .filter(|asset| {
            layout
                .members
                .iter()
                .any(|(_, suffix)| *suffix == asset.suffix)
        })
        .map(|asset| asset.bytes)
        .sum();
    let path = models.join(model.prefix).join("weights.tar");
    let archive_space = if path.metadata().is_ok_and(|m| m.len() == layout.bytes) {
        0
    } else {
        layout.bytes
    };
    disk_space::ensure(models, archive_space + extracted)?;
    download(
        client,
        model,
        (layout.url, layout.sha256, layout.bytes),
        &path,
        |bytes| {
            emit_download_progress(
                app,
                model_download_progress(model.id, "downloading", bytes, Some(total)),
            );
        },
    )
    .await?;
    cancelled(model)?;
    emit_model_download_progress_message(
        app,
        model.id,
        "preparing",
        layout.bytes,
        Some(total),
        "Проверяем файлы модели GigaAM.",
    );
    let directory = models.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let result = unpack_model_archive(&path, &directory, model, layout);
        let _ = fs::remove_file(path);
        result
    })
    .await
    .map_err(io_error)?
}

async fn ensure_onnx(
    client: &reqwest::Client,
    models: &Path,
    model: &SttPackage,
) -> Result<(), String> {
    let directory = stt_packages::runtime_directory(models);
    if directory
        .join(stt_packages::runtime_library_name())
        .is_file()
    {
        return Ok(());
    }
    let asset = if cfg!(all(windows, target_arch = "x86_64")) {
        ONNX_WINDOWS
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        ONNX_MAC
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        ONNX_LINUX
    } else {
        return Err("Для этой платформы нет сборки ONNX Runtime для GigaAM.".into());
    };
    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(io_error)?;
    let archive = directory.join("runtime.whl");
    download(client, model, asset, &archive, |_| {}).await?;
    tokio::task::spawn_blocking(move || {
        let result = extract_runtime(&archive, &directory);
        let _ = fs::remove_file(archive);
        result
    })
    .await
    .map_err(io_error)?
}

pub(super) async fn install(
    app: &AppHandle,
    models_url: &str,
    custom_dir: Option<&str>,
    model: &'static SttPackage,
) -> Result<String, String> {
    let _guard = INSTALL_LOCK.lock().await;
    download_cancel::clear(model.id);
    let result = install_inner(app, models_url, custom_dir, model).await;
    if matches!(&result, Err(message) if message == download_cancel::CANCELLED_MESSAGE) {
        emit_download_progress(app, model_download_progress(model.id, "cancelled", 0, None));
    }
    download_cancel::clear(model.id);
    result
}

async fn install_inner(
    app: &AppHandle,
    models_url: &str,
    custom_dir: Option<&str>,
    model: &'static SttPackage,
) -> Result<String, String> {
    let models = super::resolve_models_dir(app, custom_dir)?;
    let ready = model.ready_marker(&models);
    let package = models.join(model.prefix);
    tokio::fs::create_dir_all(&package)
        .await
        .map_err(io_error)?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(40))
        .build()
        .map_err(io_error)?;
    let direct_assets = model.assets.iter().filter(|asset| {
        model.archive.as_ref().is_none_or(|archive| {
            !archive
                .members
                .iter()
                .any(|(_, suffix)| *suffix == asset.suffix)
        })
    });
    let archive_bytes = model.archive.as_ref().map_or(0, |archive| archive.bytes);
    let total = archive_bytes + direct_assets.clone().map(|asset| asset.bytes).sum::<u64>();
    emit_model_download_progress_message(
        app,
        model.id,
        "preparing",
        0,
        Some(total),
        "Подготавливаем локальную модель.",
    );
    let mut missing_bytes = 0;
    let mut needs_archive = false;
    for asset in model.assets {
        if !model
            .path(&models, asset.suffix)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() == asset.bytes)
        {
            missing_bytes += asset.bytes;
            needs_archive |= model.archive.as_ref().is_some_and(|archive| {
                archive
                    .members
                    .iter()
                    .any(|(_, suffix)| *suffix == asset.suffix)
            });
        }
    }
    if needs_archive
        && !package
            .join("weights.tar")
            .metadata()
            .is_ok_and(|m| m.len() == archive_bytes)
    {
        missing_bytes += archive_bytes;
    }
    if model.needs_onnx_runtime()
        && !stt_packages::runtime_directory(&models)
            .join(stt_packages::runtime_library_name())
            .is_file()
    {
        // Space for the pinned wheel plus its native library on supported platforms.
        missing_bytes += 64 * disk_space::MIB;
    }
    if missing_bytes > 0 {
        disk_space::ensure(&models, missing_bytes)?;
    }
    if model.needs_onnx_runtime() {
        ensure_onnx(&client, &models, model).await?;
    }
    if let Some(archive) = model.archive.as_ref() {
        ensure_model_archive(app, &client, &models, model, archive, total).await?;
    }
    let mut downloaded = archive_bytes;
    for asset in direct_assets {
        let path = model.path(&models, asset.suffix);
        let url = model.asset_url(asset);
        download(
            &client,
            model,
            (&url, asset.sha256, asset.bytes),
            &path,
            |bytes| {
                emit_download_progress(
                    app,
                    model_download_progress(
                        model.id,
                        "downloading",
                        downloaded + bytes,
                        Some(total),
                    ),
                );
            },
        )
        .await?;
        downloaded += asset.bytes;
    }
    cancelled(model)?;

    emit_model_download_progress_message(
        app,
        model.id,
        "preparing",
        downloaded,
        Some(total),
        "Проверяем запуск модели.",
    );
    let base = super::ensure_runtime(app, &client, models_url, custom_dir).await?;
    verify_model(&base, model).await?;
    cancelled(model)?;
    let pending = ready.with_extension("download");
    tokio::fs::write(&pending, model.id)
        .await
        .map_err(io_error)?;
    tokio::fs::rename(pending, ready).await.map_err(io_error)?;
    logger::log_info(
        "LOCAL_STT",
        &format!("Package readiness verified: model={}", model.id),
    );
    emit_download_progress(
        app,
        model_download_progress(model.id, "downloaded", downloaded, Some(total)),
    );
    Ok(base)
}

pub(crate) async fn verify_model(base: &str, model: &SttPackage) -> Result<(), String> {
    let response = super::local_runtime_http_client()
        .post(format!("{base}/v1/models/verify"))
        .timeout(Duration::from_secs(90))
        .json(&serde_json::json!({ "model": model.id }))
        .send()
        .await
        .map_err(io_error)?;
    let status = response.status();
    let payload: serde_json::Value = response.json().await.map_err(io_error)?;
    if !status.is_success() || payload["ready"] != true || payload["model"] != model.id {
        let detail = payload["error"]["message"]
            .as_str()
            .unwrap_or("движок не подтвердил готовность");
        return Err(format!(
            "Не удалось запустить модель «{}»: {detail}",
            model.id
        ));
    }
    Ok(())
}

pub(super) fn delete(models: &Path, model: &SttPackage) -> Result<(), String> {
    if let Ok(_guard) = INSTALL_LOCK.try_lock() {
        let archive = model
            .archive
            .as_ref()
            .map(|_| models.join(model.prefix).join("weights.tar"));
        let assets = model
            .assets
            .iter()
            .map(|asset| model.path(models, asset.suffix));
        for path in std::iter::once(model.ready_marker(models))
            .chain(assets)
            .chain(archive)
        {
            match fs::remove_file(path) {
                Ok(()) => (),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                Err(error) => return Err(io_error(error)),
            }
        }
        return Ok(());
    }
    Err("Дождитесь окончания установки модели.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stt_packages::{TINYASR_ASR, TINYASR_ID};

    #[tokio::test]
    async fn tinyasr_cancellation_and_removal_leave_other_packages_intact() {
        let root = tempfile::tempdir().unwrap();
        let models = root.path();
        let package = stt_packages::find(TINYASR_ID).unwrap();
        let other = stt_packages::find(stt_packages::V4_STREAMING_ID).unwrap();
        fs::create_dir(models.join(other.prefix)).unwrap();
        fs::write(other.ready_marker(models), other.id).unwrap();
        fs::create_dir(models.join(package.prefix)).unwrap();
        let path = package.path(models, TINYASR_ASR);

        download_cancel::request_cancel(package.id);
        let result = download(&reqwest::Client::new(), package, ("", "", 1), &path, |_| {}).await;
        download_cancel::clear(package.id);
        assert_eq!(result.unwrap_err(), download_cancel::CANCELLED_MESSAGE);
        assert!(!path.exists());

        for asset in package.assets {
            fs::write(package.path(models, asset.suffix), b"test").unwrap();
        }
        fs::write(package.ready_marker(models), package.id).unwrap();
        delete(models, package).unwrap();
        assert!(!package.ready_marker(models).exists());
        assert!(package
            .assets
            .iter()
            .all(|a| !package.path(models, a.suffix).exists()));
        assert_eq!(
            fs::read_to_string(other.ready_marker(models)).unwrap(),
            other.id
        );
    }
}
