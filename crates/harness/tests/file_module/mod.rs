use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use subscript_codegen::{NativeLibrary, HOST_HEADER_C, RUNTIME_STATICLIB_ENV};
use subscript_runtime::{context::CompletionEndpoint, ffi, Context};
use subscript_typegpu_harness as harness;
use subscript_typegpu_harness::{FileProvider, ProgramConfig, ShipEntry};

use crate::ship_sources::{compile_and_run, host_triple, TempDir};

const MODULES: &[&str] = &["node:fs/promises"];
const DISABLED: &str = "error[S100]: enable this module with --enable-module node:fs/promises";
const NO_PROVIDER: &[u8] = b"missing file provider\n";
const HOOK: &str = "install_fixture_files";
const ENTRY: &str = "file_fixture_main";

fn fixtures() -> PathBuf {
    crate::repository_root().join("crates/harness/tests/fixtures/file-module")
}

fn enabled() -> ProgramConfig<'static> {
    ProgramConfig::default().with_enabled_modules(MODULES)
}

fn dev_config() -> ProgramConfig<'static> {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    let mut provider = FileProvider::default();
    provider.userdata = std::ptr::from_ref(ROOT.get_or_init(fixtures))
        .cast_mut()
        .cast();
    provider.read = Some(read_fixture);
    // SAFETY: The root has static lifetime. The callback reads it on the context owner thread.
    unsafe { enabled().with_file_provider(provider) }
}

unsafe extern "C" fn read_fixture(
    ctx: *mut Context,
    userdata: *mut c_void,
    path: *const u8,
    length: usize,
    form: u32,
    endpoint: CompletionEndpoint,
) {
    // SAFETY: The runtime lends the path bytes for this call. The root has static lifetime.
    let path = unsafe { std::slice::from_raw_parts(path, length) };
    let root = unsafe { &*userdata.cast::<PathBuf>() };
    if form == 1 && path == b"tiny.txt" {
        if let Ok(bytes) = fs::read(root.join("tiny.txt")) {
            // SAFETY: This call completes the live endpoint on its owner thread.
            unsafe { ffi::subscript_rt_complete_bytes(ctx, endpoint, bytes.as_ptr(), bytes.len()) };
            return;
        }
    }
    let error = b"fixture read failed";
    // SAFETY: This call completes the live endpoint on its owner thread.
    unsafe { ffi::subscript_rt_complete_error(ctx, endpoint, error.as_ptr().cast(), error.len()) };
}

fn write_hook(root: &Path, directory: &Path) -> PathBuf {
    use std::fmt::Write as _;

    let mut c_root = String::new();
    for byte in root.to_str().expect("UTF-8 fixture root").bytes() {
        write!(c_root, "\\{byte:03o}").expect("escape C string byte");
    }
    let source = directory.join("hook.c");
    let body = r#"
#include "subscript_runtime.h"
#include <stdio.h>
#include <string.h>

static void read_fixture(subscript_rt_context *ctx, void *userdata,
                         const uint8_t *path, size_t length, uint32_t form,
                         subscript_rt_completion endpoint) {
    if (form == 1 && length == 8 && memcmp(path, "tiny.txt", length) == 0) {
        char filename[sizeof("FIXTURE_ROOT/tiny.txt")];
        snprintf(filename, sizeof(filename), "%s/%.*s", (const char *)userdata,
                 (int)length, (const char *)path);
        FILE *file = fopen(filename, "rb");
        if (file != NULL) {
            uint8_t bytes[8];
            size_t count = fread(bytes, 1, sizeof(bytes), file);
            int ok = feof(file) && !ferror(file);
            fclose(file);
            if (ok) {
                subscript_rt_complete_bytes(ctx, endpoint, bytes, count);
                return;
            }
        }
    }
    const char error[] = "fixture read failed";
    subscript_rt_complete_error(ctx, endpoint, error, sizeof(error) - 1);
}

void FIXTURE_HOOK(subscript_rt_context *ctx) {
    static char root[] = "FIXTURE_ROOT";
    subscript_rt_file_provider provider = { sizeof(provider), root, read_fixture, NULL };
    fputs("fixture provider installed\n", stderr);
    subscript_rt_ctx_set_file_provider(ctx, &provider);
}
"#;
    fs::write(directory.join("subscript_runtime.h"), HOST_HEADER_C).expect("write runtime header");
    fs::write(
        &source,
        body.replace("FIXTURE_ROOT", &c_root)
            .replace("FIXTURE_HOOK", HOOK),
    )
    .expect("write C hook");
    source
}

fn assert_error(error: impl std::fmt::Display, expected: &str) {
    let message = error.to_string();
    assert!(message.contains(expected), "{message}");
}

#[test]
fn generator_and_dev_use_enabled_modules_and_provider() {
    harness::run_on_compiler_stack(|| {
        let root = fixtures();
        let program = root.join("probe.ts");
        let library = crate::repository_root().join("lib");
        let out = TempDir::new();
        let files = subscript_typegpu_gen::load_program_files_in(&library, &program, &root)
            .expect("load file module fixture");
        for result in [
            subscript_typegpu_gen::program_support(&files).map(drop),
            subscript_typegpu_gen::generate(&files).map(drop),
        ] {
            let diagnostics = result.expect_err("module is disabled by default");
            assert_error(
                subscript_compiler::render_diagnostics(&files, &diagnostics),
                DISABLED,
            );
        }
        assert_error(
            subscript_typegpu_gen::generate_files_in(&library, &program, &root)
                .map(drop)
                .expect_err("module is disabled by default"),
            DISABLED,
        );
        assert!(
            !subscript_typegpu_gen::program_support_with_modules(&files, MODULES)
                .expect("generate program support with file module")
                .is_empty()
        );
        assert_eq!(
            subscript_typegpu_gen::generate_with_modules(&files, MODULES)
                .expect("discover pipeline with file module")
                .pipelines
                .len(),
            1
        );

        for result in [
            harness::program_files_in(&program, &root).map(drop),
            harness::generated_wgsl_in(&program, &root).map(drop),
            harness::run_dev_in(&program, &root).map(drop),
            harness::run_dev_capture_in(&program, &root)
                .map(drop)
                .map_err(|error| error.to_string()),
            harness::load_program_in(&program, &root)
                .map(drop)
                .map_err(|error| error.to_string()),
            harness::load_program_with_exports_in(&program, &root)
                .map(drop)
                .map_err(|error| error.to_string()),
            harness::emit_ship_sources_in(&program, &root, &out.0, ShipEntry::Main).map(drop),
        ] {
            assert_error(result.expect_err("module is disabled by default"), DISABLED);
        }

        assert_eq!(
            fs::read(root.join("tiny.txt")).expect("read fixture bytes"),
            b"forest\n"
        );
        let config = dev_config();
        let check_config = config.with_pre_init_hook("invalid hook");
        harness::program_files_configured_in(&program, &root, check_config)
            .expect("prepare configured program");
        let wgsl = harness::generated_wgsl_configured_in(&program, &root, check_config)
            .expect("generate configured WGSL");
        assert_eq!(wgsl.len(), 1);
        assert_eq!(
            wgsl,
            subscript_typegpu_gen::generate_files_with_modules_in(
                &library, &program, &root, MODULES
            )
            .expect("check configured program and support")
            .wgsl,
        );

        assert_eq!(
            harness::run_dev_configured_in(&program, &root, config).expect("read on dev"),
            b"7\n"
        );
        assert_eq!(
            harness::run_dev_capture_configured_in(&program, &root, config)
                .expect("capture dev read"),
            b"7\n"
        );
        let (mut session, exports) =
            harness::load_program_with_exports_configured_in(&program, &root, config)
                .expect("load configured dev exports");
        assert_eq!(exports, ["main"]);
        session.call_export("main").expect("call main");
        while session.async_pending() != 0 {
            session.async_step().expect("complete dev read");
        }
        assert_eq!(session.take_output(), b"7\n");
        assert_eq!(
            harness::run_dev_configured_in(&root.join("catch.ts"), &root, enabled())
                .expect("catch missing dev provider"),
            NO_PROVIDER
        );
    })
    .expect("compiler thread");
}

#[test]
fn ship_run_uses_enabled_modules_and_hook() {
    if std::env::var_os("SUBSCRIPT_TYPEGPU_FILE_MODULE_CHILD").is_none() {
        let runtime = harness::ensure_runtime_staticlib().expect("ship runtime");
        let output = Command::new(std::env::current_exe().expect("test executable"))
            .args([
                "--exact",
                "file_module::ship_run_uses_enabled_modules_and_hook",
                "--nocapture",
            ])
            .env("SUBSCRIPT_TYPEGPU_FILE_MODULE_CHILD", "1")
            .env(RUNTIME_STATICLIB_ENV, runtime)
            .output()
            .expect("run ship test in child process");
        assert!(
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
            "{}",
            subscript_codegen::tool_output_report(&output)
        );
        return;
    }

    harness::run_on_compiler_stack(|| {
        let root = fixtures();
        let program = root.join("probe.ts");
        assert_error(
            harness::run_ship_in(&program, &root).expect_err("disabled ship module"),
            DISABLED,
        );
        assert_error(
            harness::run_ship_capture_in(&program, &root).expect_err("disabled ship module"),
            DISABLED,
        );

        let out = TempDir::new();
        let hook = write_hook(&root, &out.0);
        // SAFETY: The library supplies only C source. It registers no JIT address.
        let libraries = [unsafe { NativeLibrary::new(vec![out.0.clone()], vec![hook], vec![]) }];
        let config = enabled()
            .with_native_libraries(&libraries)
            .with_pre_init_hook(HOOK);
        assert_eq!(
            harness::run_ship_configured_in(&program, &root, config).expect("read on ship"),
            b"7\n"
        );
        assert_eq!(
            harness::run_ship_capture_configured_in(&program, &root, config)
                .expect("capture ship read"),
            b"7\n"
        );
        assert_eq!(
            harness::run_ship_configured_in(&root.join("catch.ts"), &root, enabled())
                .expect("catch missing ship provider"),
            NO_PROVIDER
        );
    })
    .expect("compiler thread");
}

#[test]
fn emitted_entries_install_provider_once_before_initialization() {
    let root = fixtures();
    let program = root.join("probe.ts");
    let archives = harness::ship_link_inputs_for(&host_triple()).expect("host ship link inputs");
    for entry in [ShipEntry::Main, ShipEntry::Function(ENTRY)] {
        let out = TempDir::new();
        let config = enabled().with_pre_init_hook(HOOK);
        let sources =
            harness::emit_ship_sources_configured_in(&program, &root, &out.0, entry, config)
                .expect("emit configured ship sources");
        let hook = write_hook(&root, &out.0);
        let mut inputs = vec![hook.to_str().expect("UTF-8 hook path").to_owned()];
        inputs.extend_from_slice(&archives);
        let output = compile_and_run(&sources, &inputs, entry);
        assert_eq!(String::from_utf8_lossy(&output.stdout), "7\n", "{entry:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            stderr
                .lines()
                .filter(|line| *line == "fixture provider installed")
                .count(),
            1,
            "{entry:?}: {stderr}"
        );

        let source = fs::read_to_string(out.0.join("entry.c")).expect("read emitted entry");
        assert!(source.contains(&format!("extern void subscript_kick_async_exports(subscript_rt_context *ctx);\nextern void {HOOK}(subscript_rt_context *ctx);\n")));
        assert!(source.contains(&format!(
            "    {HOOK}(ctx);\n    call_script_entry(ctx, subscript_init);\n"
        )));
    }
}

#[test]
fn invalid_configuration_fails_before_loading() {
    let root = fixtures();
    let missing = root.join("missing.ts");
    let out = TempDir::new();
    let dev_hook = enabled().with_pre_init_hook(HOOK);
    for result in [
        harness::load_program_configured_in(&missing, &root, dev_hook)
            .map(drop)
            .map_err(|error| error.to_string()),
        harness::load_program_with_exports_configured_in(&missing, &root, dev_hook)
            .map(drop)
            .map_err(|error| error.to_string()),
        harness::run_dev_configured_in(&missing, &root, dev_hook).map(drop),
        harness::run_dev_capture_configured_in(&missing, &root, dev_hook)
            .map(drop)
            .map_err(|error| error.to_string()),
    ] {
        assert_error(result.expect_err("dev hook"), "pre_init_hook");
    }

    let provider = dev_config();
    assert_error(
        harness::run_ship_configured_in(&missing, &root, provider).expect_err("ship provider"),
        "file provider",
    );
    assert_error(
        harness::run_ship_capture_configured_in(&missing, &root, provider)
            .expect_err("ship capture provider"),
        "file provider",
    );
    assert_error(
        harness::emit_ship_sources_configured_in(
            &missing,
            &root,
            &out.0,
            ShipEntry::Main,
            provider,
        )
        .expect_err("emitted provider"),
        "file provider",
    );

    for name in [
        "",
        "has-dash",
        "switch",
        "main",
        "call_script_entry",
        "write_stdout_line",
        "subscript_hook",
        "ctx",
        "len",
    ] {
        let invalid = enabled().with_pre_init_hook(name);
        assert_error(
            harness::run_ship_configured_in(&missing, &root, invalid)
                .expect_err("invalid ship hook"),
            "invalid pre_init_hook",
        );
        assert_error(
            harness::run_ship_capture_configured_in(&missing, &root, invalid)
                .expect_err("invalid ship capture hook"),
            "invalid pre_init_hook",
        );
        for entry in [ShipEntry::Main, ShipEntry::Function(ENTRY)] {
            assert_error(
                harness::emit_ship_sources_configured_in(&missing, &root, &out.0, entry, invalid)
                    .expect_err("invalid emitted hook"),
                "invalid pre_init_hook",
            );
        }
    }
    assert_error(
        harness::emit_ship_sources_configured_in(
            &missing,
            &root,
            &out.0,
            ShipEntry::Function(HOOK),
            dev_hook,
        )
        .expect_err("hook and entry name collision"),
        "must differ",
    );
    assert!(!out.0.join("entry.c").exists());
}
