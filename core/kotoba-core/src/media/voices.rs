//! VOICEVOX voice helpers (port of the pure parts of `src/features/audio/voices.ts`).
//!
//! The voice list (`GET /tts/voices`) is cached in the key-value store under
//! [`VOICES_KV_KEY`] so the credit can be shown offline, and refetched when older than
//! [`VOICES_STALE_MS`].

use crate::model::TtsVoice;

/// Key-value store key of the cached voice list (same key as the Expo app).
pub const VOICES_KV_KEY: &str = "kotoba.tts.voices";

/// The voice list is considered fresh for 24 hours.
pub const VOICES_STALE_MS: i64 = 24 * 60 * 60_000;

/// The voice with id `voice_id`, if known.
pub fn find_voice(voices: &[TtsVoice], voice_id: i32) -> Option<&TtsVoice> {
    voices.iter().find(|v| v.id == voice_id)
}

/// Credit line shown wherever VOICEVOX audio plays: `VOICEVOX:<speaker>`.
pub fn voice_credit(speaker: &str) -> String {
    format!("VOICEVOX:{speaker}")
}

/// Credit for the user's selected voice; `None` until the voices are known.
pub fn voice_credit_for(voices: &[TtsVoice], voice_id: i32) -> Option<String> {
    find_voice(voices, voice_id).map(|v| voice_credit(&v.speaker))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credit() {
        let voices = vec![
            TtsVoice { id: 2, speaker: "四国めたん".into(), style: "ノーマル".into() },
            TtsVoice { id: 3, speaker: "ずんだもん".into(), style: "ノーマル".into() },
        ];
        assert_eq!(find_voice(&voices, 3).map(|v| v.speaker.as_str()), Some("ずんだもん"));
        assert_eq!(voice_credit_for(&voices, 2).as_deref(), Some("VOICEVOX:四国めたん"));
        assert_eq!(voice_credit_for(&voices, 99), None);
        assert_eq!(voice_credit_for(&[], 2), None);
    }
}
