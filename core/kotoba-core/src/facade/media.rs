//! Audio (VOICEVOX with system-TTS fallback), voices, exports and caches (Expo
//! `features/audio/*`, `app/settings.tsx`, `app/about.tsx`, `src/api/files.ts`).

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::api::ApiClient;
use crate::error::CoreError;
use crate::media::export::{clear_exports, download_export};
use crate::media::voices::{VOICES_KV_KEY, VOICES_STALE_MS};
use crate::media::{AudioTarget, ExportFile, ExportKind, audio_key, audio_request, speech_text, voice_credit_for};
use crate::model::TtsVoice;
use crate::model::time::now_ms;
use crate::store::Store;

use super::KotobaCore;

/// The voice list of one server, as kept in memory and in the prefs table.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedVoices {
    /// Normalized base URL of the server the list came from.
    server: String,
    fetched_at: i64,
    voices: Vec<TtsVoice>,
}

/// `GET /tts/voices`, cached per server (Expo `useVoices`: react-query + kv copy for offline
/// credits). The cache is keyed by the base URL, so signing in to another server never shows the
/// previous server's voices; a failed fetch is not cached, and no lock is held across a request.
#[derive(Clone)]
pub(crate) struct VoiceCatalog {
    api: ApiClient,
    store: Store,
    mem: Arc<Mutex<Option<CachedVoices>>>,
}

impl VoiceCatalog {
    pub(crate) fn new(api: ApiClient, store: Store) -> Self {
        VoiceCatalog { api, store, mem: Arc::new(Mutex::new(None)) }
    }

    fn server(&self) -> String {
        self.api.base_url().unwrap_or_default()
    }

    fn mem(&self) -> std::sync::MutexGuard<'_, Option<CachedVoices>> {
        self.mem.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The in-memory list of the current server, if any (fresh or not).
    fn memory(&self, server: &str) -> Option<CachedVoices> {
        self.mem().as_ref().filter(|c| c.server == server).cloned()
    }

    /// The list persisted for the current server (offline credits after a restart).
    async fn persisted(&self, server: &str) -> Option<CachedVoices> {
        let raw = self.store.get_pref(VOICES_KV_KEY.into()).await.ok().flatten()?;
        serde_json::from_str::<CachedVoices>(&raw).ok().filter(|c| c.server == server)
    }

    /// Already known voices of the current server, without any network request.
    pub(crate) async fn known(&self) -> Option<Vec<TtsVoice>> {
        let server = self.server();
        if let Some(c) = self.memory(&server) {
            return Some(c.voices);
        }
        let persisted = self.persisted(&server).await?;
        let mut mem = self.mem();
        if mem.as_ref().is_none_or(|c| c.server != server) {
            *mem = Some(persisted.clone());
        }
        Some(persisted.voices)
    }

    /// The voices of the current server: the cached list while fresh (24 h), else a fetch; when
    /// the fetch fails, the last known list of this server, else the error.
    pub(crate) async fn list(&self) -> Result<Vec<TtsVoice>, CoreError> {
        let server = self.server();
        let cached = match self.memory(&server) {
            Some(c) => Some(c),
            None => self.persisted(&server).await,
        };
        if let Some(c) = &cached
            && now_ms() - c.fetched_at < VOICES_STALE_MS
        {
            return Ok(c.voices.clone());
        }
        match self.api.voices().await {
            Ok(voices) => {
                let entry = CachedVoices { server: server.clone(), fetched_at: now_ms(), voices: voices.clone() };
                // A sign-in to another server while the request ran must not get this list.
                if self.server() == server {
                    *self.mem() = Some(entry.clone());
                    if let Ok(raw) = serde_json::to_string(&entry) {
                        let _ = self.store.set_pref(VOICES_KV_KEY.into(), Some(raw)).await;
                    }
                }
                Ok(voices)
            }
            Err(e) => cached.map(|c| c.voices).ok_or(e),
        }
    }
}

/// A playable audio file.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AudioFile {
    /// Absolute path of the cached wav file.
    pub path: String,
    /// "VOICEVOX:<speaker>" credit to show next to the play button (`None` if unknown).
    pub credit: Option<String>,
}

/// Disk space used by the caches (settings → "清除缓存").
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct CacheUsage {
    pub audio_bytes: u64,
    pub image_bytes: u64,
}

/// What the platform's own TTS should say when VOICEVOX is unavailable.
#[uniffi::export]
pub fn audio_fallback_text(target: AudioTarget) -> String {
    speech_text(&target)
}

#[uniffi::export(async_runtime = "tokio")]
impl KotobaCore {
    /// Downloads (once) and returns the VOICEVOX audio of a word, example or text in the user's
    /// voice. On error the UI speaks [`audio_fallback_text`] with the system TTS.
    pub async fn audio_file(&self, target: AudioTarget) -> Result<AudioFile, CoreError> {
        let voice_id = self.session.settings().voice_id;
        let effective = match &target {
            AudioTarget::Text { voice_id: Some(v), .. } => *v,
            _ => voice_id,
        };
        let key = audio_key(&target, voice_id);
        let request = audio_request(&target, voice_id);
        let api = self.api.clone();
        let path = self
            .audio
            .get_or_fetch(&key, move || async move {
                Ok(api.get_bytes(&request.path, request.query_pairs()).await?.bytes)
            })
            .await?;
        // The credit never delays playback: it comes from an already known list, and a missing
        // list is fetched in the background for the next play.
        let credit = match self.voices.known().await {
            Some(voices) => voice_credit_for(&voices, effective),
            None => {
                let voices = self.voices.clone();
                super::spawn(async move {
                    let _ = voices.list().await;
                });
                None
            }
        };
        Ok(AudioFile { path: path.to_string_lossy().into_owned(), credit })
    }

    /// VOICEVOX voices of the current server for the settings picker, the about page and the
    /// audio credits (cached per server for 24 h; offline, the last list of that server).
    pub async fn list_voices(&self) -> Result<Vec<TtsVoice>, CoreError> {
        self.voices.list().await
    }

    /// Downloads a CSV / Anki export to `<data_dir>/cache/exports` for the share sheet.
    pub async fn export_file(&self, kind: ExportKind) -> Result<ExportFile, CoreError> {
        let api = self.api.clone();
        let format = match kind {
            ExportKind::Csv => crate::api::ExportFormat::Csv,
            ExportKind::Anki => crate::api::ExportFormat::Anki,
        };
        download_export(self.data_dir(), kind, move || async move { Ok(api.export(format).await?.bytes) }).await
    }

    pub fn cache_usage(&self) -> CacheUsage {
        CacheUsage { audio_bytes: self.audio.size(), image_bytes: self.images.size() }
    }

    /// Deletes only the cached audio (settings → "清除音频缓存"; Expo `clearAudioCache`).
    pub fn clear_audio_cache(&self) -> Result<(), CoreError> {
        self.audio.clear()
    }

    /// Deletes cached audio, images and exports (the database is kept).
    pub fn clear_cache(&self) -> Result<(), CoreError> {
        self.audio.clear()?;
        self.images.clear()?;
        clear_exports(self.data_dir())
    }
}
