use super::error::context;
use std::error::Error;
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);

pub(super) fn directory(path: &Path) -> Result<(), Box<dyn Error>> {
    directory_inner(path).map_err(|e| {
        context(
            e,
            format!("create or inspect directory: {}", path.display()),
        )
    })
}

fn directory_inner(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => Ok(()),
        Ok(_) => Err(io::Error::other("expected directory, not symlink")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => fs::create_dir(path),
        Err(e) => Err(e),
    }
}

pub(super) fn read(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, Box<dyn Error>> {
    read_inner(path, limit).map_err(|e| context(e, format!("read file: {}", path.display())))
}

fn read_inner(path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err(io::Error::other("expected regular file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other("file exceeds size limit"));
    }
    Ok(Some(bytes))
}

// Single writer; publish complete files, never partially written indexes.
pub(super) fn write(path: &Path, bytes: &[u8], replace: bool) -> Result<(), Box<dyn Error>> {
    write_inner(path, bytes, replace)
        .map_err(|e| context(e, format!("write file: {}", path.display())))
}

fn write_inner(path: &Path, bytes: &[u8], replace: bool) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("missing parent"))?;
    let (temp, mut file) = loop {
        let temp = parent.join(format!(
            ".publish-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if replace {
            fs::rename(&temp, path)?;
        } else {
            fs::hard_link(&temp, path)?;
            fs::remove_file(&temp)?;
        }
        #[cfg(unix)]
        fs::File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
