use crate::disk_space::{self, write_error, TransferSpace};
use std::path::Path;

pub fn download(url: &str, target: &Path) -> Result<(), (u16, String)> {
    let directory = target
        .parent()
        .ok_or((500, "Не найдена папка модели.".into()))?;
    disk_space::ensure(directory, 0).map_err(|e| (507, e))?;
    let mut response = reqwest::blocking::get(url)
        .and_then(|r| r.error_for_status())
        .map_err(|e| (502, format!("Не удалось скачать модель: {e}")))?;
    let total = response.content_length();
    let mut space = TransferSpace::new(directory, total).map_err(|e| (507, e))?;
    let disk_error = |e| (500, write_error(e));
    let mut pending = tempfile::NamedTempFile::new_in(directory).map_err(disk_error)?;
    let written = space
        .copy(&mut response, &mut pending)
        .map_err(|e| (500, e))?;
    if written == 0 || total.is_some_and(|expected| expected != written) {
        return Err((
            502,
            "Модель скачана не полностью. Повторите попытку.".into(),
        ));
    }
    pending.as_file().sync_all().map_err(disk_error)?;
    pending.persist(target).map_err(|e| disk_error(e.error))?;
    Ok(())
}
