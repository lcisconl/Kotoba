//! Reading tab, import and the source reader: sources list, text / URL / image analysis, the
//! reader document, the token sheet (dictionary lookup, add word), the grammar sheet and the
//! sentence panel (Expo `app/(tabs)/index.tsx`, `app/import/*`, `app/source/[id].tsx`,
//! `features/reading/TokenSheet.tsx`, `features/grammar/GrammarSheet.tsx`, `SentencePanel.tsx`).

use std::sync::Arc;

use crate::api::{ImageUpload, PollOptions};
use crate::error::CoreError;
use crate::media::{PreparedImage, source_image_path};
use crate::model::limits::{AI_GLOSS_POLL_INTERVAL_MS, JOB_POLL_INTERVAL_MS};
use crate::model::{
    AddGrammar, AddWord, Analysis, AnalyzeImageAccepted, AnalyzeImageFields, AnalyzeTextRequest, GrammarDetail, Job,
    LookupQuery, LookupResult, OcrMode, PagedSourceSummary, PosCategory, SentenceExplanation, SourcesQuery,
    UserGrammar, UserGrammarPatch, Word, WordPatch, WordStatus,
};
use crate::reader::Reader;
use crate::text::to_hiragana;

use super::KotobaCore;

/// How often the UI re-requests data that the server is still generating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct PollIntervals {
    /// `get_job` while queued / running.
    pub job_ms: u64,
    /// Dictionary lookups while `ai_gloss_pending`.
    pub ai_gloss_ms: u64,
    /// `explain_sentence` while pending.
    pub explain_ms: u64,
    /// `grammar_detail` while the Chinese translation is pending.
    pub grammar_zh_ms: u64,
    /// Word detail while a meaning / translation is pending.
    pub word_detail_ms: u64,
}

/// Lemma and reading the token sheet looks up and adds (Expo TokenSheet).
fn token_lemma_reading(token: &crate::model::AnalyzedToken) -> (String, String) {
    let lemma = token.lemma.clone().filter(|l| !l.is_empty()).unwrap_or_else(|| token.text.clone());
    let reading = token.reading.clone().unwrap_or_else(|| to_hiragana(&token.text));
    (lemma, reading)
}

#[uniffi::export(async_runtime = "tokio")]
impl KotobaCore {
    pub fn poll_intervals(&self) -> PollIntervals {
        PollIntervals {
            job_ms: JOB_POLL_INTERVAL_MS,
            ai_gloss_ms: AI_GLOSS_POLL_INTERVAL_MS,
            explain_ms: crate::api::EXPLAIN_POLL_INTERVAL_MS,
            grammar_zh_ms: crate::api::GRAMMAR_ZH_POLL_INTERVAL_MS,
            word_detail_ms: AI_GLOSS_POLL_INTERVAL_MS,
        }
    }

    // ---- reading tab ---------------------------------------------------------------------------

    /// My sources, newest first by default (cursor paging).
    pub async fn list_sources(&self, query: SourcesQuery) -> Result<PagedSourceSummary, CoreError> {
        self.api.list_sources(&query).await
    }

    /// Deletes a source (its words stay) and its cached image.
    pub async fn delete_source(&self, id: i64) -> Result<(), CoreError> {
        self.api.delete_source(id).await?;
        let _ = self.source_images().await.remove(id);
        self.library_changed(false);
        Ok(())
    }

    // ---- import --------------------------------------------------------------------------------

    /// Analyzes pasted text (saved as a source unless `save == false`).
    pub async fn analyze_text(&self, request: AnalyzeTextRequest) -> Result<Analysis, CoreError> {
        let analysis = self.api.analyze_text(&request).await?;
        self.hub.emit(crate::events::CoreEvent::LibraryChanged);
        Ok(analysis)
    }

    /// Fetches and analyzes a web page.
    pub async fn analyze_url(&self, url: String) -> Result<Analysis, CoreError> {
        let analysis = self.api.analyze_url(&url).await?;
        self.hub.emit(crate::events::CoreEvent::LibraryChanged);
        Ok(analysis)
    }

    /// Prepares a picked / captured photo for OCR: EXIF orientation applied, at most 3000 px,
    /// JPEG 0.9 when it has to be re-encoded (Expo `app/import/image.tsx`).
    pub async fn prepare_image(&self, bytes: Vec<u8>, file_name: Option<String>) -> Result<PreparedImage, CoreError> {
        crate::media::upload::prepare_for_upload_async(bytes, file_name).await
    }

    /// Rotates a prepared image by a multiple of 90° (the rotate button of the preview).
    pub async fn rotate_image(&self, bytes: Vec<u8>, degrees: i32) -> Result<PreparedImage, CoreError> {
        crate::media::upload::rotate_for_upload_async(bytes, degrees).await
    }

    /// Crops a picked image to a rectangle in displayed pixels (the crop step after picking or
    /// taking a photo, Expo `allowsEditing`); re-encoded as JPEG like [`KotobaCore::rotate_image`].
    pub async fn crop_image(&self, bytes: Vec<u8>, x: u32, y: u32, width: u32, height: u32) -> Result<PreparedImage, CoreError> {
        crate::media::upload::crop_for_upload_async(bytes, x, y, width, height).await
    }

    /// Uploads a prepared image for OCR; follow the returned job with [`KotobaCore::get_job`] /
    /// [`KotobaCore::wait_job`], then open `source_id`.
    pub async fn analyze_image(
        &self,
        image: PreparedImage,
        mode: OcrMode,
        title: Option<String>,
    ) -> Result<AnalyzeImageAccepted, CoreError> {
        let upload = ImageUpload { bytes: image.bytes, mime_type: Some(image.mime_type), file_name: Some(image.file_name) };
        self.api.analyze_image(upload, &AnalyzeImageFields { mode, title }).await
    }

    /// `GET /jobs/{id}` (status and progress of an OCR job).
    pub async fn get_job(&self, id: i64) -> Result<Job, CoreError> {
        self.api.get_job(id).await
    }

    /// Polls the job every 1.5 s until it is done or failed (cancel by cancelling the call).
    pub async fn wait_job(&self, id: i64) -> Result<Job, CoreError> {
        let job = self.api.poll_job(id, &PollOptions::default()).await?;
        let job = job.ok_or_else(|| CoreError::Internal { reason: "job polling cancelled".into() })?;
        if job.status == crate::model::JobStatus::Done {
            self.hub.emit(crate::events::CoreEvent::LibraryChanged);
        }
        Ok(job)
    }

    // ---- source reader -------------------------------------------------------------------------

    /// Loads a saved source and returns its reader (document, sheets, panel data).
    pub async fn open_source(&self, id: i64) -> Result<Arc<Reader>, CoreError> {
        let api = self.api.clone();
        super::offload(async move { Ok(Reader::new(api.get_source(id).await?)) }).await?
    }

    /// A reader over an analysis already in hand (right after `analyze_text`).
    pub fn reader_for(&self, analysis: Analysis) -> Arc<Reader> {
        Reader::new(analysis)
    }

    /// Local path of an image source's picture (downloaded once, then cached for this server and
    /// account).
    pub async fn source_image(&self, source_id: i64) -> Result<String, CoreError> {
        let api = self.api.clone();
        let path = self
            .source_images()
            .await
            .get_or_fetch(source_id, move || async move {
                Ok(api.get_bytes(&source_image_path(source_id), Vec::new()).await?.bytes)
            })
            .await?;
        Ok(path.to_string_lossy().into_owned())
    }

    // ---- token sheet ---------------------------------------------------------------------------

    /// Dictionary lookup for a tapped token. Call again every `ai_gloss_ms` while
    /// `ai_gloss_pending`; `generate = true` asks the server to write an AI gloss.
    pub async fn lookup_token(
        &self,
        reader: Arc<Reader>,
        sentence_index: u32,
        token_key: String,
        generate: bool,
    ) -> Result<LookupResult, CoreError> {
        let token = reader.token(sentence_index, token_key)?;
        let (lemma, reading) = token_lemma_reading(&token);
        self.api.lookup(&LookupQuery { lemma, reading: Some(reading), generate }).await
    }

    /// Dictionary lookup by lemma / reading (level lists, search).
    pub async fn lookup(&self, query: LookupQuery) -> Result<LookupResult, CoreError> {
        self.api.lookup(&query).await
    }

    /// Adds the tapped token's word with the sentence as its first example, then applies
    /// `status` (`Known` / `Ignored`; `Learning` and `New` keep the server's default).
    /// `jmdict_id` is the first lookup entry's id when the token has none.
    pub async fn add_token_word(
        &self,
        reader: Arc<Reader>,
        sentence_index: u32,
        token_key: String,
        status: WordStatus,
        jmdict_id: Option<i64>,
    ) -> Result<Word, CoreError> {
        let token = reader.token(sentence_index, token_key.clone())?;
        let (lemma, reading) = token_lemma_reading(&token);
        let sentence = reader.word_example(sentence_index, token_key, None)?;
        let body = AddWord {
            lemma,
            reading,
            pos: token.pos.unwrap_or(PosCategory::Other),
            verb_class: token.verb_class,
            suru: Some(token.suru),
            jmdict_id: token.jmdict_id.or(jmdict_id),
            sentence: Some(sentence),
            tags: None,
            card_types: None,
        };
        self.add_word_with_status(body, status).await
    }

    /// Changes a library word's status (token sheet / word detail buttons).
    pub async fn set_word_status(&self, word_id: i64, status: WordStatus) -> Result<Word, CoreError> {
        self.update_word(word_id, WordPatch { status: Some(status), ..Default::default() }).await
    }

    // ---- grammar sheet & sentence panel --------------------------------------------------------

    /// Grammar point detail with my library row, my sentences and cards. Call again every
    /// `grammar_zh_ms` while `point.zh_pending`.
    pub async fn grammar_detail(&self, grammar_id: i64) -> Result<GrammarDetail, CoreError> {
        self.api.get_grammar(grammar_id).await
    }

    /// Adds a grammar point from the reader with the sentence (and the hit's spans) as my first
    /// example, then applies `status` when it is not `Learning`.
    pub async fn add_reader_grammar(
        &self,
        reader: Arc<Reader>,
        sentence_index: u32,
        grammar_id: i64,
        status: WordStatus,
    ) -> Result<UserGrammar, CoreError> {
        let sentence = reader.grammar_sentence(sentence_index, grammar_id, None)?;
        let body = AddGrammar { sentence: Some(sentence), card_types: None };
        self.add_grammar_with_status(grammar_id, body, status).await
    }

    /// Changes a library grammar row's status.
    pub async fn set_grammar_status(&self, user_grammar_id: i64, status: WordStatus) -> Result<UserGrammar, CoreError> {
        self.update_user_grammar(user_grammar_id, UserGrammarPatch { status: Some(status), note: None }).await
    }

    /// AI explanation of a sentence ("这句话的语法"). Call again every `explain_ms` while
    /// `status == Pending`.
    pub async fn explain_sentence(&self, text: String) -> Result<SentenceExplanation, CoreError> {
        self.api.explain_sentence(&text).await
    }
}

impl KotobaCore {
    /// The image cache of the signed-in account: the owner of the local data
    /// (`"<serverUrl>|<userId>"`, set at login) when it belongs to the current server, else the
    /// current server alone.
    pub(crate) async fn source_images(&self) -> crate::media::ImageCache {
        let server = self.api.base_url().unwrap_or_default();
        let owner = self
            .store
            .get_pref(crate::session::pref_keys::LOCAL_DATA_OWNER.into())
            .await
            .ok()
            .flatten()
            .filter(|o| o.strip_prefix(server.as_str()).is_some_and(|rest| rest.starts_with('|')))
            .unwrap_or(server);
        self.images.scoped(&owner)
    }

    /// `POST /words`, cache, background sync, then the optional status change (Expo `addWord`,
    /// which already invalidates and syncs, + the token sheet's status follow-up). When only the
    /// follow-up fails, the add has still been announced and synced; its error is returned.
    pub(crate) async fn add_word_with_status(&self, body: AddWord, status: WordStatus) -> Result<Word, CoreError> {
        let word = self.api.add_word(&body).await?;
        let _ = self.store.upsert_words(vec![word.clone()]).await;
        self.library_changed(true);
        if matches!(status, WordStatus::Known | WordStatus::Ignored) && word.status != status {
            let updated = self.api.update_word(word.id, &WordPatch { status: Some(status), ..Default::default() }).await?;
            let _ = self.store.upsert_words(vec![updated.clone()]).await;
            self.library_changed(true);
            return Ok(updated);
        }
        Ok(word)
    }

    /// `POST /grammar/{id}/add`, cache, optional status change, background sync.
    pub(crate) async fn add_grammar_with_status(
        &self,
        grammar_id: i64,
        body: AddGrammar,
        status: WordStatus,
    ) -> Result<UserGrammar, CoreError> {
        let row = self.api.add_grammar(grammar_id, &body).await?;
        let _ = self.store.upsert_user_grammar(vec![row.clone()]).await;
        self.library_changed(true);
        if matches!(status, WordStatus::Known | WordStatus::Ignored) && row.status != status {
            let updated =
                self.api.update_user_grammar(row.id, &UserGrammarPatch { status: Some(status), note: None }).await?;
            let _ = self.store.upsert_user_grammar(vec![updated.clone()]).await;
            self.library_changed(true);
            return Ok(updated);
        }
        Ok(row)
    }
}
