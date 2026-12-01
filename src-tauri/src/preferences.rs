use crate::{atomic_file::replace, disk_space::write_error};
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

static CACHE: Mutex<Option<Map<String, Value>>> = Mutex::new(None);
static LOW_SPACE_REPORTED: AtomicBool = AtomicBool::new(false);

fn store_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("talkis.json"))
}

fn read(path: &Path) -> Result<Map<String, Value>, String> {
    match fs::read(path) {
        Ok(bytes) if bytes.is_empty() => Ok(Map::new()), // Older versions could leave a zero-byte file.
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| format!("Не удалось прочитать настройки Talkis: {e}")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn read_preference(
    app: AppHandle,
    key: String,
    reload: Option<bool>,
) -> Result<Option<Value>, String> {
    let mut cache = CACHE.lock().map_err(|e| e.to_string())?;
    if cache.is_none() || reload == Some(true) {
        *cache = Some(read(&store_path(&app)?)?);
    }
    Ok(cache.as_ref().and_then(|values| values.get(&key)).cloned())
}

#[tauri::command]
pub fn save_preferences(app: AppHandle, changes: Map<String, Value>) -> Result<(), String> {
    let mut cache = CACHE.lock().map_err(|e| e.to_string())?;
    let path = store_path(&app)?;
    let mut data = read(&path)?;
    data.extend(changes);
    let bytes = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
    if let Err(error) = replace(&path, |file| file.write_all(&bytes)) {
        if crate::disk_space::is_full(&error) && !LOW_SPACE_REPORTED.swap(true, Ordering::Relaxed) {
            app.dialog()
                .message("На диске закончилось место. Talkis не смог сохранить изменение настроек. Освободите место и повторите изменение.")
                .title("Настройки Talkis")
                .kind(MessageDialogKind::Warning)
                .show(|_| {});
        }
        return Err(write_error(error));
    }
    *cache = Some(data);
    LOW_SPACE_REPORTED.store(false, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_full_during_save_preserves_last_settings_and_removes_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("talkis.json");
        let original = br#"{"settings":{"widgetVisible":false},"stats":{}}"#;
        fs::write(&path, original).unwrap();
        let result = replace(&path, |file| {
            file.write_all(b"{")?;
            Err(io::ErrorKind::StorageFull.into())
        });
        assert!(write_error(result.unwrap_err()).contains("Недостаточно места"));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
        replace(&path, |file| file.write_all(b"{}")).unwrap();
        assert!(read(&path).unwrap().is_empty());
    }
}
