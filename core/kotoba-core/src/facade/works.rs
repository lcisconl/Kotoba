//! Works: long texts (novels, game scripts) the server splits into chapters and parts. The works
//! list and the table of contents use these; a part opens with [`KotobaCore::open_source`] and its
//! reader's summary carries the [`crate::model::WorkPosition`] for previous / next navigation.

use crate::error::CoreError;
use crate::model::limits::{WORK_FILE_MAX_BYTES, WORK_TEXT_MAX_LENGTH, utf16_len};
use crate::model::{CreateWorkRequest, PagedWorkSummary, WorkDetail};

use super::KotobaCore;

/// `CoreError::InvalidInput` reasons of the works calls (see `known_error_message`).
pub(crate) const EMPTY_TEXT: &str = "empty_text";
pub(crate) const WORK_FILE_TOO_LARGE: &str = "work_file_too_large";
pub(crate) const WORK_TEXT_TOO_LONG: &str = "work_text_too_long";

/// Page size of the works list.
const WORKS_PAGE: i32 = 20;

fn invalid(reason: &str) -> CoreError {
    CoreError::InvalidInput { reason: reason.to_owned() }
}

#[uniffi::export(async_runtime = "tokio")]
impl KotobaCore {
    /// My works, newest first (cursor paging; `None` for the first page).
    pub async fn list_works(&self, cursor: Option<String>) -> Result<PagedWorkSummary, CoreError> {
        self.api.list_works(cursor.as_deref(), Some(WORKS_PAGE)).await
    }

    /// A work and its parts in reading order (the table of contents).
    pub async fn get_work(&self, id: i64) -> Result<WorkDetail, CoreError> {
        self.api.get_work(id).await
    }

    /// Imports a .txt file (UTF-8, UTF-16 with BOM or Shift_JIS, at most 12 MB) as a work. The
    /// title defaults to the file name on the server. Parts are analysed in the background.
    pub async fn import_work_file(
        &self,
        bytes: Vec<u8>,
        file_name: Option<String>,
        title: Option<String>,
    ) -> Result<WorkDetail, CoreError> {
        if bytes.is_empty() {
            return Err(invalid(EMPTY_TEXT));
        }
        if bytes.len() > WORK_FILE_MAX_BYTES {
            return Err(invalid(WORK_FILE_TOO_LARGE));
        }
        let api = self.api.clone();
        let detail = super::offload(async move { api.import_work(bytes, file_name, title).await }).await??;
        self.hub.emit(crate::events::CoreEvent::LibraryChanged);
        Ok(detail)
    }

    /// Imports pasted text (at most 2 000 000 characters) as a work.
    pub async fn import_work_text(&self, text: String, title: Option<String>) -> Result<WorkDetail, CoreError> {
        if text.trim().is_empty() {
            return Err(invalid(EMPTY_TEXT));
        }
        if utf16_len(&text) > WORK_TEXT_MAX_LENGTH {
            return Err(invalid(WORK_TEXT_TOO_LONG));
        }
        let title = title.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
        let api = self.api.clone();
        let detail = super::offload(async move { api.create_work(&CreateWorkRequest { title, text }).await }).await??;
        self.hub.emit(crate::events::CoreEvent::LibraryChanged);
        Ok(detail)
    }

    /// Deletes a work and all its parts (the words saved from them stay).
    pub async fn delete_work(&self, id: i64) -> Result<(), CoreError> {
        self.api.delete_work(id).await?;
        self.hub.emit(crate::events::CoreEvent::LibraryChanged);
        Ok(())
    }
}
