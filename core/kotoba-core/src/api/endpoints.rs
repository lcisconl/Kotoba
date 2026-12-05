//! One typed method per docs/api.md endpoint (port of the Expo client's `src/api/client.ts`).

use super::client::{ApiClient, Binary, Call, MultipartSpec, timeouts};
use crate::CoreError;
use crate::model::limits::{
    ANALYZE_IMAGE_MAX_BYTES, ANALYZE_TEXT_MAX_LENGTH, EXPLAIN_MAX_LENGTH, TTS_TEXT_MAX_LENGTH, WORK_FILE_MAX_BYTES,
    WORK_TEXT_MAX_LENGTH, utf16_len,
};
use crate::model::*;

/// An image for `POST /analyze/image` (already preprocessed by the caller, see `media`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageUpload {
    /// JPEG, PNG or WebP bytes (≤ 15 MB).
    pub bytes: Vec<u8>,
    /// `image/jpeg` | `image/png` | `image/webp`; sniffed from the bytes when `None`.
    pub mime_type: Option<String>,
    /// File name of the multipart part; default `upload.<ext>` like the Expo client.
    pub file_name: Option<String>,
}

/// MIME type of a JPEG / PNG / WebP image from its magic bytes (the server checks the same).
pub fn sniff_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// A word-list export (`/export/csv`, `/export/anki`) with the Expo client's file names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    Csv,
    Anki,
}

impl ExportFormat {
    /// API path.
    pub fn path(self) -> &'static str {
        match self {
            ExportFormat::Csv => "/export/csv",
            ExportFormat::Anki => "/export/anki",
        }
    }

    /// File name to save / share the export as (Expo `EXPORT_FILE_NAMES`).
    pub fn file_name(self) -> &'static str {
        match self {
            ExportFormat::Csv => "kotoba-words.csv",
            ExportFormat::Anki => "kotoba.apkg",
        }
    }

    /// MIME type for the share sheet (Expo `EXPORT_MIME_TYPES`).
    pub fn mime_type(self) -> &'static str {
        match self {
            ExportFormat::Csv => "text/csv",
            ExportFormat::Anki => "application/octet-stream",
        }
    }
}

/// Percent-encodes one path segment (RFC 3986 unreserved characters stay as they are).
fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Longest prefix of `s` with at most `max` UTF-16 code units, never splitting a character
/// (JavaScript `slice(0, max)` without producing a lone surrogate).
fn truncate_utf16(s: &str, max: usize) -> &str {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        units += c.len_utf16();
        if units > max {
            return &s[..i];
        }
    }
    s
}

impl ApiClient {
    // =========================================================================================
    // Health
    // =========================================================================================

    /// `GET /health` on the configured server (no auth, 8 s timeout).
    pub async fn health(&self) -> Result<Health, CoreError> {
        self.json(Call::get("/health").no_auth().timeout(timeouts::HEALTH)).await
    }

    /// `GET /health` on an arbitrary server URL (login screen, before the URL is saved).
    /// Uses this client's HTTP stack but not its base URL or tokens.
    pub async fn check_server(&self, server_url: &str) -> Result<Health, CoreError> {
        let probe = ApiClient::with_http_client(
            self.inner_http(),
            Some(server_url),
            &self.time_zone(),
            std::sync::Arc::new(super::tokens::MemoryTokenStore::default()),
        )?;
        probe.health().await
    }

    // =========================================================================================
    // Auth & me
    // =========================================================================================

    /// `POST /auth/register`; stores the tokens on success.
    pub async fn register(
        &self,
        invite_code: &str,
        username: &str,
        password: &str,
        device_name: &str,
    ) -> Result<AuthResult, CoreError> {
        let body = RegisterRequest {
            invite_code: invite_code.to_owned(),
            username: username.to_owned(),
            password: password.to_owned(),
            device_name: device_name.to_owned(),
        };
        let result: AuthResult = self.json(Call::post("/auth/register").no_auth().json(&body)?).await?;
        self.save_auth_result(&result)?;
        Ok(result)
    }

    /// `POST /auth/login`; stores the tokens on success. A wrong password is
    /// `CoreError::Server { status: 401, code: Some("invalid_credentials"), .. }`.
    pub async fn login(&self, username: &str, password: &str, device_name: &str) -> Result<AuthResult, CoreError> {
        let body = LoginRequest {
            username: username.to_owned(),
            password: password.to_owned(),
            device_name: device_name.to_owned(),
        };
        let result: AuthResult = self.json(Call::post("/auth/login").no_auth().json(&body)?).await?;
        self.save_auth_result(&result)?;
        Ok(result)
    }

    /// Clears the local tokens, then revokes the refresh token (`POST /auth/logout`, errors
    /// ignored: offline or already revoked). The tokens are cleared first so that no request or
    /// token refresh can use (or write back) the session while the revoke is in flight; a refresh
    /// that was already running revokes its own rotated token when it finishes.
    pub async fn logout(&self) -> Result<(), CoreError> {
        if let Some(tokens) = self.take_tokens()?
            && !tokens.refresh_token.is_empty()
        {
            self.revoke(&tokens.refresh_token).await;
        }
        Ok(())
    }

    /// `GET /me`.
    pub async fn me(&self) -> Result<User, CoreError> {
        self.json(Call::get("/me")).await
    }

    /// `PATCH /me/settings`.
    pub async fn update_settings(&self, patch: &UserSettingsPatch) -> Result<UserSettings, CoreError> {
        self.json(Call::patch("/me/settings").json(patch)?).await
    }

    /// `POST /me/password` (204).
    pub async fn change_password(&self, old_password: &str, new_password: &str) -> Result<(), CoreError> {
        let body = ChangePasswordRequest { old_password: old_password.to_owned(), new_password: new_password.to_owned() };
        self.unit(Call::post("/me/password").json(&body)?).await
    }

    /// `GET /me/sessions`.
    pub async fn list_sessions(&self) -> Result<Vec<DeviceSession>, CoreError> {
        self.json(Call::get("/me/sessions")).await
    }

    /// `DELETE /me/sessions/{id}` (204).
    pub async fn revoke_session(&self, id: i64) -> Result<(), CoreError> {
        self.unit(Call::delete(format!("/me/sessions/{id}"))).await
    }

    // =========================================================================================
    // Analyze, jobs & sources
    // =========================================================================================

    /// `POST /analyze/text` (text ≤ 50 000 UTF-16 units; `save = Some(false)` analyzes without
    /// creating a source).
    pub async fn analyze_text(&self, body: &AnalyzeTextRequest) -> Result<Analysis, CoreError> {
        if utf16_len(&body.text) > ANALYZE_TEXT_MAX_LENGTH {
            return Err(CoreError::InvalidInput {
                reason: format!("text longer than {ANALYZE_TEXT_MAX_LENGTH} characters"),
            });
        }
        self.json(Call::post("/analyze/text").json(body)?.timeout(timeouts::LONG)).await
    }

    /// `POST /analyze/url`: the server fetches and extracts the article.
    pub async fn analyze_url(&self, url: &str) -> Result<Analysis, CoreError> {
        let body = AnalyzeUrlRequest { url: url.to_owned() };
        self.json(Call::post("/analyze/url").json(&body)?.timeout(timeouts::LONG)).await
    }

    /// `POST /analyze/image` (multipart `file`, `mode`, `title?`) -> 202 `{ jobId, sourceId }`.
    /// Follow up with [`ApiClient::poll_job`].
    pub async fn analyze_image(
        &self,
        image: ImageUpload,
        fields: &AnalyzeImageFields,
    ) -> Result<AnalyzeImageAccepted, CoreError> {
        if image.bytes.is_empty() {
            return Err(CoreError::InvalidInput { reason: "empty image".into() });
        }
        if image.bytes.len() > ANALYZE_IMAGE_MAX_BYTES {
            return Err(CoreError::InvalidInput { reason: "image larger than 15 MB".into() });
        }
        let mime_type = match image.mime_type.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => m.to_ascii_lowercase(),
            None => sniff_image_mime(&image.bytes)
                .ok_or_else(|| CoreError::InvalidInput { reason: "only JPEG, PNG or WebP images are supported".into() })?
                .to_owned(),
        };
        let ext = match mime_type.as_str() {
            "image/png" => "png",
            "image/webp" => "webp",
            _ => "jpg",
        };
        let file_name = image.file_name.filter(|n| !n.is_empty()).unwrap_or_else(|| format!("upload.{ext}"));
        let mut text_fields = vec![("mode", fields.mode.as_str().to_owned())];
        if let Some(title) = fields.title.as_deref().filter(|t| !t.is_empty()) {
            text_fields.push(("title", title.to_owned()));
        }
        let spec = MultipartSpec { file_field: "file", file_name, mime_type, bytes: image.bytes, fields: text_fields };
        self.json(Call::post("/analyze/image").multipart(spec).timeout(timeouts::UPLOAD)).await
    }

    /// `GET /jobs/{id}`.
    pub async fn get_job(&self, id: i64) -> Result<Job, CoreError> {
        self.json(Call::get(format!("/jobs/{id}"))).await
    }

    /// `GET /sources`.
    pub async fn list_sources(&self, query: &SourcesQuery) -> Result<PagedSourceSummary, CoreError> {
        self.json(Call::get("/sources").query(query.query_pairs())).await
    }

    /// `GET /sources/{id}`: the analysis re-computed with my current word statuses.
    pub async fn get_source(&self, id: i64) -> Result<Analysis, CoreError> {
        self.json(Call::get(format!("/sources/{id}"))).await
    }

    /// `GET /sources/{id}/image`: the uploaded image (auth required).
    pub async fn source_image(&self, id: i64) -> Result<Binary, CoreError> {
        self.binary(Call::get(format!("/sources/{id}/image")).timeout(timeouts::LONG)).await
    }

    /// `DELETE /sources/{id}` (204).
    pub async fn delete_source(&self, id: i64) -> Result<(), CoreError> {
        self.unit(Call::delete(format!("/sources/{id}"))).await
    }

    // =========================================================================================
    // Works
    // =========================================================================================

    /// `GET /works` (newest first).
    pub async fn list_works(&self, cursor: Option<&str>, limit: Option<i32>) -> Result<PagedWorkSummary, CoreError> {
        let mut q = Vec::new();
        if let Some(c) = cursor.filter(|c| !c.is_empty()) {
            q.push(("cursor".to_owned(), c.to_owned()));
        }
        if let Some(l) = limit {
            q.push(("limit".to_owned(), l.to_string()));
        }
        self.json(Call::get("/works").query(q)).await
    }

    /// `GET /works/{id}`: the work and its parts in reading order.
    pub async fn get_work(&self, id: i64) -> Result<WorkDetail, CoreError> {
        self.json(Call::get(format!("/works/{id}"))).await
    }

    /// `POST /works` (multipart `file`, `title?`) -> 201 `WorkDetail`. The server splits the text
    /// into chapters and parts and analyses them in the background.
    pub async fn import_work(&self, bytes: Vec<u8>, file_name: Option<String>, title: Option<String>) -> Result<WorkDetail, CoreError> {
        if bytes.is_empty() {
            return Err(CoreError::InvalidInput { reason: "empty file".into() });
        }
        if bytes.len() > WORK_FILE_MAX_BYTES {
            return Err(CoreError::InvalidInput { reason: "file larger than 12 MB".into() });
        }
        let file_name = file_name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "work.txt".into());
        let mut fields = Vec::new();
        if let Some(title) = title.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()) {
            fields.push(("title", title));
        }
        let spec = MultipartSpec { file_field: "file", file_name, mime_type: "text/plain".into(), bytes, fields };
        self.json(Call::post("/works").multipart(spec).timeout(timeouts::UPLOAD)).await
    }

    /// `POST /works` with JSON `{ title?, text }` (pasted text) -> 201 `WorkDetail`.
    pub async fn create_work(&self, body: &CreateWorkRequest) -> Result<WorkDetail, CoreError> {
        if body.text.trim().is_empty() {
            return Err(CoreError::InvalidInput { reason: "empty text".into() });
        }
        if utf16_len(&body.text) > WORK_TEXT_MAX_LENGTH {
            return Err(CoreError::InvalidInput { reason: format!("text longer than {WORK_TEXT_MAX_LENGTH} characters") });
        }
        self.json(Call::post("/works").json(body)?.timeout(timeouts::UPLOAD)).await
    }

    /// `DELETE /works/{id}` (204; deletes its parts).
    pub async fn delete_work(&self, id: i64) -> Result<(), CoreError> {
        self.unit(Call::delete(format!("/works/{id}"))).await
    }

    // =========================================================================================
    // Dictionary
    // =========================================================================================

    /// `GET /dict/lookup`. While `ai_gloss_pending`, re-request every 3 s (see
    /// [`ApiClient::lookup_until_ready`]).
    pub async fn lookup(&self, query: &LookupQuery) -> Result<LookupResult, CoreError> {
        self.json(Call::get("/dict/lookup").query(query.query_pairs())).await
    }

    /// `GET /dict/search` (prefix search; `limit` defaults to 20 like the Expo client).
    pub async fn search_dict(&self, query: &DictSearchQuery) -> Result<Vec<DictEntry>, CoreError> {
        let query = DictSearchQuery { q: query.q.clone(), limit: Some(query.limit.unwrap_or(20)) };
        self.json(Call::get("/dict/search").query(query.query_pairs())).await
    }

    // =========================================================================================
    // Words & examples
    // =========================================================================================

    /// `POST /words` (201 new word, 200 existing word with the example appended).
    pub async fn add_word(&self, body: &AddWord) -> Result<Word, CoreError> {
        self.json(Call::post("/words").json(body)?).await
    }

    /// `GET /words`.
    pub async fn list_words(&self, query: &WordsQuery) -> Result<PagedWord, CoreError> {
        self.json(Call::get("/words").query(query.query_pairs())).await
    }

    /// `GET /words/{id}`.
    pub async fn get_word(&self, id: i64) -> Result<WordDetail, CoreError> {
        self.json(Call::get(format!("/words/{id}"))).await
    }

    /// `PATCH /words/{id}`.
    pub async fn update_word(&self, id: i64, patch: &WordPatch) -> Result<Word, CoreError> {
        self.json(Call::patch(format!("/words/{id}")).json(patch)?).await
    }

    /// `DELETE /words/{id}`: soft delete, also its cards and examples (204).
    pub async fn delete_word(&self, id: i64) -> Result<(), CoreError> {
        self.unit(Call::delete(format!("/words/{id}"))).await
    }

    /// `POST /words/{id}/examples`.
    pub async fn add_example(&self, word_id: i64, body: &ExampleSentenceInput) -> Result<Example, CoreError> {
        self.json(Call::post(format!("/words/{word_id}/examples")).json(body)?).await
    }

    /// `PATCH /examples/{id}` (custom translation).
    pub async fn update_example(&self, id: i64, patch: &ExamplePatch) -> Result<Example, CoreError> {
        self.json(Call::patch(format!("/examples/{id}")).json(patch)?).await
    }

    /// `POST /examples/{id}/translate`: re-runs the AI translation (`translation_pending` true).
    pub async fn retranslate_example(&self, id: i64) -> Result<Example, CoreError> {
        self.json(Call::post(format!("/examples/{id}/translate"))).await
    }

    /// `DELETE /examples/{id}` (204).
    pub async fn delete_example(&self, id: i64) -> Result<(), CoreError> {
        self.unit(Call::delete(format!("/examples/{id}"))).await
    }

    /// `POST /words/mark-known`: every JLPT-list word of the level known (words, no cards).
    pub async fn mark_level_known(&self, level: JlptLevel) -> Result<MarkKnownResult, CoreError> {
        let call = Call::post("/words/mark-known").json(&MarkKnownRequest { level })?.timeout(timeouts::LONG);
        self.json(call).await
    }

    // =========================================================================================
    // Reviews, sync & stats
    // =========================================================================================

    /// `GET /reviews/due` (online review; offline review goes through `store` + `sync`).
    pub async fn due(&self, query: &DueQuery) -> Result<DueResponse, CoreError> {
        self.json(Call::get("/reviews/due").query(query.query_pairs())).await
    }

    /// `POST /sync` (low level; the `sync` module batches and applies it).
    pub async fn sync(&self, body: &SyncRequest) -> Result<SyncResponse, CoreError> {
        self.json(Call::post("/sync").json(body)?.timeout(timeouts::LONG)).await
    }

    /// `GET /reviews/stats` (`days` defaults to 30 like the Expo client).
    pub async fn stats(&self, query: &StatsQuery) -> Result<Stats, CoreError> {
        let query = StatsQuery { days: Some(query.days.unwrap_or(30)) };
        self.json(Call::get("/reviews/stats").query(query.query_pairs())).await
    }

    // =========================================================================================
    // Levels
    // =========================================================================================

    /// `GET /levels/progress`.
    pub async fn level_progress(&self) -> Result<Vec<LevelProgress>, CoreError> {
        self.json(Call::get("/levels/progress")).await
    }

    /// `GET /levels/{level}/words` (N5..N1).
    pub async fn level_words(&self, level: JlptLevel, query: &LevelWordsQuery) -> Result<PagedLevelWord, CoreError> {
        self.json(Call::get(format!("/levels/{}/words", level.as_str())).query(query.query_pairs())).await
    }

    // =========================================================================================
    // Grammar
    // =========================================================================================

    /// `GET /grammar`.
    pub async fn list_grammar(&self, query: &GrammarQuery) -> Result<PagedGrammarListItem, CoreError> {
        self.json(Call::get("/grammar").query(query.query_pairs())).await
    }

    /// `GET /grammar/{id}`. While `point.zh_pending`, re-request every 15 s
    /// (see `grammar_detail_poll_delay`).
    pub async fn get_grammar(&self, id: i64) -> Result<GrammarDetail, CoreError> {
        self.json(Call::get(format!("/grammar/{id}"))).await
    }

    /// `POST /grammar/{id}/add` (201 new, 200 existing: back to learning, sentence appended).
    pub async fn add_grammar(&self, id: i64, body: &AddGrammar) -> Result<UserGrammar, CoreError> {
        self.json(Call::post(format!("/grammar/{id}/add")).json(body)?).await
    }

    /// `POST /grammar/mark-known`: every grammar point of the level known (no cards).
    pub async fn mark_grammar_level_known(&self, level: JlptLevel) -> Result<MarkKnownResult, CoreError> {
        let call = Call::post("/grammar/mark-known")
            .json(&MarkKnownRequest { level })?
            .timeout(timeouts::GRAMMAR_MARK_KNOWN);
        self.json(call).await
    }

    /// `PATCH /user-grammar/{id}`.
    pub async fn update_user_grammar(&self, id: i64, patch: &UserGrammarPatch) -> Result<UserGrammar, CoreError> {
        self.json(Call::patch(format!("/user-grammar/{id}")).json(patch)?).await
    }

    /// `DELETE /user-grammar/{id}`: soft delete, also its cards and sentences (204).
    pub async fn delete_user_grammar(&self, id: i64) -> Result<(), CoreError> {
        self.unit(Call::delete(format!("/user-grammar/{id}"))).await
    }

    /// `POST /user-grammar/{id}/examples`.
    pub async fn add_grammar_example(
        &self,
        user_grammar_id: i64,
        body: &GrammarSentenceInput,
    ) -> Result<GrammarExample, CoreError> {
        self.json(Call::post(format!("/user-grammar/{user_grammar_id}/examples")).json(body)?).await
    }

    /// `DELETE /grammar-examples/{id}` (204).
    pub async fn delete_grammar_example(&self, id: i64) -> Result<(), CoreError> {
        self.unit(Call::delete(format!("/grammar-examples/{id}"))).await
    }

    /// `POST /sentences/explain` with the trimmed sentence (≤ 300 UTF-16 units). Post again to
    /// poll while pending (see [`ApiClient::explain_until_done`]).
    pub async fn explain_sentence(&self, text: &str) -> Result<SentenceExplanation, CoreError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(CoreError::InvalidInput { reason: "empty sentence".into() });
        }
        if utf16_len(text) > EXPLAIN_MAX_LENGTH {
            return Err(CoreError::InvalidInput { reason: format!("sentence longer than {EXPLAIN_MAX_LENGTH} characters") });
        }
        self.json(Call::post("/sentences/explain").json(&ExplainSentenceRequest { text: text.to_owned() })?).await
    }

    // =========================================================================================
    // Audio
    // =========================================================================================

    /// `GET /tts/word/{wordId}` (`audio/wav`).
    pub async fn tts_word(&self, word_id: i64) -> Result<Binary, CoreError> {
        self.binary(Call::get(format!("/tts/word/{word_id}")).timeout(timeouts::LONG)).await
    }

    /// `GET /tts/example/{exampleId}` (`audio/wav`).
    pub async fn tts_example(&self, example_id: i64) -> Result<Binary, CoreError> {
        self.binary(Call::get(format!("/tts/example/{example_id}")).timeout(timeouts::LONG)).await
    }

    /// `GET /tts/text` (`audio/wav`); the text is cut to 200 UTF-16 units like the Expo client.
    pub async fn tts_text(&self, query: &TtsTextQuery) -> Result<Binary, CoreError> {
        let query = TtsTextQuery {
            text: truncate_utf16(&query.text, TTS_TEXT_MAX_LENGTH).to_owned(),
            reading: query.reading.clone(),
            voice: query.voice,
        };
        self.binary(Call::get("/tts/text").query(query.query_pairs()).timeout(timeouts::LONG)).await
    }

    /// `GET /tts/voices`.
    pub async fn voices(&self) -> Result<Vec<TtsVoice>, CoreError> {
        self.json(Call::get("/tts/voices")).await
    }

    // =========================================================================================
    // Export & generic binary download
    // =========================================================================================

    /// `GET /export/csv` or `/export/anki`.
    pub async fn export(&self, format: ExportFormat) -> Result<Binary, CoreError> {
        self.binary(Call::get(format.path()).timeout(timeouts::LONG)).await
    }

    /// `GET /export/csv` (UTF-8 with BOM).
    pub async fn export_csv(&self) -> Result<Binary, CoreError> {
        self.export(ExportFormat::Csv).await
    }

    /// `GET /export/anki` (`.apkg`).
    pub async fn export_anki(&self) -> Result<Binary, CoreError> {
        self.export(ExportFormat::Anki).await
    }

    /// Authenticated binary GET of any API path (e.g. for a cache that stores paths).
    pub async fn get_bytes(&self, path: &str, query: Vec<(String, String)>) -> Result<Binary, CoreError> {
        self.binary(Call::get(path).query(query).timeout(timeouts::LONG)).await
    }

    // =========================================================================================
    // Admin (role admin)
    // =========================================================================================

    /// `GET /admin/invites`.
    pub async fn list_invites(&self) -> Result<Vec<Invite>, CoreError> {
        self.json(Call::get("/admin/invites")).await
    }

    /// `POST /admin/invites` (server defaults: 7 days, 1 use).
    pub async fn create_invite(&self, body: &CreateInviteRequest) -> Result<Invite, CoreError> {
        self.json(Call::post("/admin/invites").json(body)?).await
    }

    /// `DELETE /admin/invites/{code}` (204).
    pub async fn delete_invite(&self, code: &str) -> Result<(), CoreError> {
        self.unit(Call::delete(format!("/admin/invites/{}", encode_segment(code)))).await
    }

    /// `GET /admin/users`.
    pub async fn list_users(&self) -> Result<Vec<AdminUser>, CoreError> {
        self.json(Call::get("/admin/users")).await
    }

    /// `PATCH /admin/users/{id}`.
    pub async fn update_user(&self, id: i64, patch: &AdminUserPatch) -> Result<AdminUser, CoreError> {
        self.json(Call::patch(format!("/admin/users/{id}")).json(patch)?).await
    }

    /// `GET /admin/jobs` (jobs without `result`).
    pub async fn list_jobs(&self, query: &AdminJobsQuery) -> Result<Vec<AdminJob>, CoreError> {
        self.json(Call::get("/admin/jobs").query(query.query_pairs())).await
    }

    /// `GET /admin/stats`.
    pub async fn admin_stats(&self) -> Result<AdminStats, CoreError> {
        self.json(Call::get("/admin/stats")).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_images() {
        assert_eq!(sniff_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]), Some("image/jpeg"));
        assert_eq!(sniff_image_mime(b"\x89PNG\r\n\x1a\nxxxx"), Some("image/png"));
        assert_eq!(sniff_image_mime(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff_image_mime(b"GIF89a"), None);
        assert_eq!(sniff_image_mime(b""), None);
    }

    #[test]
    fn encodes_segments() {
        assert_eq!(encode_segment("AbC-12_x.~"), "AbC-12_x.~");
        assert_eq!(encode_segment("a/b c"), "a%2Fb%20c");
        assert_eq!(encode_segment("招"), "%E6%8B%9B");
    }

    #[test]
    fn truncates_by_utf16_units() {
        assert_eq!(truncate_utf16("abc", 2), "ab");
        assert_eq!(truncate_utf16("abc", 5), "abc");
        assert_eq!(truncate_utf16("食べる", 2), "食べ");
        // 🍣 is 2 UTF-16 units: never split it.
        assert_eq!(truncate_utf16("a🍣", 2), "a");
        assert_eq!(truncate_utf16("a🍣", 3), "a🍣");
    }

    #[test]
    fn export_formats() {
        assert_eq!(ExportFormat::Csv.path(), "/export/csv");
        assert_eq!(ExportFormat::Anki.file_name(), "kotoba.apkg");
        assert_eq!(ExportFormat::Csv.mime_type(), "text/csv");
    }
}
