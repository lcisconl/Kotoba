//! Small filesystem helpers shared by the caches (atomic writes, directory size, clearing).

use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};

use crate::CoreError;

/// Maps an I/O error to [`CoreError::Storage`] with some context.
pub(crate) fn storage_err(what: &str, path: &Path, e: io::Error) -> CoreError {
    CoreError::Storage { reason: format!("{what} {}: {e}", path.display()) }
}

/// Writes `bytes` to `path` atomically: creates the parent directory, writes a uniquely named
/// temporary file next to it and renames it over `path` (replacing an existing file).
pub(crate) async fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let parent = path.parent().ok_or_else(|| CoreError::Internal {
        reason: format!("no parent directory for {}", path.display()),
    })?;
    tokio::fs::create_dir_all(parent).await.map_err(|e| storage_err("create dir", parent, e))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = parent.join(format!("{name}.{}.part", uuid::Uuid::new_v4().simple()));
    if let Err(e) = tokio::fs::write(&tmp, bytes).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(storage_err("write", &tmp, e));
    }
    if let Err(e) = tokio::fs::rename(&tmp, path).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(storage_err("rename to", path, e));
    }
    Ok(())
}

/// Returns `path` when it holds a file larger than `min_len` bytes.
pub(crate) fn existing_file(path: PathBuf, min_len: u64) -> Option<PathBuf> {
    match std::fs::metadata(&path) {
        Ok(m) if m.is_file() && m.len() > min_len => Some(path),
        _ => None,
    }
}

/// Returns the cached file at `path` (if larger than `min_len`), otherwise fetches the bytes,
/// stores them atomically and returns `path`.
pub(crate) async fn get_or_fetch<F, Fut>(path: PathBuf, min_len: u64, fetch: F) -> Result<PathBuf, CoreError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<Vec<u8>, CoreError>>,
{
    if let Some(p) = existing_file(path.clone(), min_len) {
        return Ok(p);
    }
    let bytes = fetch().await?;
    write_atomic(&path, &bytes).await?;
    Ok(path)
}

/// Total size in bytes of all files below `dir` (0 when it does not exist).
pub(crate) fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(m) if m.is_dir() => dir_size(&entry.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Deletes `dir` and everything in it; a missing directory is not an error.
pub(crate) fn remove_dir(dir: &Path) -> Result<(), CoreError> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(storage_err("delete", dir, e)),
    }
}

/// Deletes a file; a missing file is not an error.
pub(crate) fn remove_file(path: &Path) -> Result<(), CoreError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(storage_err("delete", path, e)),
    }
}
