# Kotoba native client: architecture

Kotoba is a Japanese reading + vocabulary + grammar flashcard app for Chinese speakers (UI in
Simplified Chinese). This repository is the **native** client: a shared **Rust core** plus a
**native UI per platform**:

| Layer | Language / toolkit | Where |
|---|---|---|
| Core: API client, auth, offline store, FSRS-6, sync, review queue, reader model, media cache | Rust 2024 (stable 1.98), exported with UniFFI 0.33 | `core/kotoba-core` |
| Android UI | Kotlin 2.5 + Jetpack Compose (Material 3), AGP 9.5, minSdk 26 | `android/` |
| iOS UI | Swift + SwiftUI — **deferred** (not started; the core already generates Swift bindings) | — |

It replaces the Expo / React Native client (the earlier history of this repository). That app
is the **behaviour reference**: every screen, rule and string here must match it unless this
document says otherwise. The server is `G:\Kotoba\server` (C# .NET 10); its `docs/api.md` is the
**API contract** (single source of truth) and `docs/grammar-design.md` explains grammar detection.

## Principles

1. **Logic lives in Rust, rendering lives in the platform.** Anything that is not drawing pixels
   or calling an OS API belongs in the core, written once: HTTP, JSON, token refresh, SQLite,
   FSRS scheduling, sync, review-queue selection and daily limits, word/grammar filters, and the
   reader model (tokens -> render units with ruby, look, grammar underline lanes). The two UIs
   should be thin and look the same.
2. **The UI never sees raw UTF-16 offsets.** The API uses UTF-16 code-unit offsets
   (`start`/`end`, `spans`). Rust strings are UTF-8 and Swift strings are not indexable by UTF-16,
   so the core converts offsets into ready-to-render strings/segments (see `reader`, `text`).
   Offsets that must go back to the server (adding a word with its example sentence, adding a
   grammar sentence) are computed in the core from ids/handles the UI passes back.
3. **Offline first for review.** Grading writes the local card state + review log + a pending
   review in one SQLite transaction; sync pushes later. Reading/import/dictionary need the server.
4. **One `KotobaCore` object.** The platform creates exactly one per process, passing
   `CoreConfig` (data dir, device name, platform, IANA time zone) and a `SecureStore`
   implementation (foreign trait). All UI calls go through its async methods. Events (sync status,
   session expired, settings changed) go to a `CoreListener` foreign trait the UI registers.

## Rust core modules (`core/kotoba-core/src`)

| Module | Responsibility | Reference in the Expo app |
|---|---|---|
| `model` | All DTOs of docs/api.md as `serde` + `uniffi::Record`/`uniffi::Enum` types (camelCase JSON). | `src/api/types.ts` |
| `api` | Typed HTTP client for every endpoint; Bearer auth; single-flight refresh on 401 (`token_expired`); `X-Timezone` header; problem+json -> `CoreError`; multipart image upload; job polling helper. | `src/api/client.ts`, `http.ts`, `errors.ts`, `src/auth/*` |
| `srs` | Exact port of ts-fsrs 6.0.1 FSRS-6 with the options in docs/api.md (server port: `server/src/Kotoba.Srs`). Must pass all 17,919 golden reviews bit-for-bit. | `src/fsrs/index.ts` |
| `store` | SQLite (rusqlite, bundled) schema + queries: words, examples, cards, user grammar, grammar points, grammar examples, pending reviews, review history, kv. Card queries with filters, counts, local stats. | `src/db/*` (sqliteStore.ts is the reference) |
| `sync` | `/sync` engine: single-flight, batches of 500, idempotent `clientId`s, full vs incremental, cards with queued reviews keep local scheduling. Auto-sync triggers are called by the UI (foreground, interval, after grading, connectivity). | `src/sync/*` |
| `review` | Review session: due + new selection (daily new limits per user day for word and grammar cards), filters, queue order, grading (FSRS + store), undo if the Expo app has it, session stats, card-face data (word, examples, grammar sentence pick). | `src/features/review/*`, `src/features/grammar/GrammarCardFace.tsx`, `spans.ts` |
| `reader` | Builds a `ReaderDocument` from an `Analysis` + user settings: paragraphs, sentences, units (token / gap text / sentence grammar chip), ruby segments, token look (`new`/`newFaint`/`learning`/`plain` against `myLevel`), compound split parts, grammar underline pieces (dashed when status is `new`, solid when in library), hit lookup (`hitsAt`), example offsets for adding words. Also image-overlay polygons for image sources. | `src/features/reading/*`, `src/features/grammar/marks.ts`, `spans.ts`, `SentencePanel.tsx` |
| `text` | Kana/kanji utilities, ruby helpers, UTF-16 <-> UTF-8 conversion. | `src/utils/kana.ts` |
| `media` | Audio cache (download TTS wav with auth to `<data_dir>/cache/audio`, keyed like the Expo app, size + clear), authenticated image bytes (source images) with disk cache, image preprocessing for OCR upload (EXIF orientation, max side, JPEG q 0.9 like the Expo app), CSV/Anki export download to a file the UI shares. | `src/features/audio/*`, `src/api/useAuthedImageSource.ts`, `src/api/files.ts`, `app/import/image.tsx` |
| `session` | Server URL, tokens (via `SecureStore`), current user + settings cache, login/register/logout, clearing local data on account switch, device id. | `src/state/session.ts`, `src/auth/*`, `src/api/config.ts` |
| `facade` (`facade/*.rs`) + `events` | The `KotobaCore` object (methods grouped by screen: `mod.rs` session/settings/sync, `reading.rs`, `library.rs`, `review.rs`, `media.rs`, `admin.rs`), the `CoreListener` / `SecureStore` foreign traits and `CoreEvent`. The **only** API the UIs use; documented in `docs/ffi.md`. | - |

Errors: one `CoreError` enum (`Network`, `Server{status, code, title, detail}`, `Unauthorized`,
`InvalidInput`, `Storage`, `Internal`) with `reason` fields (not `message`, which clashes with
Kotlin's `Throwable.message`).

Time: all instants are `i64` Unix milliseconds inside the core (truncate to ms; ts-fsrs is ms
based). JSON timestamps are ISO-8601 UTC strings with exactly 3 fractional digits + `Z` when the
core writes them. The user's day for daily limits uses the platform's IANA zone (`chrono-tz`).

## Platform UIs

Both UIs implement the same screens as the Expo app (`G:\Kotoba\app\app`): 4 tabs
**阅读 / 词库 / 复习 / 我的**, plus login, import (text, image), source reader, word detail,
grammar detail, JLPT levels, review session, stats, settings, sessions, admin, about. Strings
come from `src/i18n/zh.ts` and the feature `strings.ts` files. Colours and spacing come from
`src/theme`. Light and dark mode.

Platform services implemented in the UI layer (thin adapters):
- `SecureStore` foreign trait: Android Keystore-wrapped AES-GCM in app-private storage; iOS Keychain.
- Audio playback of cached wav files (Android `MediaPlayer`, iOS `AVAudioPlayer`) with the
  `VOICEVOX:<speaker>` credit; system TTS fallback (Android `TextToSpeech`, iOS `AVSpeechSynthesizer`).
- Image import: Android Photo Picker + camera (`TakePicture` + FileProvider); iOS `PhotosPicker` + camera.
- Share sheet for exports, clipboard copy, haptics.
- Reader layout: a custom flow layout (Compose `Layout` / SwiftUI `Layout`) that draws ruby above
  base text, wraps between units, paints status backgrounds and grammar underline lanes, and
  hit-tests taps and long-presses. It consumes the core's `ReaderDocument` and does no text logic.

Navigation: Android Navigation Compose (string routes); iOS (deferred): `NavigationStack` + `TabView`.

## Build

- Env: `. /g/dev/kotoba-env.sh` (Git Bash) or `. G:\dev\kotoba-env.ps1` (PowerShell). Large caches
  stay on G: (Gradle home, Android SDK/AVD). C: is nearly full.
- Core tests: `cd core && cargo test`.
- Android: `cd android && ./gradlew assembleDebug` (runs cargo-ndk + uniffi-bindgen automatically,
  ABIs from `gradle.properties`), unit/screenshot tests `./gradlew testDebugUnitTest`.
  Emulator: AVD `kotoba_api36`; the dev server is reachable at `http://10.0.2.2:18100`
  (Docker stack) or `http://10.0.2.2:18090` (dev process). `MSYS_NO_PATHCONV=1` for adb paths in Git Bash.
- iOS: deferred. When it is picked up: build the static libraries for the device and simulator
  targets on macOS, generate the Swift bindings with `uniffi-bindgen generate --language swift`
  and pack `KotobaCoreFFI.xcframework` (no Mac locally, so this needs a macOS CI runner).
