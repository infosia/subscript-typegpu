//! Host compilation and target linking of the emitted ship files.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use subscript_codegen::{
    add_c11_optimized_flags, add_executable_output, add_object_directory, host_c_compiler,
    include_directory_arg, tool_output_report, unreferenced_code_removal_arguments,
};
use subscript_typegpu_harness::{
    emit_ship_sources_in, ship_link_inputs_for, ShipEntry, ShipSources,
};

const FIRST_PROGRAM: &str = "b22-first-program.ts";
const FUNCTION: &str = "typegpu_ship_fixture";

pub(super) struct TempDir(pub(super) PathBuf);

impl TempDir {
    pub(super) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = crate::repository_root().join("target").join(format!(
            "ship-sources-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir_all(&path).expect("create ship source directory");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(command: &mut Command) -> Output {
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("run {command:?}: {error}"));
    assert!(
        output.status.success(),
        "{command:?} failed with {}\n{}",
        output.status,
        tool_output_report(&output),
    );
    output
}

pub(super) fn host_triple() -> String {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = run(Command::new(rustc).arg("-vV"));
    String::from_utf8(output.stdout)
        .expect("rustc version is UTF-8")
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .expect("rustc host triple")
        .to_owned()
}

pub(super) fn compile_and_run(
    sources: &ShipSources,
    link_inputs: &[String],
    entry: ShipEntry<'_>,
) -> Output {
    let directory = &sources.include_dir;
    let exe = directory.join(format!("ship{}", std::env::consts::EXE_SUFFIX));
    let compiler = host_c_compiler().expect("host C compiler");
    let style = compiler.style();
    let mut command = compiler.command();
    add_c11_optimized_flags(&mut command, style);
    add_object_directory(&mut command, directory, style);
    command
        .arg(include_directory_arg(style, directory))
        .args(&sources.c_files);
    if let ShipEntry::Function(name) = entry {
        let caller = directory.join("caller.c");
        fs::write(
            &caller,
            format!("int {name}(void);\nint main(void) {{ return {name}(); }}\n"),
        )
        .expect("write C caller");
        command.arg(caller);
    }
    command.args(link_inputs);
    add_executable_output(&mut command, &exe, style);
    command.args(unreferenced_code_removal_arguments(style));
    run(&mut command);
    run(&mut Command::new(exe))
}

pub(super) fn run_function(program: &Path, modules: &Path, link_inputs: &[String]) -> Vec<u8> {
    let directory = TempDir::new();
    let entry = ShipEntry::Function(FUNCTION);
    let sources = emit_ship_sources_in(program, modules, &directory.0, entry)
        .unwrap_or_else(|error| panic!("emit {}: {error}", program.display()));
    compile_and_run(&sources, link_inputs, entry).stdout
}

fn check_written_files(sources: &ShipSources, root: &Path, out_dir: &Path) {
    assert_eq!(sources.include_dir, out_dir);
    assert_eq!(
        sources.c_files.as_slice(),
        [out_dir.join("program.c"), out_dir.join("entry.c")],
    );
    let mut written = sources.files.clone();
    written.sort();
    assert_eq!(
        written,
        [
            "entry.c",
            "program.alloc.h",
            "program.c",
            "program.h",
            "subscript-typegpu.h"
        ]
        .map(|name| out_dir.join(name)),
    );
    let mut actual = fs::read_dir(out_dir)
        .expect("read ship source directory")
        .map(|entry| entry.expect("read ship source entry").path())
        .collect::<Vec<_>>();
    actual.sort();
    assert_eq!(actual, written);
    let root = root.to_str().expect("UTF-8 repository path");
    let home_var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = std::env::var(home_var).ok().filter(|path| !path.is_empty());
    for path in written {
        let source = fs::read_to_string(&path).expect("read emitted ship file");
        for forbidden in [root].into_iter().chain(home.as_deref()) {
            assert!(
                !source.contains(forbidden),
                "{} contains {forbidden:?}",
                path.display(),
            );
        }
        for include in source.lines().filter_map(|line| {
            line.trim_start()
                .strip_prefix("#include")?
                .trim_start()
                .strip_prefix('"')
        }) {
            let (name, _) = include.split_once('"').expect("closed include name");
            let included = out_dir.join(name);
            assert_eq!(included.parent(), Some(out_dir), "{name}");
            assert!(included.is_file(), "{} includes {name}", path.display());
        }
    }
}

#[test]
fn emitted_entries_match_ship_stdout() {
    if !crate::differential::backend_is_available() {
        return;
    }
    let root = crate::repository_root();
    let link_inputs = ship_link_inputs_for(&host_triple()).expect("host ship link inputs");
    for name in [
        FIRST_PROGRAM,
        "b40-tiled-discovery.ts",
        "b42-class-names.ts",
    ] {
        let program = root.join("programs").join(name);
        let modules = subscript_typegpu_gen::entry_directory(&program);
        let expected = run(
            Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-harness"))
                .arg("ship")
                .arg(&program)
                .arg("--modules")
                .arg(modules),
        )
        .stdout;
        for entry in [ShipEntry::Main, ShipEntry::Function(FUNCTION)] {
            let directory = TempDir::new();
            let sources = emit_ship_sources_in(&program, modules, &directory.0, entry)
                .unwrap_or_else(|error| panic!("emit {name}: {error}"));
            check_written_files(&sources, &root, &directory.0);
            let stdout = compile_and_run(&sources, &link_inputs, entry).stdout;
            assert_eq!(stdout, expected, "{name}, {entry:?}");
        }
    }
}

#[test]
fn emitted_entries_reject_reserved_function_names() {
    let program = crate::repository_root()
        .join("programs")
        .join(FIRST_PROGRAM);
    let modules = subscript_typegpu_gen::entry_directory(&program);
    let directory = TempDir::new();
    for name in [
        "call_script_entry",
        "write_stdout_line",
        "subscript_typegpu_ship_fixture",
    ] {
        let error =
            emit_ship_sources_in(&program, modules, &directory.0, ShipEntry::Function(name))
                .expect_err("reserved function name");
        assert!(error.contains(name), "{error}");
    }
    assert!(!directory.0.join("entry.c").exists());
}

#[test]
fn ship_link_inputs_report_missing_rust_target() {
    let error = ship_link_inputs_for("no-such-triple").expect_err("Rust target is unavailable");
    assert!(error.contains("no-such-triple"), "{error}");
    assert!(
        error.contains("rustup target add no-such-triple"),
        "{error}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn ship_sources_and_archives_target_ios() {
    let triple = "aarch64-apple-ios";
    let inputs = ship_link_inputs_for(triple).expect("iOS ship link inputs");
    let archives = inputs
        .iter()
        .filter(|input| input.ends_with(".a"))
        .collect::<Vec<_>>();
    assert_eq!(archives.len(), 2);
    let lease_directory = Path::new("link-archives").join(triple);
    for archive in archives {
        assert!(
            Path::new(archive)
                .ancestors()
                .nth(2)
                .is_some_and(|directory| directory.ends_with(&lease_directory)),
            "{archive} is outside the {triple} lease directory",
        );
        let archs = run(Command::new("lipo").arg("-archs").arg(archive));
        assert_eq!(
            String::from_utf8_lossy(&archs.stdout).trim(),
            "arm64",
            "{archive}"
        );
        let headers = run(Command::new("otool").arg("-l").arg(archive));
        let headers = String::from_utf8_lossy(&headers.stdout);
        // Older iOS deployment targets use LC_VERSION_MIN_IPHONEOS.
        let mut versions = headers.lines().map(str::trim).filter(|line| {
            line.starts_with("platform ") || line.starts_with("cmd LC_VERSION_MIN_")
        });
        let is_ios = |line: &str| {
            line.split_whitespace().eq(["platform", "2"]) || line == "cmd LC_VERSION_MIN_IPHONEOS"
        };
        assert!(
            versions.next().is_some_and(is_ios) && versions.all(is_ios),
            "{archive} has missing or non-iOS build versions",
        );
    }

    let program = crate::repository_root()
        .join("programs")
        .join(FIRST_PROGRAM);
    let modules = subscript_typegpu_gen::entry_directory(&program);
    let directory = TempDir::new();
    let sources = emit_ship_sources_in(&program, modules, &directory.0, ShipEntry::Main)
        .expect("emit iOS ship sources");
    for file in &sources.c_files {
        run(Command::new("xcrun")
            .args([
                "--sdk",
                "iphoneos",
                "clang",
                "-target",
                "arm64-apple-ios",
                "-std=c11",
                "-c",
                "-I",
            ])
            .arg(&sources.include_dir)
            .arg(file)
            .arg("-o")
            .arg(file.with_extension("o")));
    }
}
