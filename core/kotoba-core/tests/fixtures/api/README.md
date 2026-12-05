# API fixtures

Trimmed copies of real responses from the dev server (`http://127.0.0.1:18090`, 2026-12-05),
used by `tests/model_fixtures.rs`. Arrays were shortened; tokens in `auth_result.json` are
redacted. `tts_voices.json` is hand-written in the server's `TtsVoice` shape because VOICEVOX was
not running when the fixtures were captured (the live call returned `problem_tts_unavailable.json`).
