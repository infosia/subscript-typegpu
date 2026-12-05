#[test]
fn module_directory_option_reaches_the_window_loader() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let fixture = root.join("crates/harness/tests/fixtures/shared-library");
    let invalid = fixture.join("absent-directory");
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-window"))
        .arg(fixture.join("app/bare.ts"))
        .args(["--frames", "1"])
        .arg("--modules")
        .arg(&invalid)
        .output()
        .expect("start window host");
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains(invalid.to_str().unwrap()), "{stderr}");
}
