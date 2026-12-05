use std::path::Path;
use std::process::Command;

use crate::support::{self, TempDir};

#[test]
fn generate_files_returns_output_paths_and_reports_rejection() {
    let root = support::root();
    let library = root.join("lib");
    let program = root.join("programs/b02-vecadd.ts");
    let files = subscript_typegpu_gen::generate_files(&library, &program).expect("generate vecadd");
    assert_eq!(files.support[0].0, Path::new("b02-vecadd.typegpu.ts"));
    assert_eq!(files.wgsl[0].0, Path::new("b02-vecadd.vecAdd.wgsl"));

    let fixture = root.join("crates/typegpu-gen/tests/fixtures/reject/k1-not-named.ts");
    let error = subscript_typegpu_gen::generate_files(&library, &fixture)
        .expect_err("generator must reject the unnamed kernel");
    assert!(error.contains(": K1:"), "{error}");
}

#[test]
fn cli_writes_the_same_support_and_wgsl_as_the_library_for_every_program() {
    let root = support::root();
    let output = TempDir::new("programs");
    let directory = root.join("programs");
    let mut programs = std::fs::read_dir(&directory)
        .expect("read programs")
        .map(|entry| entry.expect("program entry").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    matches!(name.as_bytes().first(), Some(b'b' | b'x')) && name.ends_with(".ts")
                })
        })
        .collect::<Vec<_>>();
    programs.sort();
    assert!(!programs.is_empty(), "no b/x programs");
    for program in programs {
        let result = Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-gen"))
            .arg("gen")
            .arg(&program)
            .arg("--lib")
            .arg(root.join("lib"))
            .arg("-o")
            .arg(&output.0)
            .output()
            .expect("run generator CLI");
        assert!(
            result.status.success(),
            "generator CLI failed for {}:\n{}",
            program.display(),
            String::from_utf8_lossy(&result.stderr)
        );
        let stem = program
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("program stem");
        let generated = subscript_typegpu_gen::generate(&support::program_files(&program))
            .unwrap_or_else(|diagnostics| panic!("generate {stem} in memory: {diagnostics:?}"));
        for pipeline in &generated.compute_pipelines {
            assert!(
                generated
                    .application_support
                    .get(&pipeline.declaration.module)
                    .unwrap_or(&generated.support_module)
                    .contains(&format!(
                        "export const {name}_HOST_RUNNABLE: boolean = {expected_host_runnable};",
                        name = pipeline.declaration.name,
                        expected_host_runnable = pipeline.host_runnable,
                    )),
                "{stem}.{} has no matching host-runnable constant:\n{}",
                pipeline.declaration.name,
                generated.support_module,
            );
        }
        assert_eq!(
            support::read(&output.0.join(format!("{stem}.typegpu.ts"))),
            generated.support_module,
            "{stem} support module"
        );
        for (pipeline, wgsl) in generated.pipelines {
            assert_eq!(
                support::read(&output.0.join(pipeline.wgsl_path())),
                wgsl,
                "{}",
                pipeline.wgsl_path()
            );
        }
    }
}

#[test]
fn gen_rejects_uninferrable_create_buffer() {
    let root = support::root();
    let scratch = TempDir::new("inference");
    let source = support::read(&root.join("programs/b05-buffer.ts")).replacen(
        "using source: Buffer<Particle> = createBuffer(",
        "using source = createBuffer(",
        1,
    );
    let program = scratch.0.join("b05-buffer.ts");
    std::fs::write(&program, source).expect("write invalid buffer program");
    let output = scratch.0.join("output");
    let result = Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-gen"))
        .arg("gen")
        .arg(&program)
        .arg("--lib")
        .arg(root.join("lib"))
        .arg("-o")
        .arg(&output)
        .output()
        .expect("run generator CLI");
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("S100")
            && stderr.contains("cannot infer type parameter `T`")
            && stderr.contains("no candidate"),
        "{stderr}"
    );
    assert!(!output.exists(), "invalid program produced output");
}

#[test]
fn moved_entry_writes_support_and_wgsl_in_its_directory() {
    let root = support::root();
    let scratch = TempDir::new("cli-paths");
    let entry = root.join("crates/typegpu-gen/tests/fixtures/module-paths/sub/render.ts");
    let output = Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-gen"))
        .arg("gen")
        .arg(&entry)
        .arg("--lib")
        .arg(root.join("lib"))
        .arg("-o")
        .arg(&scratch.0)
        .output()
        .expect("run generator CLI");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let generated = subscript_typegpu_gen::generate(&support::program_files(&entry))
        .expect("generate render fixture");
    assert_eq!(
        support::read(&scratch.0.join("sub/render.typegpu.ts")),
        generated.support_module
    );
    assert_eq!(
        support::read(&scratch.0.join("sub/render.tri.wgsl")),
        generated.pipelines[0].1
    );
}

#[test]
fn entry_without_ts_suffix_reports_usage() {
    let scratch = TempDir::new("cli-suffix");
    let entry = scratch.write("main", "export function main(): void {}");
    let result = Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-gen"))
        .arg("gen")
        .arg(entry)
        .arg("--lib")
        .arg(support::root().join("lib"))
        .arg("-o")
        .arg(&scratch.0)
        .output()
        .expect("run generator CLI");
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).starts_with("usage:"));
}

#[test]
fn module_directory_cli_option() {
    let root = support::root();
    let modules = root.join("crates/harness/tests/fixtures/shared-library");
    let output = TempDir::new("cli-modules");
    let result = Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-gen"))
        .arg("gen")
        .arg(modules.join("app/main.ts"))
        .arg("--lib")
        .arg(root.join("lib"))
        .arg("-o")
        .arg(&output.0)
        .arg("--modules")
        .arg(&modules)
        .output()
        .expect("generate with module directory");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output.0.join("lib/unlit.surface.wgsl").is_file());
    assert!(support::read(&output.0.join("lib/unlit.typegpu.ts")).contains("from \"../typegpu\""));
}
