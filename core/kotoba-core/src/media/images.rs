//! Disk cache of authenticated source images (`GET /sources/{id}/image`).
//!
//! The Expo app let expo-image fetch the image with an `Authorization` header (and cache it in
//! its own HTTP cache). Native image loaders cannot add the bearer token easily, so the core
//! downloads the bytes (via the `api` module) and keeps them in
//! `<data_dir>/cache/images/<owner>/<sourceId>`, where `<owner>` is a hash of
//! `"<serverUrl>|<userId>"` (see [`ImageCache::scoped`]): source ids are per-server sequences, so
//! a file must never be served to another server or account. The UI loads the returned local
//! file. A source image never changes, so a cached file is valid until the source is deleted or
//! the cache cleared.

use std::future::Future;
use std::path::{Path, PathBuf};

use crate::CoreError;

use super::fsutil;

/// Directory name of the image cache below `<data_dir>/cache`.
pub const IMAGES_DIR: &str = "images";

/// API path of a source's (auth-required) image, relative to the API base.
pub fn source_image_path(source_id: i64) -> String {
    format!("/sources/{source_id}/image")
}

/// Disk cache of source images in `<data_dir>/cache/images`.
#[derive(Debug, Clone)]
pub struct ImageCache {
    dir: PathBuf,
}

impl ImageCache {
    /// Cache rooted in `<data_dir>/cache/images` (created lazily on the first write).
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self { dir: data_dir.as_ref().join(super::CACHE_DIR).join(IMAGES_DIR) }
    }

    /// The cache of one owner (`"<serverUrl>|<userId>"`) in its own subdirectory, so the same
    /// source id of another server or account never hits this owner's files. `size` and `clear`
    /// of a scoped cache cover only that owner.
    pub fn scoped(&self, owner: &str) -> ImageCache {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(owner.as_bytes());
        let name: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
        ImageCache { dir: self.dir.join(name) }
    }

    /// The cache directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Path of the file for `source_id` (whether or not it exists).
    pub fn file_path(&self, source_id: i64) -> PathBuf {
        self.dir.join(source_id.to_string())
    }

    /// Path of the cached (non-empty) image of `source_id`, if present.
    pub fn cached_path(&self, source_id: i64) -> Option<PathBuf> {
        fsutil::existing_file(self.file_path(source_id), 0)
    }

    /// True when the image of `source_id` is available offline.
    pub fn is_cached(&self, source_id: i64) -> bool {
        self.cached_path(source_id).is_some()
    }

    /// Bytes of the cached image, if present.
    pub async fn read(&self, source_id: i64) -> Result<Option<Vec<u8>>, CoreError> {
        let Some(path) = self.cached_path(source_id) else { return Ok(None) };
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(fsutil::storage_err("read", &path, e)),
        }
    }

    /// Stores downloaded image bytes and returns the file path. Empty bytes are rejected.
    pub async fn store(&self, source_id: i64, bytes: &[u8]) -> Result<PathBuf, CoreError> {
        if bytes.is_empty() {
            return Err(CoreError::Internal { reason: format!("empty image for source {source_id}") });
        }
        let path = self.file_path(source_id);
        fsutil::write_atomic(&path, bytes).await?;
        Ok(path)
    }

    /// Returns the local file of `source_id`'s image, downloading it with `fetch` if needed.
    pub async fn get_or_fetch<F, Fut>(&self, source_id: i64, fetch: F) -> Result<PathBuf, CoreError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Vec<u8>, CoreError>>,
    {
        if let Some(p) = self.cached_path(source_id) {
            return Ok(p);
        }
        let bytes = fetch().await?;
        self.store(source_id, &bytes).await
    }

    /// Removes the cached image of one source (call after deleting the source).
    pub fn remove(&self, source_id: i64) -> Result<(), CoreError> {
        fsutil::remove_file(&self.file_path(source_id))
    }

    /// Size of the cache in bytes.
    pub fn size(&self) -> u64 {
        fsutil::dir_size(&self.dir)
    }

    /// Deletes all cached images.
    pub fn clear(&self) -> Result<(), CoreError> {
        fsutil::remove_dir(&self.dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        assert_eq!(source_image_path(42), "/sources/42/image");
        let c = ImageCache::new("data");
        assert_eq!(c.file_path(42), Path::new("data").join("cache").join("images").join("42"));
        let a = c.scoped("http://a:8080|1");
        assert_eq!(a.dir().parent(), Some(c.dir()));
        assert_eq!(a.dir(), c.scoped("http://a:8080|1").dir());
        assert_ne!(a.dir(), c.scoped("http://a:8080|2").dir());
        assert_ne!(a.dir(), c.scoped("http://b:8080|1").dir());
    }
}
