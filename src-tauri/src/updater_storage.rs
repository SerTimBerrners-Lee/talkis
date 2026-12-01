use crate::disk_space::{self, MIB};
use std::{path::PathBuf, time::Duration};
use tauri::{Manager, ResourceId, Webview};
use tauri_plugin_updater::Update;

static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn check_install_space(package_bytes: u64) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let target = if cfg!(target_os = "linux") {
        std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .unwrap_or(executable)
    } else {
        executable
    };
    let directory = target
        .parent()
        .ok_or("Не найдена папка установки Talkis.")?;
    // Windows stages the installer plus extracted binaries. macOS stages an
    // unpacked bundle. Both locations can share a volume.
    let bytes = if cfg!(target_os = "linux") {
        package_bytes
    } else {
        package_bytes.saturating_mul(5)
    };
    disk_space::ensure(directory, bytes)?;
    if !cfg!(target_os = "linux") {
        disk_space::ensure(&std::env::temp_dir(), bytes)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn install_checked_update(webview: Webview, rid: ResourceId) -> Result<(), String> {
    let _guard = INSTALL_LOCK
        .try_lock()
        .map_err(|_| "Обновление уже устанавливается.")?;
    let resource = webview
        .resources_table()
        .get::<Update>(rid)
        .map_err(|e| e.to_string())?;
    let mut update = (*resource).clone();
    // Older manifests omit size. Check the reserve before even fetching headers.
    check_install_space(0)?;
    let declared = update.raw_json["platforms"]
        .as_object()
        .and_then(|platforms| {
            platforms
                .values()
                .find(|p| p["url"].as_str() == Some(update.download_url.as_str()))
                .and_then(|p| p["size"].as_u64())
        });
    let estimate = match declared {
        Some(bytes) => bytes,
        None => reqwest::Client::new()
            .head(update.download_url.clone())
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .ok()
            .filter(|r| r.status().is_success())
            .and_then(|r| {
                r.headers()
                    .get(reqwest::header::CONTENT_LENGTH)?
                    .to_str()
                    .ok()?
                    .parse()
                    .ok()
            })
            .unwrap_or(32 * MIB),
    };
    check_install_space(estimate)?;

    // The manifest check has a short deadline. For the package, only time out
    // if no bytes arrive, so a slow transfer can still complete.
    update.timeout = None;
    let (progress, mut changes) = tokio::sync::watch::channel((0u64, None));
    let mut received = 0u64;
    let download = update.download(
        |chunk, total| {
            received = received.saturating_add(chunk as u64);
            progress.send_replace((received, total));
        },
        || {},
    );
    tokio::pin!(download);
    let mut next_check = 0;
    let bytes = loop {
        tokio::select! {
            result = &mut download => break result.map_err(|e| format!("Не удалось скачать обновление: {e}. Повторите попытку."))?,
            _ = changes.changed() => {
                let (received, total) = *changes.borrow_and_update();
                if received >= next_check {
                    check_install_space(total.unwrap_or(estimate).max(received))?;
                    next_check = received.saturating_add(4 * MIB);
                }
            },
            _ = tokio::time::sleep(Duration::from_secs(90)) => return Err("Загрузка обновления прервалась. Проверьте соединение и повторите попытку.".into()),
        }
    };
    check_install_space(bytes.len() as u64)?;
    update.install(bytes).map_err(|e| match e {
        tauri_plugin_updater::Error::Io(error) => disk_space::write_error(error),
        other => format!("Не удалось установить обновление: {other}"),
    })
}
