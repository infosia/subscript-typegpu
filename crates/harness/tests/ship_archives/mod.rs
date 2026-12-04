//! T28 pins the archives to the root dependency versions and release profile.

use crate::repository_root;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const ARCHIVES: &str = "crates/ship-archives";

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Package<'a> {
    name: &'a str,
    version: &'a str,
    source: Option<&'a str>,
    checksum: Option<&'a str>,
}

fn packages(lock: &str) -> BTreeMap<Package<'_>, &str> {
    let mut packages = BTreeMap::new();
    for entry in lock.split("\n[[package]]\n").skip(1) {
        let field = |prefix| {
            entry.lines().find_map(|line| {
                line.strip_prefix(prefix)
                    .map(|value| value.strip_suffix('"').unwrap())
            })
        };
        let package = Package {
            name: field("name = \"").expect("package name"),
            version: field("version = \"").expect("package version"),
            source: field("source = \""),
            checksum: field("checksum = \""),
        };
        assert!(
            packages.insert(package, entry).is_none(),
            "duplicate {entry}"
        );
    }
    packages
}

#[test]
fn lock_matches_root_packages() {
    let root = repository_root();
    let root_lock = read(&root.join("Cargo.lock"));
    let archive_lock = read(&root.join(ARCHIVES).join("Cargo.lock"));
    let root_packages = packages(&root_lock);
    let archive_packages = packages(&archive_lock);
    for name in ["toml", "winit", "naga", "subscript-typegpu-webgpu-gen"] {
        assert!(
            !archive_packages.keys().any(|pkg| pkg.name == name),
            "{name}"
        );
    }
    let (wrapper, entry) = archive_packages
        .iter()
        .find(|(pkg, _)| pkg.name == "subscript-typegpu-ship-archives" && pkg.source.is_none())
        .expect("archive workspace package");
    let dependencies: Vec<_> = entry
        .lines()
        .filter(|line| line.starts_with(" \""))
        .collect();
    assert_eq!(
        dependencies,
        [" \"subscript-runtime\",", " \"subscript-typegpu-facade\","]
    );
    for package in archive_packages.keys().filter(|pkg| *pkg != wrapper) {
        assert!(
            root_packages.contains_key(package),
            "absent from root lock: {package:?}"
        );
    }
}

fn dependency_pin<'a>(manifest: &'a str, section: &str, dependency: &str) -> (&'a str, &'a str) {
    let line = manifest
        .lines()
        .skip_while(|line| line.trim() != section)
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .find(|line| {
            line.split_once('=')
                .is_some_and(|(key, _)| key.trim() == dependency)
        })
        .unwrap_or_else(|| panic!("missing {dependency} in {section}"));
    let field = |prefix| {
        line.split_once(prefix)
            .and_then(|(_, rest)| rest.split_once('"'))
            .unwrap_or_else(|| panic!("missing {prefix} in {dependency}"))
            .0
    };
    (field("git = \""), field("rev = \""))
}

#[test]
fn manifests_pin_revision_and_release_profile() {
    let root = repository_root();
    let root_manifest = read(&root.join("Cargo.toml"));
    let archive_manifest = read(&root.join(ARCHIVES).join("Cargo.toml"));
    assert_eq!(
        dependency_pin(&archive_manifest, "[dependencies]", "subscript-runtime"),
        dependency_pin(
            &root_manifest,
            "[workspace.dependencies]",
            "subscript-compiler"
        )
    );
    for manifest in [&root_manifest, &archive_manifest] {
        assert!(!manifest.lines().any(|line| {
            let line = line.trim_start();
            line.starts_with("[profile.release") || line.starts_with("profile.release")
        }));
    }
}

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("ship-archives-{}-{timestamp}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn lock_regenerates_byte_for_byte() {
    let root = repository_root();
    let archives = root.join(ARCHIVES);
    let committed = fs::read(archives.join("Cargo.lock")).expect("read archive Cargo.lock");
    let scratch = ScratchDir::new();
    for relative in [
        "Cargo.toml",
        "crates/facade/Cargo.toml",
        "crates/facade/src/lib.rs",
        "crates/ship-archives/Cargo.toml",
        "crates/ship-archives/src/lib.rs",
    ] {
        let path = scratch.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(root.join(relative), path).unwrap();
    }
    let scratch_archives = scratch.0.join(ARCHIVES);
    fs::copy(root.join("Cargo.lock"), scratch_archives.join("Cargo.lock")).unwrap();
    let output = Command::new(env!("CARGO"))
        .current_dir(&scratch_archives)
        .args(["tree", "--offline"])
        .output()
        .unwrap();
    let generated = fs::read(scratch_archives.join("Cargo.lock")).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        generated == committed,
        "archive lock differs; run tools/regen.sh"
    );
}
