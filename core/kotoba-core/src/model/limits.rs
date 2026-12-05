//! Contract limits and client-side validation rules (docs/api.md, Expo `src/api/types.ts`).
//!
//! Lengths are counted in UTF-16 code units, like JavaScript's `String.length` and C#'s
//! `string.Length` on the two ends of the original contract.

/// Username length range (`[A-Za-z0-9_.-]`).
pub const USERNAME_MIN_LENGTH: usize = 3;
pub const USERNAME_MAX_LENGTH: usize = 32;
/// Password length range.
pub const PASSWORD_MIN_LENGTH: usize = 8;
pub const PASSWORD_MAX_LENGTH: usize = 128;
/// `/analyze/text` maximum text length.
pub const ANALYZE_TEXT_MAX_LENGTH: usize = 50_000;
/// `/analyze/image` upload limit in bytes (jpeg/png/webp).
pub const ANALYZE_IMAGE_MAX_BYTES: usize = 15 * 1024 * 1024;
/// `POST /works` upload limit in bytes (.txt in UTF-8, UTF-16 with BOM or Shift_JIS).
pub const WORK_FILE_MAX_BYTES: usize = 12 * 1024 * 1024;
/// `POST /works` maximum text length (UTF-16 units, after line endings are normalised).
pub const WORK_TEXT_MAX_LENGTH: usize = 2_000_000;
/// Poll interval for `/jobs/{id}` while queued/running.
pub const JOB_POLL_INTERVAL_MS: u64 = 1_500;
/// Poll interval for `/dict/lookup` while `aiGlossPending`.
pub const AI_GLOSS_POLL_INTERVAL_MS: u64 = 3_000;
/// `/sentences/explain` maximum sentence length.
pub const EXPLAIN_MAX_LENGTH: usize = 300;
/// `/tts/text` maximum text length.
pub const TTS_TEXT_MAX_LENGTH: usize = 200;
/// Maximum reviews per `/sync` request.
pub const SYNC_BATCH_SIZE: usize = 500;

/// Length in UTF-16 code units.
pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `^[A-Za-z0-9_.-]{3,32}$`.
pub fn is_valid_username(s: &str) -> bool {
    (USERNAME_MIN_LENGTH..=USERNAME_MAX_LENGTH).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// 8–128 UTF-16 code units.
pub fn is_valid_password(s: &str) -> bool {
    (PASSWORD_MIN_LENGTH..=PASSWORD_MAX_LENGTH).contains(&utf16_len(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_rule() {
        assert!(is_valid_username("bob_mx.9-x"));
        assert!(!is_valid_username("ab"));
        assert!(!is_valid_username(&"a".repeat(33)));
        assert!(is_valid_username(&"a".repeat(32)));
        assert!(!is_valid_username("名前です"));
        assert!(!is_valid_username("a b c"));
    }

    #[test]
    fn password_rule_counts_utf16() {
        assert!(!is_valid_password("1234567"));
        assert!(is_valid_password("12345678"));
        // 4 emoji = 8 UTF-16 units (but 4 chars).
        assert!(is_valid_password("🍣🍣🍣🍣"));
        assert!(!is_valid_password(&"x".repeat(129)));
    }
}
