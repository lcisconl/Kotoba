//! Disk caches of the media module: audio, source images and export files.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use kotoba_core::CoreError;
use kotoba_core::media::export::{clear_exports, download_export, export_file_path, save_export};
use kotoba_core::media::{AudioCache, AudioTarget, ExportKind, ImageCache, audio_key};

fn wav(len: usize) -> Vec<u8> {
    let mut v = b"RIFF".to_vec();
    v.resize(len, 7);
    v
}

#[tokio::test]
async fn audio_cache_round_trip() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = AudioCache::new(dir.path());
    assert_eq!(cache.dir(), dir.path().join("cache").join("audio"));
    assert_eq!(cache.size(), 0);

    let target = AudioTarget::Word { word_id: 5, text: "猫".into(), reading: Some("ねこ".into()) };
    let key = audio_key(&target, 3);
    assert!(!cache.is_cached(&key));

    let calls = Arc::new(AtomicUsize::new(0));
    let fetch = |calls: Arc<AtomicUsize>| async move {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok::<_, CoreError>(wav(1000))
    };
    let p1 = cache.get_or_fetch(&key, || fetch(calls.clone())).await.expect("fetch");
    let p2 = cache.get_or_fetch(&key, || fetch(calls.clone())).await.expect("cached");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(p1, p2);
    assert_eq!(p1, cache.file_path(&key));
    assert!(p1.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".wav")));
    assert!(cache.is_cached(&key));
    assert_eq!(std::fs::read(&p1).expect("read"), wav(1000));
    assert_eq!(cache.size(), 1000);

    // No temporary files left behind.
    let names: Vec<_> = std::fs::read_dir(cache.dir()).expect("dir").flatten().map(|e| e.file_name()).collect();
    assert_eq!(names.len(), 1);

    cache.clear().expect("clear");
    assert!(!cache.is_cached(&key));
    assert_eq!(cache.size(), 0);
    cache.clear().expect("clearing twice is fine");
}

#[tokio::test]
async fn audio_header_only_file_is_not_cached() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = AudioCache::new(dir.path());
    cache.store("k", &wav(44)).await.expect("store");
    assert!(!cache.is_cached("k"));
    let p = cache.get_or_fetch("k", || async { Ok(wav(45)) }).await.expect("refetch");
    assert_eq!(std::fs::metadata(p).expect("meta").len(), 45);
    assert!(cache.is_cached("k"));
}

#[tokio::test]
async fn audio_fetch_error_leaves_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = AudioCache::new(dir.path());
    let err = cache
        .get_or_fetch("k", || async { Err(CoreError::Network { reason: "offline".into() }) })
        .await
        .expect_err("must fail");
    assert!(matches!(err, CoreError::Network { .. }));
    assert!(!cache.is_cached("k"));
    assert_eq!(cache.size(), 0);
}

#[tokio::test]
async fn concurrent_stores_of_the_same_key() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = AudioCache::new(dir.path());
    let bytes = wav(500);
    let (a, b) = tokio::join!(cache.store("same", &bytes), cache.store("same", &bytes));
    a.expect("a");
    b.expect("b");
    assert!(cache.is_cached("same"));
    assert_eq!(cache.size(), 500);
}

#[tokio::test]
async fn image_cache_round_trip() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = ImageCache::new(dir.path());
    assert_eq!(cache.file_path(9), dir.path().join("cache").join("images").join("9"));
    assert_eq!(cache.read(9).await.expect("read"), None);

    let calls = AtomicUsize::new(0);
    for _ in 0..2 {
        let p = cache
            .get_or_fetch(9, || async {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(vec![1, 2, 3])
            })
            .await
            .expect("fetch");
        assert_eq!(p, cache.file_path(9));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(cache.is_cached(9));
    assert_eq!(cache.read(9).await.expect("read"), Some(vec![1, 2, 3]));
    cache.store(10, &[4; 10]).await.expect("store");
    assert_eq!(cache.size(), 13);
    assert!(cache.store(11, &[]).await.is_err());

    cache.remove(9).expect("remove");
    cache.remove(9).expect("remove missing");
    assert!(!cache.is_cached(9));
    assert!(cache.is_cached(10));
    cache.clear().expect("clear");
    assert_eq!(cache.size(), 0);
}

#[tokio::test]
async fn exports_are_saved_and_replaced() {
    let dir = tempfile::tempdir().expect("tempdir");
    let f = save_export(dir.path(), ExportKind::Csv, b"\xEF\xBB\xBFlemma\n").await.expect("save");
    assert_eq!(f.file_name, "kotoba-words.csv");
    assert_eq!(f.mime_type, "text/csv");
    assert_eq!(f.uti, "public.comma-separated-values-text");
    assert_eq!(f.size, 9);
    assert_eq!(std::path::PathBuf::from(&f.path), export_file_path(dir.path(), ExportKind::Csv));

    let f = download_export(dir.path(), ExportKind::Csv, || async { Ok(b"new".to_vec()) }).await.expect("dl");
    assert_eq!(std::fs::read(&f.path).expect("read"), b"new");

    let a = download_export(dir.path(), ExportKind::Anki, || async { Ok(vec![0x50, 0x4b]) }).await.expect("anki");
    assert!(a.path.ends_with("kotoba.apkg"));
    assert_eq!(a.mime_type, "application/octet-stream");

    let err = download_export(dir.path(), ExportKind::Anki, || async { Err(CoreError::Unauthorized) }).await;
    assert!(matches!(err, Err(CoreError::Unauthorized)));
    // The previous export survives a failed download.
    assert_eq!(std::fs::read(&a.path).expect("read"), vec![0x50, 0x4b]);

    clear_exports(dir.path()).expect("clear");
    assert!(!std::path::Path::new(&a.path).exists());
}
