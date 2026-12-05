//! CSV / Anki export files (port of `src/api/files.ts` + the `EXPORT_*` constants of
//! `src/api/client.ts`).
//!
//! The export is downloaded (by the `api` module) into `<data_dir>/cache/exports/<file name>`,
//! replacing an older export of the same kind, and the UI hands the file to the share sheet with
//! the MIME type / UTI from [`ExportFile`].

use std::future::Future;
use std::path::{Path, PathBuf};

use crate::CoreError;

use super::fsutil;

/// Directory name of the exports below `<data_dir>/cache`.
pub const EXPORTS_DIR: &str = "exports";

/// Export format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum ExportKind {
    /// `GET /export/csv`: UTF-8 CSV (with BOM) of my words.
    Csv,
    /// `GET /export/anki`: Anki `.apkg` deck.
    Anki,
}

impl ExportKind {
    /// API path relative to the API base.
    pub fn api_path(self) -> &'static str {
        match self {
            ExportKind::Csv => "/export/csv",
            ExportKind::Anki => "/export/anki",
        }
    }

    /// File name of the saved export.
    pub fn file_name(self) -> &'static str {
        match self {
            ExportKind::Csv => "kotoba-words.csv",
            ExportKind::Anki => "kotoba.apkg",
        }
    }

    /// MIME type for the Android share sheet.
    pub fn mime_type(self) -> &'static str {
        match self {
            ExportKind::Csv => "text/csv",
            ExportKind::Anki => "application/octet-stream",
        }
    }

    /// iOS Uniform Type Identifier for the share sheet.
    pub fn uti(self) -> &'static str {
        match self {
            ExportKind::Csv => "public.comma-separated-values-text",
            ExportKind::Anki => "public.data",
        }
    }
}

/// A saved export ready for the share sheet.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ExportFile {
    /// Absolute path of the file.
    pub path: String,
    pub file_name: String,
    pub mime_type: String,
    pub uti: String,
    /// File size in bytes.
    pub size: u64,
}

/// `<data_dir>/cache/exports`.
pub fn exports_dir(data_dir: impl AsRef<Path>) -> PathBuf {
    data_dir.as_ref().join(super::CACHE_DIR).join(EXPORTS_DIR)
}

/// `<data_dir>/cache/exports/<file name of kind>`.
pub fn export_file_path(data_dir: impl AsRef<Path>, kind: ExportKind) -> PathBuf {
    exports_dir(data_dir).join(kind.file_name())
}

/// Saves downloaded export bytes (replacing an older export of the same kind).
pub async fn save_export(data_dir: impl AsRef<Path>, kind: ExportKind, bytes: &[u8]) -> Result<ExportFile, CoreError> {
    let path = export_file_path(data_dir, kind);
    fsutil::write_atomic(&path, bytes).await?;
    Ok(ExportFile {
        path: path.to_string_lossy().into_owned(),
        file_name: kind.file_name().to_string(),
        mime_type: kind.mime_type().to_string(),
        uti: kind.uti().to_string(),
        size: bytes.len() as u64,
    })
}

/// Downloads an export with `fetch` (always fresh: exports are never served from the cache) and
/// saves it with [`save_export`].
pub async fn download_export<F, Fut>(data_dir: impl AsRef<Path>, kind: ExportKind, fetch: F) -> Result<ExportFile, CoreError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<Vec<u8>, CoreError>>,
{
    let bytes = fetch().await?;
    save_export(data_dir, kind, &bytes).await
}

/// Deletes all saved exports.
pub fn clear_exports(data_dir: impl AsRef<Path>) -> Result<(), CoreError> {
    fsutil::remove_dir(&exports_dir(data_dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        assert_eq!(ExportKind::Csv.api_path(), "/export/csv");
        assert_eq!(ExportKind::Anki.api_path(), "/export/anki");
        assert_eq!(ExportKind::Csv.file_name(), "kotoba-words.csv");
        assert_eq!(ExportKind::Anki.file_name(), "kotoba.apkg");
        assert_eq!(ExportKind::Csv.mime_type(), "text/csv");
        assert_eq!(ExportKind::Anki.mime_type(), "application/octet-stream");
        assert_eq!(ExportKind::Csv.uti(), "public.comma-separated-values-text");
        assert_eq!(ExportKind::Anki.uti(), "public.data");
        assert_eq!(
            export_file_path("d", ExportKind::Anki),
            Path::new("d").join("cache").join("exports").join("kotoba.apkg")
        );
    }
}
