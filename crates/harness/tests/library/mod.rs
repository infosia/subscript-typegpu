fn run(source: &str) -> Vec<u8> {
    let directory =
        std::env::temp_dir().join(format!("subscript-typegpu-library-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("create library test directory");
    let program = directory.join("library-host.ts");
    std::fs::write(&program, source).expect("write library test program");
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-harness"))
        .arg("dev")
        .arg(&program)
        .output()
        .expect("spawn library test program");
    assert!(
        result.status.success(),
        "library test program: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = result.stdout;
    std::fs::remove_file(&program).expect("remove library test program");
    std::fs::remove_dir(&directory).expect("remove library test directory");
    output
}

#[test]
fn every_k11_free_function_matches_its_host_definition() {
    let output = run(r#"
import { clamp, fract, mix, sign, smoothstep, step } from "./typegpu-types";
export function main(): void {
  print(`clamp=${clamp(2.0, 0.0, 1.0)}`);
  print(`mix=${mix(0.0, 10.0, 0.5)}`);
  print(`step=${step(1.0, 2.0)}`);
  print(`smoothstep=${smoothstep(0.0, 1.0, 0.5)}`);
  print(`fract=${fract(1.25)}`);
  print(`sign=${sign(-2.0)}`);
}
"#);
    assert_eq!(
        output,
        b"clamp=1\nmix=5\nstep=1\nsmoothstep=0.5\nfract=0.25\nsign=-1\n"
    );
}

#[test]
fn module_paths_run_on_both_tiers() {
    let fixtures = crate::repository_root().join("crates/harness/tests/fixtures/app-modules");
    for (entry, expected) in [("nested.ts", "4,8\n"), ("sub/main.ts", "7\n")] {
        let entry = fixtures.join(entry);
        for tier in ["dev", "ship"] {
            let run = std::process::Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-harness"))
                .arg(tier)
                .arg(&entry)
                .output()
                .expect("run module fixture");
            assert!(
                run.status.success(),
                "{} {tier}: {}",
                entry.display(),
                String::from_utf8_lossy(&run.stderr)
            );
            assert_eq!(
                run.stdout,
                expected.as_bytes(),
                "{} {tier}",
                entry.display()
            );
        }
    }
}

#[test]
fn outside_fixture_uses_one_root_for_all_sources() {
    let entry =
        crate::repository_root().join("crates/harness/tests/fixtures/app-modules/sub/main.ts");
    let files = subscript_typegpu_harness::program_files(&entry).expect("load fixture");
    let names: Vec<_> = files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "sub/subscript-typegpu.generated.d.ts",
            "sub/wire-enum-aliases.generated.d.ts",
            "sub/webgpu.ts",
            "sub/typegpu-types.ts",
            "sub/typegpu.ts",
            "shared/x.ts",
            "sub/main.ts",
            "sub/main.typegpu.ts",
        ]
    );
}

pub(super) fn shared_library() -> std::path::PathBuf {
    crate::repository_root().join("crates/harness/tests/fixtures/shared-library")
}

pub(super) const DRAW_ENTRIES: [&str; 2] = ["fixtures/x.ts", "app/main.ts"];

#[test]
fn module_directory_compiles_shared_entries() {
    subscript_typegpu_harness::run_on_compiler_stack(|| {
        let modules = shared_library();
        for relative in DRAW_ENTRIES.into_iter().chain(["app/bare.ts"]) {
            let entry = modules.join(relative);
            let files = subscript_typegpu_harness::program_files_in(&entry, &modules)
                .unwrap_or_else(|error| panic!("{relative}: {error}"));
            assert!(
                files.iter().all(|file| file.name != "typegpu-ui.ts"),
                "{relative} unexpectedly loaded typegpu-ui"
            );
            let names: Vec<_> = files
                .iter()
                .take_while(|file| !file.entry)
                .map(|file| file.name.as_str())
                .collect();
            let mut expected = vec![
                "subscript-typegpu.generated.d.ts",
                "wire-enum-aliases.generated.d.ts",
                "webgpu.ts",
                "typegpu-types.ts",
                "typegpu.ts",
            ];
            if relative != "app/bare.ts" {
                expected.extend(["lib/unlit.ts", "lib/a/n.ts"]);
            }
            assert_eq!(names, expected, "{relative}");
            let entry_names: Vec<_> = files
                .iter()
                .filter(|file| file.entry)
                .map(|file| file.name.as_str())
                .collect();
            assert_eq!(entry_names, [relative]);
            let _session = subscript_codegen::ReloadSession::new_with_native_libraries(
                &files,
                &[subscript_typegpu_harness::facade_library()],
            )
            .unwrap_or_else(|error| panic!("compile {relative}: {error}"));
        }
    })
    .expect("compiler thread");
}

#[test]
fn module_directory_shares_generated_files() {
    subscript_typegpu_harness::run_on_compiler_stack(|| {
        let modules = shared_library();
        let library = crate::repository_root().join("lib");
        let outputs = DRAW_ENTRIES.map(|relative| {
            let entry = modules.join(relative);
            let wgsl = subscript_typegpu_harness::generated_wgsl_in(&entry, &modules)
                .expect("generate WGSL");
            assert_eq!(wgsl.len(), 1);
            assert_eq!(wgsl[0].0, std::path::Path::new("lib/unlit.surface.wgsl"));
            let generated = subscript_typegpu_gen::generate_files_in(&library, &entry, &modules)
                .expect("generate CLI files");
            assert_eq!(wgsl, generated.wgsl);
            let (_, support) = generated
                .support
                .into_iter()
                .find(|(path, _)| path == std::path::Path::new("lib/unlit.typegpu.ts"))
                .expect("library support");
            assert!(support.contains("from \"../typegpu\""), "{support}");
            (wgsl, support)
        });
        assert_eq!(outputs[0], outputs[1]);
    })
    .expect("compiler thread");
}

#[test]
fn module_directory_reports_missing_import() {
    let modules = shared_library();
    let error =
        subscript_typegpu_harness::program_files_in(&modules.join("app/missing.ts"), &modules)
            .expect_err("missing import");
    assert!(
        error.contains("error[S100]")
            && error.contains("app/missing.ts:1:")
            && error.contains("../lib/missing"),
        "{error}"
    );
}

#[test]
fn module_directory_must_exist_and_be_a_directory() {
    let modules = shared_library();
    let entry = modules.join("app/bare.ts");
    for invalid in [modules.join("absent-directory"), entry.clone()] {
        let error = subscript_typegpu_gen::load_program_files_in(
            &crate::repository_root().join("lib"),
            &entry,
            &invalid,
        )
        .expect_err("invalid module directory")
        .to_string();
        assert!(error.contains(invalid.to_str().unwrap()), "{error}");
    }
}

#[test]
fn module_directory_runs_bare_entry() {
    subscript_typegpu_harness::run_on_compiler_stack(|| {
        let modules = shared_library();
        let entry = modules.join("app/bare.ts");
        let _session =
            subscript_typegpu_harness::load_program_in(&entry, &modules).expect("load dev session");
        assert_eq!(
            subscript_typegpu_harness::run_dev_in(&entry, &modules).expect("run dev"),
            b"bare=7\n"
        );
    })
    .expect("compiler thread");
}

#[test]
fn module_directory_loads_host_exports() {
    subscript_typegpu_harness::run_on_compiler_stack(|| {
        let modules = shared_library();
        let (_session, exports) = subscript_typegpu_harness::load_program_with_exports_in(
            &modules.join("app/bare.ts"),
            &modules,
        )
        .expect("load bare entry and its exports");
        assert_eq!(exports, ["main"]);
    })
    .expect("compiler thread");
}

#[test]
fn module_directory_runs_dev_with_coverage() {
    subscript_typegpu_harness::run_on_compiler_stack(|| {
        let modules = shared_library();
        let (output, reached) = subscript_typegpu_harness::run_dev_with_coverage_in(
            &modules.join("app/bare.ts"),
            &modules,
        )
        .expect("run bare entry with coverage");
        assert_eq!(output, b"bare=7\n");
        assert!(!reached.is_empty(), "expected a reached facade export");
    })
    .expect("compiler thread");
}

#[test]
fn module_directory_runs_ship_entry() {
    // Supply the runtime archive to this test in its own process.
    if std::env::var_os(subscript_codegen::RUNTIME_STATICLIB_ENV).is_none() {
        let runtime = subscript_typegpu_harness::ensure_runtime_staticlib().expect("ship runtime");
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "library::module_directory_runs_ship_entry"])
            .env(subscript_codegen::RUNTIME_STATICLIB_ENV, runtime)
            .output()
            .expect("run ship test");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
        return;
    }
    subscript_typegpu_harness::run_on_compiler_stack(|| {
        let modules = shared_library();
        assert_eq!(
            subscript_typegpu_harness::run_ship_in(&modules.join("app/bare.ts"), &modules)
                .expect("run ship"),
            b"bare=7\n"
        );
    })
    .expect("compiler thread");
}

#[test]
fn module_directory_harness_option() {
    let modules = shared_library();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-harness"))
        .arg("dev")
        .arg(modules.join("app/bare.ts"))
        .arg("--modules")
        .arg(&modules)
        .output()
        .expect("run harness");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.stdout, b"bare=7\n");
}
