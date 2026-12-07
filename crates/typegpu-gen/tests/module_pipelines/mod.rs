use std::{fs, process::Command};

use subscript_typegpu_gen::{generate, program_support};

use crate::support::{program_files, read, root, TempDir};

fn fixture() -> TempDir {
    let dir = TempDir::new("module-pipelines");
    for sub in ["a", "b"] {
        fs::create_dir(dir.0.join(sub)).unwrap();
    }
    dir
}

fn compute(tag: &str) -> String {
    r#"import { computePipeline, ComputePipelineSpec, MutStorage, simulateCompute } from "../typegpu";
import { surface_HOST_RUNNABLE } from "./unlit.typegpu";
export class TAGLayout { constructor(public output: MutStorage<u32>) {} }
function TAGStep(res: TAGLayout): void { res.output[0] = 1; }
const surface: ComputePipelineSpec = computePipeline(TAGStep, { name: "surface", workgroupSize: [1, 1, 1] });
export function TAG(): void {
  const res = new TAGLayout(new MutStorage<u32>([0]));
  simulateCompute(TAGStep, res, surface, [1, 1, 1], surface_HOST_RUNNABLE);
}
"#.replace("TAG", tag)
}

const ENTRY: &str = r#"import { A } from "./a/unlit";
import { B } from "./b/unlit";
import { surface_ENTRY as aEntry } from "./a/unlit.typegpu";
import { wgslDeclarations } from "./typegpu";
wgslDeclarations("const BIAS: u32 = 7u;");
export function main(): void { A(); B(); print(aEntry); }"#;

fn pair() -> TempDir {
    let dir = fixture();
    dir.write("a/unlit.ts", &compute("A"));
    dir.write(
        "b/unlit.ts",
        &(compute("B") + "import { A } from \"../a/unlit\";"),
    );
    dir.write("main.ts", ENTRY);
    dir
}

#[test]
fn application_modules_without_support_imports_skip_generation() {
    let files = program_files(
        &root().join("crates/typegpu-gen/tests/fixtures/reject/pi8-shared-support-layout.ts"),
    );
    assert!(generate(&files).unwrap_err()[0].message.starts_with("PI8:"));
    assert!(program_support(&files).unwrap().is_empty());
}

#[test]
fn public_support_apis_return_application_files_in_key_order_then_the_entry() {
    let dir = pair();
    let files = program_files(&dir.0.join("main.ts"));
    let generated = generate(&files).unwrap();
    let expected = [
        (
            "a/unlit.typegpu.ts",
            generated.application_support["a/unlit"].as_str(),
        ),
        (
            "b/unlit.typegpu.ts",
            generated.application_support["b/unlit"].as_str(),
        ),
        ("main.typegpu.ts", generated.support_module.as_str()),
    ];
    for support in [
        program_support(&files).unwrap(),
        generated.support_files("main").collect(),
    ] {
        let actual = support
            .iter()
            .map(|file| (file.name.as_str(), file.source.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
    }
}

#[test]
fn equal_stems_and_repeated_imports_emit_one_file_per_owner() {
    let dir = pair();
    let entry = dir.0.join("main.ts");
    let files = program_files(&entry);
    let generated = generate(&files).unwrap();
    assert_eq!(generate(&files).unwrap(), generated);
    assert_eq!(generated.pipelines.len(), 2);
    let output = dir.0.join("out");
    let result = Command::new(env!("CARGO_BIN_EXE_subscript-typegpu-gen"))
        .arg("gen")
        .arg(entry)
        .arg("--lib")
        .arg(root().join("lib"))
        .arg("-o")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    for (owner, tag) in [("a", "A"), ("b", "B")] {
        let support = read(&output.join(format!("{owner}/unlit.typegpu.ts")));
        let wgsl = read(&output.join(format!("{owner}/unlit.surface.wgsl")));
        assert!(wgsl.contains(&format!("fn {tag}Step(")));
        assert!(generated
            .wgsl_spans
            .iter()
            .any(|span| span.pipeline.module == format!("{owner}/unlit")
                && span.pipeline.name == "surface"
                && span.label == "declarations"));
        assert!(support.contains(&format!("export class {tag}LayoutResources")));
        assert!(support.contains("export function createSurfaceBindGroup0"));
        assert!(support.contains("surface_HOST_RUNNABLE: boolean = true"));
        assert!(support.contains("from \"../typegpu\""));
        assert!(support.contains("from \"../webgpu\""));
        assert_eq!(fs::read_dir(output.join(owner)).unwrap().count(), 2);
        assert!(generated
            .compute_pipelines
            .iter()
            .any(|p| p.declaration.module == format!("{owner}/unlit")
                && p.declaration.name == "surface"
                && p.kernel.source_name() == format!("{tag}Step")
                && p.host_runnable));
    }
    assert!(!generated.support_module.contains("surface_"));
}

#[test]
fn invalid_export_names_the_support_key_at_the_import() {
    let dir = pair();
    let entry = dir.write(
        "main.ts",
        &ENTRY.replace("surface_ENTRY", "surface_MISSING"),
    );
    let errors = generate(&program_files(&entry)).unwrap_err();
    assert!(
        errors.iter().any(|e| e.pos.file == "main.ts"
            && e.pos.line == 3
            && e.message.contains("SC1")
            && e.message.contains("surface_MISSING")
            && e.message.contains("a/unlit.typegpu")),
        "{errors:?}"
    );
}

#[test]
fn unknown_support_key_ignores_a_disk_file() {
    let dir = fixture();
    dir.write("a/missing.typegpu.ts", "export const value: u32 = 1;");
    dir.write(
        "a/mod.ts",
        "import { value } from \"./missing.typegpu\";\nexport function A(): void { print(value); }",
    );
    let entry = dir.write(
        "main.ts",
        "import { A } from \"./a/mod\";\nexport function main(): void { A(); }",
    );
    let errors = generate(&program_files(&entry)).unwrap_err();
    assert!(
        errors.iter().any(|e| e.pos.file == "a/mod.ts"
            && e.pos.line == 1
            && e.code == subscript_compiler::RuleCode::S100
            && e.message.contains("missing.typegpu")),
        "{errors:?}"
    );
}

#[test]
fn two_support_modules_cannot_own_one_layout_class() {
    let dir = pair();
    let second = compute("B").replace(
        "export class BLayout { constructor(public output: MutStorage<u32>) {} }",
        "import { ALayout as BLayout } from \"../a/unlit\";",
    );
    dir.write("b/unlit.ts", &second);
    let errors = generate(&program_files(&dir.0.join("main.ts"))).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| ["PI8", "ALayout", "a/unlit.typegpu", "b/unlit.typegpu"]
                .iter()
                .all(|s| e.message.contains(s))),
        "{errors:?}"
    );
}

#[test]
fn module_support_exports_only_requested_schemas() {
    let dir = fixture();
    dir.write(
        "a/data.ts",
        r#"
@ValueType export class Point { constructor(public x: u32) {} }
@ValueType export class Weight { constructor(public w: u32) {} }
"#,
    );
    let entry = dir.write(
        "main.ts",
        r#"
import { Point, Weight } from "./a/data";
import { Point_SIZE } from "./a/data.typegpu";
import { Weight_SIZE } from "./main.typegpu";
"#,
    );
    let files = program_files(&entry);
    let generated = generate(&files).unwrap();
    let support = &generated.application_support["a/data"];
    assert!(support.contains("Point_OFFSET_x"));
    assert!(!support.contains("Weight_SIZE"));
    assert!(generated.support_module.contains("Weight_SIZE"));
}

#[test]
fn same_vertex_entry_names_are_local_to_each_wgsl_module() {
    let dir = fixture();
    dir.write(
        "shared.ts",
        r#"
import { Vec4f } from "./typegpu-types";
@ValueType export class Vertex { constructor(public position: Vec4f) {} }
@ValueType export class Varyings { constructor(public position: Vec4f) {} }
export function shade(input: Varyings): Vec4f { return new Vec4f(1.0, 0.0, 0.0, 1.0); }
"#,
    );
    let material = r#"
import { renderPipeline, RenderPipelineSpec } from "../typegpu";
import { Vertex, Varyings, shade } from "../shared";
export function vertexMain(v: Vertex): Varyings { return new Varyings(v.position); }
const surface: RenderPipelineSpec = renderPipeline(vertexMain, shade, { format: "rgba8unorm" });
"#;
    dir.write("a/unlit.ts", material);
    dir.write("b/unlit.ts", material);
    let imports = r#"import { vertexMain as first } from "./a/unlit";
import { vertexMain as second } from "./b/unlit";"#;
    let entry = dir.write("main.ts", imports);
    let generated = generate(&program_files(&entry)).unwrap();
    assert_eq!(generated.pipelines.len(), 2);
    for (id, text) in &generated.pipelines {
        assert_eq!(id.name, "surface");
        assert!(text.contains("@vertex\nfn vertexMain("), "{text}");
        crate::render::validate(text);
    }
    let entry = dir.write(
        "main.ts",
        &format!(
            r#"{imports}
import {{ renderPipeline, RenderPipelineSpec }} from "./typegpu";
import {{ Vertex, Varyings, shade }} from "./shared";
function both(v: Vertex): Varyings {{ return second(new Vertex(first(v).position)); }}
const combined: RenderPipelineSpec = renderPipeline(both, shade, {{ format: "rgba8unorm" }});
"#
        ),
    );
    let errors = generate(&program_files(&entry)).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|error| error.message.starts_with("K14:") && error.message.contains("vertexMain")),
        "{errors:?}"
    );
}

#[test]
fn an_import_can_raise_the_root_to_reach_virtual_support() {
    let dir = fixture();
    dir.write(
        "a/unlit.ts",
        &compute("A").replace("../typegpu", "./typegpu"),
    );
    let entry = dir.write(
        "a/main.ts",
        r#"import { surface_ENTRY } from "../a/unlit.typegpu";
import { A } from "./unlit";
export function main(): void { A(); print(surface_ENTRY); }"#,
    );
    let files = program_files(&entry);
    assert_eq!(files.last().unwrap().name, "a/main.ts");
    assert!(generate(&files)
        .unwrap()
        .application_support
        .contains_key("a/unlit"));
}

#[test]
fn illegal_schema_field_reports_sc3_at_the_field_with_an_import_note() {
    let dir = fixture();
    dir.write(
        "a/data.ts",
        "@ValueType export class Wide {\n  word: u64;\n  constructor(word: u64) { this.word = word; }\n}",
    );
    let entry = dir.write(
        "main.ts",
        "import { Wide } from \"./a/data\";\nimport { Wide_SIZE } from \"./a/data.typegpu\";",
    );
    let errors = generate(&program_files(&entry)).unwrap_err();
    assert!(
        errors.iter().any(|error| error.pos.file == "a/data.ts"
            && error.pos.line == 2
            && error.message.starts_with("SC3:")
            && error.message.contains("a/data.typegpu")
            && error.message.contains("main.ts:2:")),
        "{errors:?}"
    );
}

#[test]
fn rejected_schema_imports_preserve_the_primary_source_line() {
    let fixtures = root().join("crates/typegpu-gen/tests/fixtures/reject");
    for (stem, rule, line) in [
        ("sc1-reference-class", "SC1:", 3),
        ("sc3-64-bit", "SC3:", 6),
        ("sc1-not-schema", "SC1:", 2),
        ("sc1-missing-fact", "SC1:", 2),
    ] {
        let file = format!("{stem}.ts");
        let errors = generate(&program_files(&fixtures.join(&file))).unwrap_err();
        let [error] = errors.as_slice() else {
            panic!("{errors:?}")
        };
        assert_eq!((&error.pos.file, error.pos.line), (&file, line), "{error}");
        assert!(error.message.starts_with(rule), "{error}");
        assert!(
            error.message.contains(&format!("{stem}.typegpu")),
            "{error}"
        );
        assert!(error.message.contains(&format!("{file}:2:")), "{error}");
    }
}

#[test]
fn duplicate_classes_in_one_module_keep_the_checker_diagnostic() {
    let fixture = root().join("crates/typegpu-gen/tests/fixtures/reject/s017-class-same-module.ts");
    let files = program_files(&fixture);
    for errors in [
        generate(&files).unwrap_err(),
        program_support(&files).unwrap_err(),
    ] {
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code, subscript_compiler::RuleCode::S017);
        assert_eq!(errors[0].message, "duplicate top-level name `Point`");
    }
}

#[test]
fn host_only_classes_do_not_reserve_gpu_names() {
    let dir = fixture();
    dir.write(
        "data.ts",
        "@ValueType export class Point { constructor(public x: u32) {} }",
    );
    let entry = dir.write(
        "main.ts",
        r#"
import { Point as GpuPoint } from "./data";
import { Point_STRIDE } from "./main.typegpu";
class Sampler {}
class Vec4f {}
class Point {}
export function main(): void { const point = new GpuPoint(Point_STRIDE); const sampler = new Sampler(); }
"#,
    );
    let mut files = program_files(&entry);
    let generated = generate(&files).unwrap();
    assert!(generated.wgsl_module.contains("struct Point {"));
    files.extend(generated.support_files("main"));
    subscript_compiler::check_program(&files).unwrap();
}

#[test]
fn render_diagnostics_use_the_source_name_of_a_shared_class() {
    let fixtures = root().join("crates/typegpu-gen/tests/fixtures/reject");
    for (fixture_name, class, message) in [
        (
            "rn7-varying-binding-item.ts",
            "Varyings",
            "RN7: varyings `Varyings` is also a vertex schema or binding item",
        ),
        (
            "rn23-target-count.ts",
            "Colors",
            "RN23: fragment result `Colors` needs one target per field",
        ),
    ] {
        let dir = fixture();
        dir.write("other.ts", &format!("@ValueType export class {class} {{}}"));
        let source = read(&fixtures.join(fixture_name));
        let entry = dir.write(
            "main.ts",
            &format!("import {{ {class} as Other }} from \"./other\";\n{source}"),
        );
        let errors = generate(&program_files(&entry)).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|error| error.message.starts_with(message)),
            "{errors:?}"
        );
    }
}

#[test]
fn shared_class_rejections_name_the_class_and_both_keys() {
    let fixtures = root().join("crates/typegpu-gen/tests/fixtures/reject");
    for case in ["registered", "support", "ambiguous", "alias"] {
        let fixture = fixtures.join(format!("k14-class-{case}.ts"));
        let source = read(&fixture);
        let expected = source
            .lines()
            .find_map(|line| line.strip_prefix("// expected-message: "))
            .unwrap();
        let errors = generate(&program_files(&fixture)).unwrap_err();
        assert_eq!(errors.len(), 1, "{case}: {errors:?}");
        assert_eq!(
            errors[0].message,
            format!("K14: {expected} (author)"),
            "{case}"
        );
    }
}

#[test]
fn one_compute_module_can_use_both_records_in_a_nested_schema() {
    let dir = fixture();
    dir.write(
        "other.ts",
        "@ValueType export class Point { constructor(public y: u32) {} }",
    );
    let entry = dir.write(
        "main.ts",
        r#"
import { Point as OtherPoint } from "./other";
import { computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
@ValueType class Point { constructor(public x: u32) {} }
@ValueType class Pair { constructor(public a: Point, public b: OtherPoint) {} }
class Output { constructor(public pairs: MutStorage<Pair>) {} }
function step(res: Output): void {
  res.pairs[0] = new Pair(new Point(1), new OtherPoint(2));
}
const run: ComputePipelineSpec = computePipeline(step, { name: "run", workgroupSize: [1, 1, 1] });
"#,
    );
    let generated = generate(&program_files(&entry)).unwrap();
    let wgsl = &generated.pipelines[0].1;
    for part in [
        "struct Point_main {",
        "struct Point_other {",
        "a: Point_main,",
        "b: Point_other,",
        "Pair(Point_main(1u), Point_other(2u))",
    ] {
        assert!(wgsl.contains(part), "{wgsl}");
    }
    naga::front::wgsl::parse_str(wgsl).unwrap();
}

#[test]
fn shared_fragment_result_keeps_its_locations_and_constructor() {
    let mut files = program_files(&root().join("programs/b39-color-targets.ts"));
    let entry = files.last_mut().unwrap();
    entry.source = entry
        .source
        .replace(
            "Colors, submitTriangle",
            "Colors as Outputs, submitTriangle",
        )
        .replace("frag(): Colors", "frag(): Outputs")
        .replace("return new Colors(", "return new Outputs(");
    entry
        .source
        .push_str("\n@ValueType class Colors { constructor(public id: u32) {} }\n");
    let generated = generate(&files).unwrap();
    let wgsl = &generated.pipelines[0].1;
    for part in [
        "struct Colors_m39_color_targets {",
        "@location(1u) normal:",
        "-> Colors_m39_color_targets",
        "return Colors_m39_color_targets(",
    ] {
        assert!(wgsl.contains(part), "{wgsl}");
    }
    naga::front::wgsl::parse_str(wgsl).unwrap();
}
