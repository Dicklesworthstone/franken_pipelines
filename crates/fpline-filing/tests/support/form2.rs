//! `data/fixtures/bd-055/form2`: FERC's four Form 2 taxonomies, and every annual
//! Form 2 for 2021 to 2025 cut down to its gas account. The fixture's README
//! gives the sources.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn fixture() -> PathBuf {
    [
        env!("CARGO_MANIFEST_DIR"),
        "../../data/fixtures/bd-055/form2",
    ]
    .iter()
    .collect()
}

/// One archive, named from the `form2` folder, unpacked by Python's standard
/// library into a folder of its own.
pub struct Unpacked(PathBuf);

impl Unpacked {
    pub fn open(archive: &str) -> Self {
        // Tests open the same archive at once, and macOS's clock counts whole microseconds.
        static OPENED: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = Path::new(archive).file_name().unwrap().to_str().unwrap();
        let folder = std::env::temp_dir().join(format!(
            "{name}-{}-{nanos}-{}",
            std::process::id(),
            OPENED.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&folder).unwrap();
        let unpacked = Self(folder);
        let out = Command::new("python3")
            .args(["-I", "-m", "zipfile", "-e"])
            .arg(fixture().join(archive))
            .arg(&unpacked.0)
            .output()
            .expect("run python3");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        unpacked
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Unpacked {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn read_folder(folder: &Path, files: &mut Vec<Vec<u8>>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_folder(&path, files)
        } else {
            files.push(std::fs::read(&path).unwrap())
        }
    }
}

/// FERC's files for one taxonomy, with the standard schemas they import.
pub fn package_files(version: &str) -> Vec<Vec<u8>> {
    let mut files = Vec::new();
    read_folder(
        Unpacked::open(&format!("form-2-{version}.zip")).path(),
        &mut files,
    );
    read_folder(&fixture().join("standards"), &mut files);
    read_folder(
        &fixture().join("../form6-2025-04-01/www.xbrl.org"),
        &mut files,
    );
    files
}

/// One annual filing. `published` is when FERC published it, in Unix seconds.
pub struct AnnualFiling {
    pub file: String,
    pub company: String,
    pub year: i32,
    pub published: i64,
    pub text: String,
}

pub fn annual_filings() -> Vec<AnnualFiling> {
    let archive = Unpacked::open("page520-filings.zip");
    let listing = std::fs::read_to_string(archive.path().join("filings.csv")).unwrap();
    let rows = listing.lines().skip(1).map(|row| {
        let [file, company, year, published, _filed, _cut] =
            row.split(',').collect::<Vec<_>>().try_into().unwrap();
        AnnualFiling {
            file: file.to_owned(),
            company: company.to_owned(),
            year: year.parse().unwrap(),
            published: published.parse().unwrap(),
            text: std::fs::read_to_string(archive.path().join(file)).unwrap(),
        }
    });
    rows.collect()
}
