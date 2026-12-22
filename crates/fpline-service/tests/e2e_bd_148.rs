//! BD-148 private custody, lab timestamp authority, restart and UID checks.
//! Test-only lab material never qualifies a paid attempt or ranking release.
#![forbid(unsafe_code)]

#[path = "custody/evidence.rs"]
mod evidence;
#[path = "custody/lab.rs"]
mod lab;
#[path = "custody/lifecycle.rs"]
mod lifecycle;
#[path = "custody/probe.rs"]
mod probe;
#[path = "gym_world/station.rs"]
pub mod station;

#[test]
#[ignore = "invoked in the scorer UID by the mandatory BD-148 process test"]
fn bd148_lab_action() {
    probe::dispatch();
}

use fpline_core::{Digest, hash::hash};
use fpline_formats::json::{Value as V, encode_sorted, parse};
use fpline_gym_scored::custody::{Custody, Domain, Entropy, Error, Journal, Plan};
use fpline_service::scored::{OsEntropy, PrivateJournal};
use std::{
    env, fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

fn scratch() -> PathBuf {
    let base = env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let root = fs::canonicalize(base).unwrap().join(format!(
        "bd148-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    root
}

#[test]
fn journal_has_one_writer_and_rejects_a_gap() {
    let root = scratch();
    let mut writer = PrivateJournal::open(&root).unwrap();
    assert!(matches!(PrivateJournal::open(&root), Err(Error::Busy)));
    assert_eq!(writer.append(1, b"future"), Err(Error::Storage));
    writer.append(0, b"first").unwrap();
    assert_eq!(writer.append(0, b"replacement"), Err(Error::Storage));
    assert_eq!(writer.read(0).unwrap(), b"first");
    drop(writer);
    let writer = PrivateJournal::open(&root).unwrap();
    assert_eq!(writer.len().unwrap(), 1);
    assert_eq!(writer.read(0).unwrap(), b"first");
    drop(writer);
    fs::hard_link(
        root.join("00000000000000000000.seal"),
        root.join("00000000000000000002.seal"),
    )
    .unwrap();
    assert!(matches!(PrivateJournal::open(&root), Err(Error::Replay)));
}

#[test]
fn crash_before_window_commitment_reuses_the_funded_os_draw() {
    use fpline_service::scored::DurableEntropy;
    let path = scratch();
    let mut os = OsEntropy::open().unwrap();
    let owner = os.next().unwrap();
    let request = hash(b"funded lab request");
    let mut first = DurableEntropy::open(&path, &owner).unwrap();
    assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
    let words = first.window(request, 11).unwrap();
    assert!(words.iter().all(|w| *w != [0; 32]));
    drop(first);
    let mut recovered = DurableEntropy::open(&path, &owner).unwrap();
    assert!(recovered.window(request, 11).unwrap() == words);
    assert!(matches!(
        recovered.window(hash(b"different panel"), 11),
        Err(Error::Freeze)
    ));
    assert!(matches!(recovered.window(request, 8), Err(Error::Replay)));
    let mut wrong = DurableEntropy::open(&path, &os.next().unwrap()).unwrap();
    assert!(matches!(wrong.window(request, 11), Err(Error::Replay)));
    assert_eq!(PrivateJournal::open(&path).unwrap().len().unwrap(), 1);
}
