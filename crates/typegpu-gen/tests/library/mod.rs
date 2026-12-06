use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use subscript_compiler::SourceFile;
use subscript_typegpu_gen::{load_program_files, LibraryLoadError};

use crate::support::{self, TempDir};

#[test]
fn application_dependencies_follow_libraries_and_precede_their_importers() {
    let directory = TempDir::new("app-order");
    std::fs::create_dir_all(directory.0.join("app/sub")).expect("create module directory");
    let entry = directory.write(
        "app/main.ts",
        r#"
        import { tile } from "./sub/tile";
        import { size } from "./sub/../size.ts";
    "#,
    );
    directory.write(
        "app/sub/tile.ts",
        r#"
        import { UiContext } from "../typegpu-ui.ts";
        import { size } from "../size";
        import { tile_ENTRY } from "../main.typegpu";
        import { MutStorage } from "../typegpu";
    "#,
    );
    directory.write("app/size.ts", r#"import { width } from "../width";"#);
    directory.write("width.ts", r#"import { unit } from "./unit";"#);
    directory.write("unit.ts", "");
    for name in ["typegpu.ts", "typegpu-ui.ts", "main.typegpu.ts"] {
        std::fs::write(directory.0.join("app").join(name), [0xff])
            .expect("write invalid source text");
    }
    let files = load_program_files(&support::root().join("lib"), &entry)
        .expect("load the registered UI module and skip the support file on disk");
    assert_eq!(
        files
            .iter()
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        [
            "app/subscript-typegpu.generated.d.ts",
            "app/wire-enum-aliases.generated.d.ts",
            "app/webgpu.ts",
            "app/typegpu-types.ts",
            "app/typegpu.ts",
            "app/typegpu-ui-atlas.generated.ts",
            "app/typegpu-ui.ts",
            "unit.ts",
            "width.ts",
            "app/size.ts",
            "app/sub/tile.ts",
            "app/main.ts",
        ]
    );
    assert_eq!(
        files
            .iter()
            .filter(|file| file.entry)
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        ["app/main.ts"]
    );
}

#[test]
fn outside_module_reaches_the_entry_once() {
    let directory = TempDir::new("outside-cycle");
    for name in ["sub", "shared"] {
        std::fs::create_dir(directory.0.join(name)).expect("create source directory");
    }
    let entry = directory.write("sub/main.ts", r#"import { x } from "../shared/x";"#);
    directory.write("shared/x.ts", r#"import { main } from "../sub/main";"#);
    let files = support::program_files(&entry);
    let names: Vec<_> = files
        .iter()
        .skip(4)
        .map(|file| file.name.as_str())
        .collect();
    assert_eq!(names, ["sub/typegpu.ts", "shared/x.ts", "sub/main.ts"]);
    assert!(files.last().expect("entry").entry);
}

#[test]
fn entry_directory_returns_the_parent_or_dot() {
    use subscript_typegpu_gen::entry_directory;
    assert_eq!(entry_directory(Path::new("app/main.ts")), Path::new("app"));
    assert_eq!(entry_directory(Path::new("main.ts")), Path::new("."));
}

#[test]
fn registered_library_uses_the_facade_mirror_directory() {
    let scratch = TempDir::new("registered-mirror");
    let modules = scratch.0.join("sdk");
    std::fs::create_dir(&modules).expect("create module directory");
    let entry = scratch.write("main.ts", r#"import { Uniform } from "./sdk/typegpu";"#);
    let files = subscript_typegpu_gen::load_program_files_in(
        &support::root().join("lib"),
        &entry,
        &modules,
    )
    .expect("load entry and registered modules");
    let module = subscript_compiler::check_program(&files).expect("check entry with facade mirror");
    assert_eq!(
        subscript_typegpu_gen::registered_library(&module, "sdk/typegpu.ts"),
        Some("typegpu.ts")
    );
    assert_eq!(
        subscript_typegpu_gen::registered_library(&module, "typegpu.ts"),
        None
    );
}

#[test]
fn registered_and_support_keys_use_the_entry_directory() {
    let entry = SourceFile::entry("sub/main.ts", "");
    assert_eq!(
        subscript_typegpu_gen::support_module_key(&entry.name),
        "sub/main.typegpu"
    );
    let module = subscript_compiler::check_program(&[entry]).expect("check entry");
    for (file, expected) in [
        ("sub/typegpu.ts", Some("typegpu.ts")),
        ("sub/./typegpu.ts", Some("typegpu.ts")),
        ("typegpu.ts", None),
        ("elsewhere/typegpu.ts", None),
    ] {
        assert_eq!(
            subscript_typegpu_gen::registered_library(&module, file),
            expected
        );
    }
}

#[test]
fn transitive_parent_import_moves_the_root_again() {
    let directory = TempDir::new("transitive-parent");
    std::fs::create_dir_all(directory.0.join("sub/deep")).expect("create source directories");
    let entry = directory.write("sub/deep/main.ts", r#"import { x } from "../x";"#);
    directory.write("sub/x.ts", r#"import { y } from "../y";"#);
    directory.write("y.ts", r#"import { Uniform } from "./sub/deep/typegpu";"#);
    let files = support::program_files(&entry);
    let names: Vec<_> = files
        .iter()
        .skip(4)
        .map(|file| file.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "sub/deep/typegpu.ts",
            "y.ts",
            "sub/x.ts",
            "sub/deep/main.ts"
        ]
    );
}

#[test]
fn parent_import_can_reach_only_virtual_modules() {
    let directory = TempDir::new("virtual-parent");
    std::fs::create_dir(directory.0.join("sub")).expect("create entry directory");
    let entry = directory.write(
        "sub/main.ts",
        r#"
        import { UiContext } from "../sub/typegpu-ui";
        import { Cell_SIZE } from "../sub/main.typegpu";
    "#,
    );
    let files = support::program_files(&entry);
    assert!(files.iter().any(|file| file.name == "sub/typegpu-ui.ts"));
    assert_eq!(files.last().expect("entry").name, "sub/main.ts");
}

#[test]
fn directory_keys_do_not_load_similarly_named_files() {
    let directory = TempDir::new("directory-keys");
    for name in [".ts", "...ts"] {
        directory.write(name, "invalid source!");
    }
    let entry = directory.write(
        "main.ts",
        r#"import { x } from "./"; import { y } from "../";"#,
    );
    let files = support::program_files(&entry);
    let diagnostics = subscript_compiler::check_program(&files).expect_err("directory imports");
    for specifier in ["./", "../"] {
        assert!(diagnostics.iter().any(|item| item.code.as_str() == "S100"
            && item
                .message
                .contains(&format!("imported module `{specifier}`"))));
    }
}

#[test]
fn application_module_read_error_names_the_path() {
    let directory = TempDir::new("app-read");
    let entry = directory.write("main.ts", r#"import { x } from "./x";"#);
    let path = directory.0.join("x.ts");
    std::fs::write(&path, [0xff]).expect("write invalid UTF-8");
    let error = load_program_files(&support::root().join("lib"), &entry)
        .expect_err("invalid UTF-8 source must fail");
    let LibraryLoadError::Read(message) = error else {
        panic!("expected a read error: {error}");
    };
    assert!(
        message.contains(path.to_string_lossy().as_ref()),
        "{message}"
    );
}

#[test]
fn library_keys_are_local_and_support_suffixes_are_reserved() {
    let directory = TempDir::new("reserved-keys");
    std::fs::create_dir(directory.0.join("sub")).expect("create module directory");
    let entry = directory.write("main.ts", r#"import { value } from "./sub/entry";"#);
    directory.write(
        "sub/entry.ts",
        r#"
        import { value } from "./typegpu";
        import { fact } from "./main.typegpu";
    "#,
    );
    directory.write("sub/typegpu.ts", "");
    directory.write("sub/main.typegpu.ts", "");
    let files = support::program_files(&entry);
    let names: Vec<_> = files
        .iter()
        .skip(5)
        .map(|file| file.name.as_str())
        .collect();
    assert_eq!(names, ["sub/typegpu.ts", "sub/entry.ts", "main.ts"]);
}

#[test]
fn a_directory_at_the_module_path_leaves_the_import_unresolved() {
    let directory = TempDir::new("app-directory");
    let entry = directory.write("main.ts", r#"import { x } from "./x";"#);
    std::fs::create_dir(directory.0.join("x.ts")).expect("create directory at module path");
    let files = support::program_files(&entry);
    let diagnostics = subscript_compiler::check_program(&files).expect_err("directory import");
    assert!(diagnostics.iter().any(|item| item.code.as_str() == "S100"
        && item.pos.file == "main.ts"
        && item.message.contains("imported module `./x`")));
}

#[test]
fn application_module_parse_error_reports_the_imported_source() {
    let directory = TempDir::new("app-parse");
    let entry = directory.write("main.ts", r#"import { x } from "./x";"#);
    directory.write("x.ts", "export const x = ;");
    let error = load_program_files(&support::root().join("lib"), &entry)
        .expect_err("invalid module syntax must fail");
    let LibraryLoadError::Parse { file, diagnostics } = error else {
        panic!("expected a parse error: {error}");
    };
    assert_eq!(file.name, "x.ts");
    assert!(!diagnostics.is_empty());
}

#[test]
fn application_import_cycle_loads_each_module_once_in_post_order() {
    let directory = TempDir::new("app-cycle");
    let entry = directory.write("main.ts", r#"import { a } from "./a";"#);
    directory.write("a.ts", r#"import { b } from "./b";"#);
    directory.write("b.ts", r#"import { a } from "./a";"#);
    let files = support::program_files(&entry);
    let names: Vec<_> = files
        .iter()
        .skip(5)
        .map(|file| file.name.as_str())
        .collect();
    assert_eq!(names, ["b.ts", "a.ts", "main.ts"]);
}

#[test]
fn ui_import_reaches_the_atlas_in_library_order() {
    let directory = TempDir::new("ui-import");
    let entry = directory.write("ui-import.ts", "import { UiContext } from './typegpu-ui';");
    let files = support::program_files(&entry);
    assert_eq!(
        files
            .iter()
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "subscript-typegpu.generated.d.ts",
            "wire-enum-aliases.generated.d.ts",
            "webgpu.ts",
            "typegpu-types.ts",
            "typegpu.ts",
            "typegpu-ui-atlas.generated.ts",
            "typegpu-ui.ts",
            "ui-import.ts",
        ]
    );
}

#[test]
fn import_text_in_comments_and_strings_does_not_reach_modules() {
    let directory = TempDir::new("import-text");
    let entry = directory.write(
        "import-text.ts",
        r#"
// import { UiContext } from "./typegpu-ui";
/* import { sdDisk } from "./typegpu-sdf"; */
const text: string = 'import { randSeed } from "./typegpu-noise";';
const template: string = `import { bitonicSortStep } from "./typegpu-sort";`;
import { Missing } from "./unregistered";
"#,
    );
    let mut files = support::program_files(&entry);
    assert_eq!(files.pop().expect("entry source").name, "import-text.ts");
    assert_eq!(files.len(), 5);
    assert_eq!(files.last().expect("core source").name, "typegpu.ts");
}

#[test]
fn cyclic_imports_load_each_module_once_and_skip_unreached_files() {
    let scratch = TempDir::new("library-cycle");
    let directory = &scratch.0;
    for name in [
        "subscript-typegpu.generated.d.ts",
        "wire-enum-aliases.generated.d.ts",
        "webgpu.ts",
        "typegpu-types.ts",
        "typegpu.ts",
    ] {
        std::fs::copy(support::root().join("lib").join(name), directory.join(name))
            .expect("copy core source");
    }
    std::fs::write(
        directory.join("typegpu-sort.ts"),
        "import { noise } from './typegpu-noise';",
    )
    .expect("write sort import");
    std::fs::write(
        directory.join("typegpu-noise.ts"),
        "import { sort } from './typegpu-sort';",
    )
    .expect("write noise import");
    let entry = scratch.write(
        "cycle.ts",
        "import { sort } from './typegpu-sort';\nimport { noise } from './typegpu-noise';",
    );
    let mut files = load_program_files(directory, &entry)
        .expect("load cyclic imports without other optional modules");
    assert_eq!(files.pop().expect("entry source").name, "cycle.ts");
    assert_eq!(files.len(), 7);
    assert_eq!(files[5].name, "typegpu-noise.ts");
    assert_eq!(files[6].name, "typegpu-sort.ts");
    std::fs::remove_file(directory.join("typegpu-noise.ts")).expect("remove reached module");
    let error =
        load_program_files(directory, &entry).expect_err("missing reached module must fail");
    assert!(error.to_string().contains("typegpu-noise.ts"), "{error}");
}

fn validate(wgsl: &str) {
    let module = naga::front::wgsl::parse_str(wgsl)
        .unwrap_or_else(|error| panic!("WGSL parse failed:\n{}", error.emit_to_string(wgsl)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("WGSL validation failed: {error:?}\n{wgsl}"));
}

fn dependency_rlib(directory: &Path, crate_name: &str) -> PathBuf {
    let prefix = format!("lib{crate_name}-");
    std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".rlib"))
        })
        .max_by_key(|path| {
            path.metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
        })
        .unwrap_or_else(|| panic!("missing {crate_name} rlib in {}", directory.display()))
}

fn native_search_paths(dependencies: &Path) -> Vec<PathBuf> {
    let Some(profile) = dependencies.parent() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(profile.join("build")) else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    for output in entries
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("output"))
    {
        let Ok(contents) = std::fs::read_to_string(output) else {
            continue;
        };
        paths.extend(contents.lines().filter_map(|line| {
            line.strip_prefix("cargo:rustc-link-search=native=")
                .map(PathBuf::from)
        }));
    }
    paths.sort();
    paths
}

fn run_host_fixture(runner_body: &str, fixture: &Path) -> Output {
    let dependencies = std::env::current_exe()
        .expect("current test executable")
        .parent()
        .expect("test executable has a dependency directory")
        .to_path_buf();
    let harness = dependency_rlib(&dependencies, "subscript_typegpu_harness");
    let fixture_name = fixture
        .file_stem()
        .and_then(|name| name.to_str())
        .expect("fixture has a UTF-8 file stem");
    let scratch = TempDir::new(fixture_name);
    let source_path = scratch.0.join("runner.rs");
    let binary_path = scratch.0.join(if cfg!(windows) {
        "runner.exe"
    } else {
        "runner"
    });
    let mut source = std::fs::File::create(&source_path)
        .unwrap_or_else(|error| panic!("create {}: {error}", source_path.display()));
    let source_text = format!(
        r#"
use std::io::Write;
use std::path::Path;
use subscript_typegpu_harness::{{ReloadSession, facade_library, program_files, run_on_compiler_stack}};

fn main() {{
    let fixture = std::env::args_os().nth(1).expect("fixture argument");
    let output = run_on_compiler_stack(move || {{
        let files = program_files(Path::new(&fixture)).expect("load fixture");
        let libraries = [facade_library()];
        let mut session = ReloadSession::new_with_native_libraries(&files, &libraries)
            .expect("compile fixture");
{runner_body}
        session.take_output()
    }}).unwrap_or_else(|error| panic!("compiler thread: {{error}}"));
    std::io::stdout().write_all(&output).expect("write output");
}}
"#
    );
    source
        .write_all(source_text.as_bytes())
        .expect("write runner source");
    let mut command = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    command
        .arg("--edition=2021")
        .arg(&source_path)
        .arg("-L")
        .arg(format!("dependency={}", dependencies.display()))
        .arg("--extern")
        .arg(format!("subscript_typegpu_harness={}", harness.display()))
        .arg("-o")
        .arg(&binary_path);
    for path in native_search_paths(&dependencies) {
        command.arg("-L").arg(format!("native={}", path.display()));
    }
    let compile = command.output().expect("compile host runner");
    assert!(
        compile.status.success(),
        "compile host runner:\n{}",
        String::from_utf8_lossy(&compile.stderr),
    );
    let run = Command::new(&binary_path)
        .arg(fixture)
        .output()
        .expect("run host fixture");
    assert!(
        run.status.success(),
        "host runner failed:\n{}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr),
    );
    run
}

#[test]
fn every_library_method_has_the_sc6_body() {
    let root = support::root();
    let files = [
        SourceFile::new(
            "typegpu-types.ts",
            support::read(&root.join("lib/typegpu-types.ts")),
        ),
        SourceFile::entry("entry.ts", ""),
    ];
    let module = subscript_compiler::check_program(&files).expect("check type library");
    assert_eq!(
        module
            .classes
            .iter()
            .filter(|class| class.pos.file == "typegpu-types.ts")
            .count(),
        23
    );
    for class in module
        .classes
        .iter()
        .filter(|class| class.pos.file == "typegpu-types.ts")
    {
        assert!(
            class.methods.iter().all(|method| !method.body.is_empty()),
            "{} has an empty method body",
            class.name
        );
    }
    for factory in [
        "vec3fFrom2",
        "vec4fFrom2",
        "vec4fFrom3",
        "vec2fSplat",
        "vec3fSplat",
        "vec4fSplat",
        "vec3iFrom2",
        "vec4iFrom2",
        "vec4iFrom3",
        "vec2iSplat",
        "vec3iSplat",
        "vec4iSplat",
        "vec3uFrom2",
        "vec4uFrom2",
        "vec4uFrom3",
        "vec2uSplat",
        "vec3uSplat",
        "vec4uSplat",
        "mat2x2fIdentity",
        "mat3x3fIdentity",
        "mat4x4fIdentity",
    ] {
        let function = module
            .functions
            .iter()
            .find(|function| function.name == factory)
            .unwrap_or_else(|| panic!("missing {factory}"));
        assert!(!function.body.is_empty(), "{factory} has an empty body");
    }
}

#[test]
fn sdf_library_helpers_emit_and_validate() {
    let files = support::source_files(SourceFile::entry(
        "sdf-library-test.ts",
        r#"
import { Vec2f, Vec3f } from "./typegpu-types";
import { sdDisk, sdBox2d, sdSphere, sdBox, sdBoxFrame, sdPlane, sdLine, opUnion, opSmoothUnion } from "./typegpu-sdf";
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { output: MutStorage<f32>; constructor(output: MutStorage<f32>) { this.output = output; } }
function sdfKernel(res: Layout, ctx: ComputeInvocation): void {
  let value: f32 = sdDisk(new Vec2f(1.0, 2.0), new Vec2f(0.5, 0.5), 0.25);
  value += sdBox2d(new Vec2f(1.0, 2.0), new Vec2f(0.5, 0.5), new Vec2f(0.25, 0.75));
  value += sdSphere(new Vec3f(1.0, 2.0, 3.0), 1.0);
  value += sdBox(new Vec3f(1.0, 2.0, 3.0), new Vec3f(0.5, 0.5, 0.5));
  value += sdBoxFrame(new Vec3f(1.0, 2.0, 3.0), new Vec3f(0.5, 0.5, 0.5), 0.1);
  value += sdPlane(new Vec3f(1.0, 2.0, 3.0), new Vec3f(0.0, 1.0, 0.0), 0.25);
  value += sdLine(new Vec2f(1.0, 2.0), new Vec2f(0.0, 0.0), new Vec2f(2.0, 0.0));
  value += opUnion(1.0, 2.0);
  value += opSmoothUnion(1.0, 2.0, 0.5);
  res.output[0] = value;
}
const sdf: ComputePipelineSpec = computePipeline<Layout>(sdfKernel, { name: "sdf", workgroupSize: [1, 1, 1] });
"#,
    ));
    let generated = subscript_typegpu_gen::generate(&files)
        .unwrap_or_else(|diagnostics| panic!("generate SDF library kernel: {diagnostics:?}"));
    let wgsl = &generated.pipelines[0].1;
    for helper in [
        "sdDisk",
        "sdBox2d",
        "sdSphere",
        "sdBox",
        "sdBoxFrame",
        "sdPlane",
        "sdLine",
        "opUnion",
        "opSmoothUnion",
    ] {
        assert!(
            wgsl.contains(&format!("fn {helper}(")),
            "missing {helper}:\n{wgsl}"
        );
    }
    validate(wgsl);
}

#[test]
fn radiance_cascade_library_helpers_emit_and_validate() {
    let files = support::source_files(SourceFile::entry(
        "radiance-cascade-library-test.ts",
        r#"
import { Vec2f, Vec2u, Vec4f } from "./typegpu-types";
import { cascadeRaysStored, cascadeProbesAt, cascadeIntervalStart, cascadeIntervalEnd, cascadeRayAngle, cascadeMergeUv, radianceGatherUv } from "./typegpu-radiance-cascades";
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { output: MutStorage<Vec4f>; constructor(output: MutStorage<Vec4f>) { this.output = output; } }
function cascadeKernel(res: Layout, ctx: ComputeInvocation): void {
  const layer: u32 = ctx.globalId.x;
  const stored: u32 = cascadeRaysStored(layer);
  const probes: u32 = cascadeProbesAt(256, layer);
  const start: f32 = cascadeIntervalStart(0.01, layer);
  const end: f32 = cascadeIntervalEnd(0.01, layer);
  const angle: f32 = cascadeRayAngle(new Vec2u(1, 0), stored * 2);
  const merged: Vec2f = cascadeMergeUv(new Vec2u(1, 0), probes, new Vec2f(0.5, 0.5), 512.0);
  const gathered: Vec2f = radianceGatherUv(layer % 4, merged, 256.0, 512.0);
  res.output[layer] = new Vec4f(gathered.x, gathered.y, angle + start, end);
}
const cascade: ComputePipelineSpec = computePipeline<Layout>(cascadeKernel, { name: "cascade", workgroupSize: [1, 1, 1] });
"#,
    ));
    let generated = subscript_typegpu_gen::generate(&files).unwrap_or_else(|diagnostics| {
        panic!("generate radiance cascade library kernel: {diagnostics:?}")
    });
    let wgsl = &generated.pipelines[0].1;
    for helper in [
        "cascadePow2",
        "cascadeRaysStored",
        "cascadeProbesAt",
        "cascadeIntervalStart",
        "cascadeIntervalEnd",
        "cascadeRayAngle",
        "cascadeMergeUv",
        "radianceGatherUv",
    ] {
        assert!(
            wgsl.contains(&format!("fn {helper}(")),
            "missing {helper}:\n{wgsl}"
        );
    }
    validate(wgsl);
}

#[test]
fn radiance_cascade_host_helpers_return_committed_dimensions_and_sides() {
    let fixture = support::root().join("crates/typegpu-gen/tests/library/radiance-cascade-host.ts");
    let run = run_host_fixture(
        r#"        session.call_main().expect("run fixture");
        while session.async_pending() != 0 {
            session.async_step().expect("step fixture");
        }"#,
        &fixture,
    );
    let stdout = String::from_utf8(run.stdout).expect("host output is UTF-8");
    assert!(run.status.success(), "host runner failed:\n{stdout}");
    for expected in [
        "cascadeDimensions 512 probes=256 dim=512 count=6",
        "cascadeDimensions 128 probes=64 dim=128 count=5",
        "cascadeWriteSide side A when count - 1 - layer is even",
    ] {
        assert!(
            stdout.contains(expected),
            "host output lacks `{expected}`:\n{stdout}"
        );
    }
    assert!(
        !stdout.contains("FAIL"),
        "host output contains FAIL:\n{stdout}"
    );
    println!("observed host:\n{}", stdout.trim_end());
}

#[test]
fn noise_library_helpers_emit_and_validate() {
    let files = support::source_files(SourceFile::entry(
        "noise-library-test.ts",
        r#"
import { Vec3f } from "./typegpu-types";
import { RandomF32, perlin3d, randF32, randSeed } from "./typegpu-noise";
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { output: MutStorage<f32>; constructor(output: MutStorage<f32>) { this.output = output; } }
function noiseKernel(res: Layout, ctx: ComputeInvocation): void {
  const seed: u32 = randSeed(ctx.globalId.x + 1);
  const sample: RandomF32 = randF32(seed);
  const noise: f32 = perlin3d(new Vec3f(0.25, 0.5, 0.75));
  res.output[0] = sample.value + noise + ((sample.state & 255) as f32);
}
const noise: ComputePipelineSpec = computePipeline<Layout>(noiseKernel, { name: "noise", workgroupSize: [1, 1, 1] });
"#,
    ));
    let generated = subscript_typegpu_gen::generate(&files)
        .unwrap_or_else(|diagnostics| panic!("generate noise library kernel: {diagnostics:?}"));
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "struct RandomF32 {",
        "fn xorU32(",
        "fn randSeed(",
        "fn randF32(",
        "fn perlin3d(",
        "var next = xorU32(state, state * 8192u);",
        "next = xorU32(next, next / 131072u);",
        "next = xorU32(next, next * 32u);",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}`:\n{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn color_library_helpers_emit_and_validate() {
    let files = support::source_files(SourceFile::entry(
        "color-library-test.ts",
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
import { Vec3f } from "./typegpu-types";
import { hsvToRgb, linearRgbToOklab, linearToSrgb, oklabGamutClipAdaptiveL05, oklabToLinearRgb, oklabToRgb, rgbToHsv, rgbToOklab, srgbToLinear } from "./typegpu-color";
class Layout { output: MutStorage<Vec3f>; constructor(output: MutStorage<Vec3f>) { this.output = output; } }
function colorKernel(res: Layout, ctx: ComputeInvocation): void {
  const input = new Vec3f(0.25, 0.5, 0.75);
  res.output[0] = linearToSrgb(input);
  res.output[1] = srgbToLinear(input);
  res.output[2] = hsvToRgb(input);
  res.output[3] = rgbToHsv(input);
  res.output[4] = linearRgbToOklab(input);
  res.output[5] = oklabToLinearRgb(input);
  res.output[6] = rgbToOklab(input);
  res.output[7] = oklabToRgb(input);
  res.output[8] = oklabGamutClipAdaptiveL05(input, 0.2);
}
const color: ComputePipelineSpec = computePipeline<Layout>(colorKernel, { name: "color", workgroupSize: [1, 1, 1] });
"#,
    ));
    let generated = subscript_typegpu_gen::generate(&files)
        .unwrap_or_else(|diagnostics| panic!("generate color library kernel: {diagnostics:?}"));
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "fn linearToSrgb(",
        "fn srgbToLinear(",
        "fn hsvToRgb(",
        "fn rgbToHsv(",
        "fn linearRgbToOklab(",
        "fn oklabToLinearRgb(",
        "fn rgbToOklab(",
        "fn oklabToRgb(",
        "fn oklabGamutClipAdaptiveL05(",
        "fn computeMaxSaturation(",
        "fn findCusp(",
        "fn findGamutIntersection(",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}`:\n{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn sort_library_kernels_emit_and_validate_from_imports() {
    let files = support::source_files(SourceFile::entry(
        "sort-library-test.ts",
        r#"
import { ComputePipelineSpec, computePipeline } from "./typegpu";
import { BitonicSortResources, PrefixScanApplyResources, PrefixScanBlockResources, bitonicSortStep, prefixScanApplyF32, prefixScanBlockF32 } from "./typegpu-sort";
const bitonic: ComputePipelineSpec = computePipeline<BitonicSortResources>(bitonicSortStep, { name: "bitonic", workgroupSize: [256, 1, 1] });
const scanBlock: ComputePipelineSpec = computePipeline<PrefixScanBlockResources>(prefixScanBlockF32, { name: "scanBlock", workgroupSize: [256, 1, 1] });
const scanApply: ComputePipelineSpec = computePipeline<PrefixScanApplyResources>(prefixScanApplyF32, { name: "scanApply", workgroupSize: [256, 1, 1] });
"#,
    ));
    let generated = subscript_typegpu_gen::generate(&files)
        .unwrap_or_else(|diagnostics| panic!("generate imported sort kernels: {diagnostics:?}"));
    assert_eq!(generated.pipelines.len(), 3);
    let pipeline = |name: &str| {
        generated
            .pipelines
            .iter()
            .find(|(pipeline, _)| pipeline.name == name)
            .map(|(_, wgsl)| wgsl.as_str())
            .unwrap_or_else(|| panic!("missing generated pipeline {name}"))
    };
    let bitonic = pipeline("bitonic");
    assert!(bitonic.contains("fn bitonicSortStride("));
    assert!(bitonic.contains("fn bitonicSortStep("));
    assert!(bitonic.contains("let below = thread & (stride - 1u);"));
    let block = pipeline("scanBlock");
    assert!(block.contains("var<workgroup> prefixScanShared: array<f32, 256u>;"));
    assert!(block.contains("fn prefixScanBlockF32("));
    let apply = pipeline("scanApply");
    assert!(apply.contains("fn prefixScanApplyF32("));
    for (_, wgsl) in &generated.pipelines {
        validate(wgsl);
    }
}

#[test]
fn bitonic_non_power_of_two_length_has_the_named_red_trap() {
    let fixture = support::root().join("crates/typegpu-gen/tests/library/bitonic-sort-trap.ts");
    let run = run_host_fixture(
        r#"        let mut trapped = session.call_main().is_err();
        while !trapped && session.async_pending() != 0 {
            trapped = session.async_step().is_err();
        }
        if !trapped {
            std::io::stdout()
                .write_all(&session.take_output())
                .expect("write output");
            panic!("fixture unexpectedly passed");
        }"#,
        &fixture,
    );
    let stdout = String::from_utf8(run.stdout).expect("trap output is UTF-8");
    assert!(run.status.success(), "trap runner failed:\n{stdout}");
    assert!(
        stdout.contains("SORT1 bitonicSortPassCount length=3 is not a power of two (author)"),
        "trap output lacks SORT1 message:\n{stdout}",
    );
    println!("observed red: {}", stdout.trim_end());
}

#[test]
fn ui_library_kernels_emit_and_validate_from_imports() {
    let files = support::source_files(SourceFile::entry(
        "ui-library-test.ts",
        r#"
import { RenderPipelineSpec, renderPipelineL } from "./typegpu";
import { Vec4f } from "./typegpu-types";
import { UiRenderLayout, UiVertex, UiVarying, uiVertex, uiFragment } from "./typegpu-ui";
const ui: RenderPipelineSpec = renderPipelineL<UiRenderLayout, UiVertex, UiVarying, Vec4f>(uiVertex, uiFragment, { format: "rgba8unorm" });
"#,
    ));
    let generated = subscript_typegpu_gen::generate(&files)
        .unwrap_or_else(|diagnostics| panic!("generate imported UI kernels: {diagnostics:?}"));
    assert_eq!(generated.pipelines.len(), 1);
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("fn uiVertex("));
    assert!(wgsl.contains("fn uiFragment("));
    assert!(wgsl.contains("textureSample("));
    validate(wgsl);
}

#[test]
fn module_directory_keeps_its_identity_when_an_import_moves_the_root() {
    let scratch = TempDir::new("moving-modules");
    for dir in ["site/app", "site/lib", "site/sdk"] {
        std::fs::create_dir_all(scratch.0.join(dir)).unwrap();
    }
    let modules = scratch.0.join("site/sdk");
    let library = support::root().join("lib");
    let material = support::read(
        &support::root().join("crates/harness/tests/fixtures/shared-library/lib/unlit.ts"),
    );
    scratch.write(
        "site/lib/unlit.ts",
        &material.replace("from \"../", "from \"../sdk/"),
    );
    scratch.write("site/sdk/typegpu.ts", "invalid TypeScript!");
    scratch.write(
        "site/app/typegpu.ts",
        "export function local(): u32 { return 1; }",
    );
    let entry = scratch.write(
        "site/app/main.ts",
        r#"
        import { drawUnlit } from "../lib/unlit";
        import { local } from "./typegpu";
        import { value } from "../extra";
        export function main(): void { print(`${local() + value()}`); }
    "#,
    );
    scratch.write(
        "site/extra.ts",
        "export function value(): u32 { return 2; }",
    );
    let generate = |prefix: &str| {
        let generated = subscript_typegpu_gen::generate_files_in(&library, &entry, &modules)
            .expect("generate shared material");
        let (path, support) = &generated.support[0];
        assert_eq!(path, Path::new(&format!("{prefix}lib/unlit.typegpu.ts")));
        assert!(support.contains("from \"../sdk/typegpu\""), "{support}");
        assert_eq!(
            generated.support[1].0,
            Path::new(&format!("{prefix}app/main.typegpu.ts"))
        );
        let (path, wgsl) = &generated.wgsl[0];
        assert_eq!(path, Path::new(&format!("{prefix}lib/unlit.surface.wgsl")));
        (support.clone(), wgsl.clone())
    };
    let before = generate("");
    scratch.write("outer.ts", "export function outer(): u32 { return 3; }");
    scratch.write(
        "site/extra.ts",
        r#"import { outer } from "../outer";
        export function value(): u32 { return outer(); }"#,
    );
    assert_eq!(generate("site/"), before);
}
