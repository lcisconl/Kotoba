//! Audio (VOICEVOX with system-TTS fallback), voices, exports and caches (Expo
//! `features/audio/*`, `app/settings.tsx`, `app/about.tsx`, `src/api/files.ts`).

use crate::error::CoreError;
use crate::media::export::{clear_exports, download_export};
use crate::media::{AudioTarget, ExportFile, ExportKind, audio_key, audio_request, speech_text, voice_credit_for};
use crate::model::TtsVoice;

use super::KotobaCore;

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
        let credit = match self.list_voices().await {
            Ok(voices) => voice_credit_for(&voices, effective),
            Err(_) => None,
        };
        Ok(AudioFile { path: path.to_string_lossy().into_owned(), credit })
    }

    /// VOICEVOX voices for the settings picker (cached for the process lifetime).
    pub async fn list_voices(&self) -> Result<Vec<TtsVoice>, CoreError> {
        let mut cached = self.voices.lock().await;
        if let Some(v) = cached.as_ref() {
            return Ok(v.clone());
        }
        let voices = self.api.voices().await?;
        *cached = Some(voices.clone());
        Ok(voices)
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

    /// Deletes cached audio, images and exports (the database is kept).
    pub fn clear_cache(&self) -> Result<(), CoreError> {
        self.audio.clear()?;
        self.images.clear()?;
        clear_exports(self.data_dir())
    }
}
