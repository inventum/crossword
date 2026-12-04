use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use xword_core::persist::{
    load, load_current, store, store_current, DirectionName, MarkName, PersistError,
    ProgressCursor, ProgressFile,
};

static DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        let n = DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("xword-persist-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Ok(meta) = fs::metadata(&self.path) {
            let mut perms = meta.permissions();
            perms.set_readonly(false);
            let _ = fs::set_permissions(&self.path, perms);
        }
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn progress(seed: u64, sha: &str, elapsed_ms: u64, completed_at: Option<&str>) -> ProgressFile {
    ProgressFile {
        schema_version: 1,
        puzzle_id: format!("seed-{seed}"),
        puzzle_sha256: sha.to_string(),
        seed,
        letters: vec![
            Some("A".to_string()),
            None,
            Some("B".to_string()),
            Some("C".to_string()),
        ],
        marks: vec![
            MarkName::Correct,
            MarkName::None,
            MarkName::Wrong,
            MarkName::Revealed,
        ],
        cursor: ProgressCursor { row: 0, col: 0 },
        direction: DirectionName::Down,
        helped: true,
        elapsed_ms,
        completed_at: completed_at.map(str::to_string),
    }
}

fn assert_no_temp(dir: &Path) {
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(&current).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            assert!(!name.contains(".tmp"), "temp file left behind: {name}");
            if entry.path().is_dir() {
                pending.push(entry.path());
            }
        }
    }
}

#[test]
fn round_trip_progress_file() {
    let dir = TempDir::new();
    let sha = "digest-from-caller";
    let file = progress(1, sha, 724_000, Some("2026-11-30T18:32:00Z"));
    let path = dir.path().join("seed-1.json");

    store(&path, &file).unwrap();
    let loaded = load(&path, sha).unwrap();
    assert_eq!(loaded, file);
    assert_eq!(loaded.elapsed_ms, 724_000);

    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(
        text,
        r#"{"schemaVersion":1,"puzzleId":"seed-1","puzzleSha256":"digest-from-caller","seed":1,"letters":["A",null,"B","C"],"marks":["correct","none","wrong","revealed"],"cursor":{"row":0,"col":0},"direction":"down","helped":true,"elapsedMs":724000,"completedAt":"2026-11-30T18:32:00Z"}"#
    );

    let cleared = ProgressFile {
        direction: DirectionName::Across,
        helped: false,
        elapsed_ms: 0,
        completed_at: None,
        cursor: ProgressCursor { row: 2, col: 3 },
        letters: vec![None],
        marks: vec![MarkName::None],
        ..file
    };
    store(&path, &cleared).unwrap();
    assert_eq!(load(&path, sha).unwrap(), cleared);
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(
        text,
        r#"{"schemaVersion":1,"puzzleId":"seed-1","puzzleSha256":"digest-from-caller","seed":1,"letters":[null],"marks":["none"],"cursor":{"row":2,"col":3},"direction":"across","helped":false,"elapsedMs":0,"completedAt":null}"#
    );
    assert_no_temp(dir.path());
}

#[test]
fn current_json_round_trip() {
    let dir = TempDir::new();
    store_current(dir.path(), 42).unwrap();
    assert_eq!(load_current(dir.path()).unwrap(), 42);
    let text = fs::read_to_string(dir.path().join("current.json")).unwrap();
    assert_eq!(text, r#"{"schemaVersion":1,"seed":42}"#);

    let sha = "digest-from-caller";
    let path = dir.path().join("seed-7.json");
    store(&path, &progress(7, sha, 5, None)).unwrap();
    store_current(dir.path(), 7).unwrap();
    assert_eq!(load_current(dir.path()).unwrap(), 7);
    assert_eq!(load(&path, sha).unwrap().seed, 7);

    store_current(dir.path(), 0).unwrap();
    assert_eq!(load_current(dir.path()).unwrap(), 0);
    assert_eq!(load(&path, sha).unwrap().seed, 7);
    assert_no_temp(dir.path());
}

#[test]
fn missing_path_is_not_found() {
    let dir = TempDir::new();
    let missing = dir.path().join("seed-9.json");
    let err = load(&missing, "digest-from-caller").unwrap_err();
    assert_eq!(err, PersistError::NotFound);
    assert_eq!(err.to_string(), "saved progress is missing");
    assert_eq!(
        load_current(dir.path()).unwrap_err(),
        PersistError::NotFound
    );

    let broken = dir.path().join("seed-3.json");
    fs::write(&broken, b"not json").unwrap();
    assert_eq!(
        load(&broken, "digest-from-caller").unwrap_err(),
        PersistError::NotFound
    );

    let bad_letter = dir.path().join("seed-4.json");
    fs::write(
        &bad_letter,
        br#"{"schemaVersion":1,"puzzleId":"seed-4","puzzleSha256":"digest-from-caller","seed":4,"letters":["AB"],"marks":["none"],"cursor":{"row":0,"col":0},"direction":"across","helped":false,"elapsedMs":0,"completedAt":null}"#,
    )
    .unwrap();
    assert_eq!(
        load(&bad_letter, "digest-from-caller").unwrap_err(),
        PersistError::NotFound
    );
    assert!(!missing.exists());
}

#[test]
fn hash_mismatch_rejects_progress() {
    let dir = TempDir::new();
    let sha = "digest-from-caller";
    let file = progress(1, sha, 15, None);
    let path = dir.path().join("seed-1.json");
    store(&path, &file).unwrap();
    let before = fs::read(&path).unwrap();

    let err = load(&path, "other-digest").unwrap_err();
    assert_eq!(err, PersistError::HashMismatch);
    assert_eq!(err.to_string(), "saved progress did not match this puzzle");
    assert_eq!(
        load(&path, "DIGEST-FROM-CALLER").unwrap_err(),
        PersistError::HashMismatch
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(load(&path, sha).unwrap(), file);
}

#[test]
fn failed_write_leaves_no_temp_file() {
    let dir = TempDir::new();
    let file = progress(4, "digest-from-caller", 1, None);

    let blocked = dir.path().join("seed-4.json");
    fs::create_dir(&blocked).unwrap();
    assert_eq!(store(&blocked, &file).unwrap_err(), PersistError::NotFound);
    assert!(blocked.is_dir());
    assert_no_temp(dir.path());

    let current_blocked = dir.path().join("nested");
    fs::create_dir(&current_blocked).unwrap();
    fs::create_dir(current_blocked.join("current.json")).unwrap();
    assert_eq!(
        store_current(&current_blocked, 4).unwrap_err(),
        PersistError::NotFound
    );
    assert_no_temp(dir.path());

    let absent = dir.path().join("missing");
    let missing_path = absent.join("seed-5.json");
    assert_eq!(
        store(&missing_path, &file).unwrap_err(),
        PersistError::NotFound
    );
    assert_eq!(
        store_current(&absent, 5).unwrap_err(),
        PersistError::NotFound
    );
    assert!(!absent.exists());
    assert_no_temp(dir.path());

    let path = dir.path().join("seed-6.json");
    store(&path, &file).unwrap();
    let before = fs::read(&path).unwrap();
    let mut perms = fs::metadata(dir.path()).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(dir.path(), perms).unwrap();
    let failed = store(&path, &progress(6, "digest-from-caller", 99, None));
    let mut perms = fs::metadata(dir.path()).unwrap().permissions();
    perms.set_readonly(false);
    fs::set_permissions(dir.path(), perms).unwrap();
    assert!(failed.is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_no_temp(dir.path());
}
