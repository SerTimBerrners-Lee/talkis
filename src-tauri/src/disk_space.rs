use std::io;
use std::path::Path;

pub const MIB: u64 = 1024 * 1024;
// Keep small writes (settings, history, system files) possible during a transfer.
const RESERVE: u64 = 64 * MIB;
const CHECK_INTERVAL: u64 = 4 * MIB;

fn check(available: u64, bytes: u64, path: &Path) -> Result<(), String> {
    let needed = bytes.saturating_add(RESERVE);
    if available >= needed {
        return Ok(());
    }
    Err(format!(
        "Недостаточно места в папке «{}». Требуется {} МиБ с учётом запаса, доступно {} МиБ. Освободите ещё {} МиБ и повторите попытку.",
        path.display(), needed.div_ceil(MIB), available / MIB, (needed - available).div_ceil(MIB)
    ))
}

pub fn ensure(path: &Path, bytes: u64) -> Result<(), String> {
    // New model folders may not exist yet. Query their closest existing parent.
    for parent in path.ancestors() {
        match fs2::available_space(parent) {
            Ok(available) => return check(available, bytes, path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(format!(
                    "Не удалось проверить свободное место в папке «{}»: {error}",
                    path.display()
                ))
            }
        }
    }
    Err(format!(
        "Не удалось найти диск для папки «{}».",
        path.display()
    ))
}

pub fn is_full(error: &io::Error) -> bool {
    #[cfg(windows)]
    if matches!(error.raw_os_error(), Some(39 | 112 | 1295)) {
        return true;
    }
    matches!(
        error.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    )
}

pub fn write_error(error: io::Error) -> String {
    if is_full(&error) {
        "Недостаточно места на диске. Освободите место и повторите попытку.".into()
    } else {
        error.to_string()
    }
}

pub struct TransferSpace<'a> {
    directory: &'a Path,
    total: Option<u64>,
    checked_until: u64,
}

impl<'a> TransferSpace<'a> {
    pub fn new(directory: &'a Path, total: Option<u64>) -> Result<Self, String> {
        ensure(directory, total.unwrap_or(0))?;
        Ok(Self {
            directory,
            total,
            checked_until: 0,
        })
    }

    pub fn copy(
        &mut self,
        reader: &mut impl io::Read,
        writer: &mut impl io::Write,
    ) -> Result<u64, String> {
        let mut buffer = [0; 64 * 1024];
        let mut written = 0;
        loop {
            let count = reader.read(&mut buffer).map_err(|e| e.to_string())?;
            if count == 0 {
                return Ok(written);
            }
            self.before_write(written, count)?;
            writer.write_all(&buffer[..count]).map_err(write_error)?;
            written += count as u64;
        }
    }

    pub fn before_write(&mut self, written: u64, chunk: usize) -> Result<(), String> {
        let end = written.saturating_add(chunk as u64);
        if end > self.checked_until {
            let window = (chunk as u64).max(CHECK_INTERVAL);
            let remaining = self
                .total
                .map_or(window, |total| total.saturating_sub(written));
            ensure(self.directory, remaining.max(chunk as u64))?;
            self.checked_until = written.saturating_add(window);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_for_reserve_and_rounds_the_shortfall_up() {
        let dir = Path::new("models");
        assert!(check(RESERVE + MIB, MIB, dir).is_ok());
        let error = check(RESERVE + MIB - 1, MIB, dir).unwrap_err();
        assert!(error.contains("ещё 1 МиБ"));
        assert!(error.contains("models"));
        assert!(check(0, 0, dir).is_err());
    }
}
