use std::path::Path;
use std::process::Command;

use subscript_typegpu_harness::{
    ensure_runtime_staticlib, run_dev_capture_in, run_dev_in, run_on_compiler_stack,
    run_ship_capture_in, run_ship_in, RunFailure,
};

fn check_tier(
    tier: &'static str,
    capture: fn(&Path, &Path) -> Result<Vec<u8>, RunFailure>,
    legacy: fn(&Path, &Path) -> Result<Vec<u8>, String>,
) {
    const CHILD_ENV: &str = "SUBSCRIPT_TYPEGPU_TRAP_OUTPUT_CHILD";
    let Some(with_backend) = std::env::var_os(CHILD_ENV) else {
        let with_backend = crate::differential::backend_is_available();
        let mut child = Command::new(std::env::current_exe().expect("test executable"));
        child
            .args(["--exact", &format!("trap_output::{tier}_captures_stdout")])
            .env(CHILD_ENV, if with_backend { "1" } else { "0" });
        if tier == "ship" {
            child.env(
                subscript_codegen::RUNTIME_STATICLIB_ENV,
                ensure_runtime_staticlib().expect("ship runtime"),
            );
        }
        let output = child.output().expect("run capture test in child process");
        assert!(
            output.status.success(),
            "{tier} child failed with {}\n{}{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        return;
    };

    run_on_compiler_stack(move || {
        let root = crate::repository_root();
        let fixtures = root.join("crates/harness/tests/fixtures/trap-output");
        for (name, stdout, message) in [
            ("bounds.ts", b"before\n".as_slice(), "index-out-of-bounds"),
            (
                "async-bounds.ts",
                b"before await\nafter await\n".as_slice(),
                "index-out-of-bounds",
            ),
            ("rejected.ts", b"".as_slice(), "rejected with"),
        ] {
            let program = fixtures.join(name);
            let failure = capture(&program, &fixtures).expect_err("fixture should fail");
            assert_eq!(failure.stdout, stdout, "{tier} {name} stdout");
            assert!(
                failure.message.contains(message),
                "{tier} {name}: {failure}"
            );
            assert_eq!(
                failure.to_string(),
                failure.message,
                "{tier} {name} display"
            );
            assert_eq!(
                failure.message,
                legacy(&program, &fixtures).expect_err("fixture should fail"),
                "{tier} {name} message",
            );
        }

        if with_backend == "1" {
            let modules = root.join("programs");
            let program = modules.join("b22-first-program.ts");
            let stdout = capture(&program, &modules).expect("capture b22 stdout");
            assert_eq!(stdout, legacy(&program, &modules).expect("run b22"));
            assert_eq!(
                stdout,
                std::fs::read(program.with_extension("expected")).expect("read b22 golden"),
                "{tier} b22 stdout",
            );
        }
    })
    .expect("compiler thread");
}

#[test]
fn dev_captures_stdout() {
    check_tier("dev", run_dev_capture_in, run_dev_in);
}

#[test]
fn ship_captures_stdout() {
    check_tier("ship", run_ship_capture_in, run_ship_in);
}
