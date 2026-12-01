use std::{fs, io, path::Path};

pub fn replace(path: &Path, write: impl FnOnce(&mut fs::File) -> io::Result<()>) -> io::Result<()> {
    let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(directory)?;
    let mut pending = tempfile::NamedTempFile::new_in(directory)?;
    write(pending.as_file_mut())?;
    pending.as_file().sync_all()?;
    pending.persist(path)?;
    Ok(())
}
