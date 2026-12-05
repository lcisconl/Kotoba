//! VOICEVOX audio: cache keys, request paths and the on-disk wav cache.
//!
//! Port of the Expo client's `src/features/audio/audioCache.ts` (key hashing, file naming,
//! cached check, size, clear) and the pure parts of `useAudio.ts` (`audioKey`, `requestFor`,
//! `speechText`). The Expo app kept the files in `<cache>/tts`; the native client keeps them in
//! `<data_dir>/cache/audio` with the same file names.

use std::future::Future;
use std::path::{Path, PathBuf};

use crate::CoreError;
use crate::model::TtsTextQuery;
use crate::model::limits::TTS_TEXT_MAX_LENGTH;
use crate::text::utf16_truncate;

use super::fsutil;

/// Directory name of the audio cache below `<data_dir>/cache`.
pub const AUDIO_DIR: &str = "audio";

/// A cached file must be larger than a bare WAV header (44 bytes) to count as cached.
pub const WAV_HEADER_LEN: u64 = 44;

/// Short stable hash for cache file names: FNV-1a (32-bit) over the UTF-16 code units of
/// `input`, as 8 lowercase hex digits. Identical to the Expo client's `hashKey`.
pub fn hash_key(input: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for unit in input.encode_utf16() {
        h ^= u32::from(unit);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

/// File name of a cache key: every character outside `[A-Za-z0-9_-]` becomes `_` (one per UTF-16
/// code unit, like the JavaScript regex replace) and `.wav` is appended.
pub fn safe_file_name(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    for ch in key.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.extend(std::iter::repeat_n('_', ch.len_utf16()));
        }
    }
    out.push_str(".wav");
    out
}

/// What to speak.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum AudioTarget {
    /// A word in my library: `GET /tts/word/{wordId}` (uses its reading + pitch).
    Word { word_id: i64, text: String, reading: Option<String> },
    /// An example sentence: `GET /tts/example/{exampleId}`.
    Example { example_id: i64, text: String },
    /// Dictionary word / any text not in the library: `GET /tts/text` (≤ 200 UTF-16 units).
    /// `voice_id` overrides the user's voice (voice previews).
    Text { text: String, reading: Option<String>, voice_id: Option<i32> },
}

/// Stable identity of a target for the user's voice `voice_id`; also the cache file name stem.
///
/// - word: `word-<id>-v<voice>-<hash(reading)>`
/// - example: `example-<id>-v<voice>-<hash(text)>`
/// - text: `text-<hash(text|reading)>-v<voice override or voice>`
pub fn audio_key(target: &AudioTarget, voice_id: i32) -> String {
    match target {
        AudioTarget::Word { word_id, reading, .. } => {
            format!("word-{word_id}-v{voice_id}-{}", hash_key(reading.as_deref().unwrap_or("")))
        }
        AudioTarget::Example { example_id, text } => {
            format!("example-{example_id}-v{voice_id}-{}", hash_key(text))
        }
        AudioTarget::Text { text, reading, voice_id: over } => {
            let h = hash_key(&format!("{text}|{}", reading.as_deref().unwrap_or("")));
            format!("text-{h}-v{}", over.unwrap_or(voice_id))
        }
    }
}

/// API request for a target: a path relative to the API base (e.g. `/tts/word/12`) and, for
/// `/tts/text`, the query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioRequest {
    pub path: String,
    pub query: Option<TtsTextQuery>,
}

impl AudioRequest {
    /// Query string pairs (empty for word/example).
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        self.query.as_ref().map(TtsTextQuery::query_pairs).unwrap_or_default()
    }
}

/// Builds the request for a target. Text is cut to [`TTS_TEXT_MAX_LENGTH`] UTF-16 units (never
/// splitting a surrogate pair); the voice is the target's override or `voice_id`.
pub fn audio_request(target: &AudioTarget, voice_id: i32) -> AudioRequest {
    match target {
        AudioTarget::Word { word_id, .. } => AudioRequest { path: format!("/tts/word/{word_id}"), query: None },
        AudioTarget::Example { example_id, .. } => {
            AudioRequest { path: format!("/tts/example/{example_id}"), query: None }
        }
        AudioTarget::Text { text, reading, voice_id: over } => AudioRequest {
            path: "/tts/text".to_string(),
            query: Some(TtsTextQuery {
                text: utf16_truncate(text, TTS_TEXT_MAX_LENGTH).to_string(),
                reading: reading.clone(),
                voice: Some(over.unwrap_or(voice_id)),
            }),
        },
    }
}

/// What the system TTS fallback should say (readings are more reliable than kanji for single
/// words; an empty reading falls back to the text).
pub fn speech_text(target: &AudioTarget) -> String {
    match target {
        AudioTarget::Example { text, .. } => text.clone(),
        AudioTarget::Word { text, reading, .. } | AudioTarget::Text { text, reading, .. } => {
            match reading.as_deref() {
                Some(r) if !r.is_empty() => r.to_string(),
                _ => text.clone(),
            }
        }
    }
}

/// Disk cache of VOICEVOX wav files in `<data_dir>/cache/audio`.
#[derive(Debug, Clone)]
pub struct AudioCache {
    dir: PathBuf,
}

impl AudioCache {
    /// Cache rooted in `<data_dir>/cache/audio` (created lazily on the first write).
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self { dir: data_dir.as_ref().join(super::CACHE_DIR).join(AUDIO_DIR) }
    }

    /// The cache directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Path of the file for `key` (whether or not it exists).
    pub fn file_path(&self, key: &str) -> PathBuf {
        self.dir.join(safe_file_name(key))
    }

    /// Path of the cached file for `key` when it is available offline.
    pub fn cached_path(&self, key: &str) -> Option<PathBuf> {
        fsutil::existing_file(self.file_path(key), WAV_HEADER_LEN)
    }

    /// True when the audio for `key` is available without network (a file larger than a WAV
    /// header; the Expo app used the same threshold before playing a cached file).
    pub fn is_cached(&self, key: &str) -> bool {
        self.cached_path(key).is_some()
    }

    /// Stores downloaded wav bytes for `key` and returns the file path.
    pub async fn store(&self, key: &str, bytes: &[u8]) -> Result<PathBuf, CoreError> {
        let path = self.file_path(key);
        fsutil::write_atomic(&path, bytes).await?;
        Ok(path)
    }

    /// Returns a playable file for `key`, downloading it with `fetch` first if needed.
    pub async fn get_or_fetch<F, Fut>(&self, key: &str, fetch: F) -> Result<PathBuf, CoreError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Vec<u8>, CoreError>>,
    {
        fsutil::get_or_fetch(self.file_path(key), WAV_HEADER_LEN, fetch).await
    }

    /// Size of the cache in bytes.
    pub fn size(&self) -> u64 {
        fsutil::dir_size(&self.dir)
    }

    /// Deletes all cached audio.
    pub fn clear(&self) -> Result<(), CoreError> {
        fsutil::remove_dir(&self.dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches_expo() {
        // Values computed with the Expo app's hashKey (FNV-1a 32 over UTF-16 code units).
        assert_eq!(hash_key(""), "811c9dc5");
        assert_eq!(hash_key("a"), "e40c292c");
        assert_eq!(hash_key("foobar"), "bf9cf968");
        // Non-ASCII hashes UTF-16 units (not UTF-8 bytes): 'あ' is one unit 0x3042.
        let expected = (0x811c_9dc5u32 ^ 0x3042).wrapping_mul(0x0100_0193);
        assert_eq!(hash_key("あ"), format!("{expected:08x}"));
        // A surrogate pair contributes two units.
        let mut h = 0x811c_9dc5u32;
        for u in [0xd842u32, 0xdf9f] {
            h = (h ^ u).wrapping_mul(0x0100_0193);
        }
        assert_eq!(hash_key("𠮟"), format!("{h:08x}"));
    }

    #[test]
    fn safe_names() {
        assert_eq!(safe_file_name("word-12-v3-811c9dc5"), "word-12-v3-811c9dc5.wav");
        assert_eq!(safe_file_name("a b.c/あ"), "a_b_c__.wav");
        assert_eq!(safe_file_name("x😀"), "x__.wav");
    }

    #[test]
    fn keys() {
        let w = AudioTarget::Word { word_id: 12, text: "食べる".into(), reading: Some("たべる".into()) };
        assert_eq!(audio_key(&w, 3), format!("word-12-v3-{}", hash_key("たべる")));
        let w0 = AudioTarget::Word { word_id: 12, text: "食べる".into(), reading: None };
        assert_eq!(audio_key(&w0, 3), "word-12-v3-811c9dc5");
        let e = AudioTarget::Example { example_id: 7, text: "猫です。".into() };
        assert_eq!(audio_key(&e, 1), format!("example-7-v1-{}", hash_key("猫です。")));
        let t = AudioTarget::Text { text: "猫".into(), reading: Some("ねこ".into()), voice_id: None };
        assert_eq!(audio_key(&t, 2), format!("text-{}-v2", hash_key("猫|ねこ")));
        let t2 = AudioTarget::Text { text: "猫".into(), reading: None, voice_id: Some(8) };
        assert_eq!(audio_key(&t2, 2), format!("text-{}-v8", hash_key("猫|")));
    }

    #[test]
    fn requests() {
        let w = AudioTarget::Word { word_id: 12, text: "x".into(), reading: None };
        assert_eq!(audio_request(&w, 3), AudioRequest { path: "/tts/word/12".into(), query: None });
        assert!(audio_request(&w, 3).query_pairs().is_empty());
        let e = AudioTarget::Example { example_id: 7, text: "x".into() };
        assert_eq!(audio_request(&e, 3).path, "/tts/example/7");
        let long = "あ".repeat(199) + "😀";
        let t = AudioTarget::Text { text: long, reading: Some("ねこ".into()), voice_id: None };
        let req = audio_request(&t, 3);
        assert_eq!(req.path, "/tts/text");
        let q = req.query.clone().expect("query");
        assert_eq!(q.text, "あ".repeat(199)); // the emoji would exceed 200 units
        assert_eq!(q.voice, Some(3));
        let pairs = req.query_pairs();
        assert!(pairs.contains(&("reading".to_string(), "ねこ".to_string())));
        assert!(pairs.contains(&("voice".to_string(), "3".to_string())));
        let t2 = AudioTarget::Text { text: "猫".into(), reading: None, voice_id: Some(9) };
        let pairs = audio_request(&t2, 3).query_pairs();
        assert!(!pairs.iter().any(|(k, _)| k == "reading"));
        assert!(pairs.contains(&("voice".to_string(), "9".to_string())));
    }

    #[test]
    fn speech() {
        let w = AudioTarget::Word { word_id: 1, text: "猫".into(), reading: Some("ねこ".into()) };
        assert_eq!(speech_text(&w), "ねこ");
        let w = AudioTarget::Word { word_id: 1, text: "猫".into(), reading: Some(String::new()) };
        assert_eq!(speech_text(&w), "猫");
        let e = AudioTarget::Example { example_id: 1, text: "猫です".into() };
        assert_eq!(speech_text(&e), "猫です");
        let t = AudioTarget::Text { text: "猫".into(), reading: None, voice_id: None };
        assert_eq!(speech_text(&t), "猫");
    }
}
