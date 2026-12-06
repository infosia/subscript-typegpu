use naga::valid::{Capabilities, ValidationFlags, Validator};
use subscript_compiler::SourceFile;

use crate::support;

fn generate(source: &str) -> subscript_typegpu_gen::Generated {
    let mut files = support::b01_files();
    files.pop();
    files.push(SourceFile::entry("render-test.ts", source));
    subscript_typegpu_gen::generate(&files).unwrap_or_else(|diagnostics| {
        panic!(
            "render test generation failed: {}",
            diagnostics
                .iter()
                .map(|item| item.message.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        )
    })
}

pub(crate) fn validate(wgsl: &str) {
    let module = naga::front::wgsl::parse_str(wgsl)
        .unwrap_or_else(|error| panic!("naga parse failed: {error}"));
    let capabilities = if wgsl.starts_with("enable f16;") {
        Capabilities::SHADER_FLOAT16
    } else {
        Capabilities::empty()
    };
    Validator::new(ValidationFlags::all(), capabilities)
        .validate(&module)
        .unwrap_or_else(|error| panic!("naga validation failed: {error}"));
}

#[test]
fn render_entries_interfaces_and_layout_constants_use_typed_hir() {
    let generated = generate(
        r#"
import { FragmentInvocation, renderPipeline, RenderPipelineSpec, VertexInvocation } from "./typegpu";
import { Vec2f, Vec3f, Vec4f } from "./typegpu-types";
@ValueType class Vertex { position: Vec2f; color: Vec3f; constructor(position: Vec2f, color: Vec3f) { this.position = position; this.color = color; } }
@ValueType class Varyings { position: Vec4f; color: Vec3f; constructor(position: Vec4f, color: Vec3f) { this.position = position; this.color = color; } }
function vert(value: Vertex, ctx: VertexInvocation): Varyings { return new Varyings(new Vec4f(value.position.x, value.position.y, 0.0, 1.0), value.color); }
function frag(input: Varyings, ctx: FragmentInvocation): Vec4f { return new Vec4f(input.color.x, input.color.y, input.color.z, 1.0); }
const tri: RenderPipelineSpec = renderPipeline<Vertex, Varyings, Vec4f>(vert, frag, { format: "rgba8unorm" });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "@location(0u) position: vec2<f32>",
        "@location(1u) color: vec3<f32>",
        "@builtin(position) position: vec4<f32>",
        "@vertex\nfn vert(value: Vertex) -> Varyings",
        "@fragment\nfn frag(input: Varyings) -> @location(0u) vec4<f32>",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
    for expected in [
        "tri_VERTEX_ENTRY: string = \"vert\"",
        "tri_FRAGMENT_ENTRY: string = \"frag\"",
        "tri_TARGET_FORMAT: GPUTextureFormat = \"rgba8unorm\"",
        "tri_TARGET_FORMATS: GPUTextureFormat[] = [\"rgba8unorm\"]",
        "arrayStride: 32",
        "{ format: \"float32x2\", offset: 0, shaderLocation: 0 }",
        "{ format: \"float32x3\", offset: 16, shaderLocation: 1 }",
    ] {
        assert!(
            generated.support_module.contains(expected),
            "missing `{expected}` in support module"
        );
    }
    assert!(!generated.support_module.contains("Varyings_SIZE"));
    validate(wgsl);
}

#[test]
fn instance_locations_builtins_flat_varyings_and_stage_visibility_emit() {
    let generated = generate(
        r#"
import { FragmentInvocation, renderPipelineInstanced, RenderPipelineSpec, VertexInvocation } from "./typegpu";
import { Vec2f, Vec2u, Vec4f } from "./typegpu-types";
@ValueType class Vertex { position: Vec2f; constructor(position: Vec2f) { this.position = position; } }
@ValueType class Instance { offset: Vec2f; constructor(offset: Vec2f) { this.offset = offset; } }
@ValueType class Varyings { position: Vec4f; id: Vec2u; constructor(position: Vec4f, id: Vec2u) { this.position = position; this.id = id; } }
function vert(value: Vertex, instance: Instance, ctx: VertexInvocation): Varyings {
  instance.offset.x += 1.0;
  return new Varyings(new Vec4f(value.position.x + instance.offset.x, value.position.y + instance.offset.y, 0.0, 1.0), new Vec2u(ctx.vertexIndex, ctx.instanceIndex));
}
function frag(input: Varyings, ctx: FragmentInvocation): Vec4f { return new Vec4f(input.id.x as f32, input.position.y, 0.0, ctx.frontFacing ? 1.0 : 0.0); }
const instanced: RenderPipelineSpec = renderPipelineInstanced<Vertex, Instance, Varyings, Vec4f>(vert, frag, { format: "rgba8unorm" });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "@location(1u) offset: vec2<f32>",
        "@location(0u) @interpolate(flat) id: vec2<u32>",
        "@builtin(vertex_index) vertexIndex: u32",
        "@builtin(instance_index) instanceIndex: u32",
        "@builtin(front_facing) frontFacing: bool",
        "var instance = _g_parameter_instance;\n  instance.offset.x += 1.0f;",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
    assert!(generated
        .support_module
        .contains("instanced_VERTEX_LAYOUT1: VertexBufferLayoutSpec"));
    assert!(generated.support_module.contains("stepMode: \"instance\""));
    assert!(!wgsl.contains("fragmentPosition"));
    validate(wgsl);
}

#[test]
fn b06_render_fragment_module_validates_with_naga() {
    let program = support::root().join("programs/b06-render.ts");
    let generated = subscript_typegpu_gen::generate(&support::program_files(&program))
        .expect("generate b06-render");
    let wgsl = &generated
        .pipelines
        .iter()
        .find(|(name, _)| name.name == "tri")
        .expect("b06 tri pipeline")
        .1;
    validate(wgsl);
}

#[test]
fn render_kernels_emit_reached_module_constants_and_private_variables() {
    let generated = generate(
        r#"
import { FragmentInvocation, privateVar, PrivateVar, renderPipeline, RenderPipelineSpec, VertexInvocation } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
@ValueType class Vertex { position: Vec2f; constructor(position: Vec2f) { this.position = position; } }
@ValueType class Varyings { position: Vec4f; constructor(position: Vec4f) { this.position = position; } }
const vertexShift: f32 = 0.25;
const fragmentAlpha: PrivateVar<f32> = privateVar<f32>(0.75);
function vert(value: Vertex, ctx: VertexInvocation): Varyings { return new Varyings(new Vec4f(value.position.x + vertexShift, value.position.y, 0.0, 1.0)); }
function frag(input: Varyings, ctx: FragmentInvocation): Vec4f { return new Vec4f(1.0, 0.0, 0.0, fragmentAlpha.$); }
const pipeline: RenderPipelineSpec = renderPipeline<Vertex, Varyings, Vec4f>(vert, frag, { format: "rgba8unorm" });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "const vertexShift: f32 = 0.25f;",
        "var<private> fragmentAlpha: f32 = 0.75f;",
        "value.position.x + vertexShift",
        "fragmentAlpha",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
    let structures = wgsl.find("struct Varyings").expect("varyings struct");
    let globals = wgsl.find("const vertexShift").expect("module constant");
    let vertex = wgsl.find("@vertex").expect("vertex entry");
    assert!(
        structures < globals && globals < vertex,
        "K14 order:\n{wgsl}"
    );
    validate(wgsl);
}

#[test]
fn render_binding_visibility_follows_each_kernel_reach() {
    let generated = generate(
        r#"
import { FragmentInvocation, renderPipelineL, RenderPipelineSpec, Storage, Uniform, VertexInvocation } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
@ValueType class Vertex { position: Vec2f; constructor(position: Vec2f) { this.position = position; } }
@ValueType class Offset { value: Vec4f; constructor(value: Vec4f) { this.value = value; } }
@ValueType class Tint { value: Vec4f; constructor(value: Vec4f) { this.value = value; } }
@ValueType class Varyings { position: Vec4f; constructor(position: Vec4f) { this.position = position; } }
class Layout { vertexOnly: Uniform<Offset>; fragmentOnly: Storage<Tint>; both: Storage<Tint>; constructor(vertexOnly: Uniform<Offset>, fragmentOnly: Storage<Tint>, both: Storage<Tint>) { this.vertexOnly = vertexOnly; this.fragmentOnly = fragmentOnly; this.both = both; } }
function vert(res: Layout, value: Vertex, ctx: VertexInvocation): Varyings { const offset: Offset = res.vertexOnly.$; const shared: Tint = res.both[0]; return new Varyings(new Vec4f(value.position.x + offset.value.x + shared.value.x * 0.0, value.position.y + offset.value.y, 0.0, 1.0)); }
function frag(res: Layout, input: Varyings, ctx: FragmentInvocation): Vec4f { const tint: Tint = res.fragmentOnly[0]; const shared: Tint = res.both[0]; return tint.value.add(shared.value.scale(0.0)); }
const shifted: RenderPipelineSpec = renderPipelineL<Layout, Vertex, Varyings, Vec4f>(vert, frag, { format: "rgba8unorm" });
"#,
    );
    for expected in [
        "binding: 0, visibility: VERTEX_VISIBILITY",
        "binding: 1, visibility: FRAGMENT_VISIBILITY",
        "binding: 2, visibility: VERTEX_VISIBILITY + FRAGMENT_VISIBILITY",
    ] {
        assert!(
            generated.support_module.contains(expected),
            "missing `{expected}` in:\n{}",
            generated.support_module
        );
    }
    validate(&generated.pipelines[0].1);
}

#[test]
fn render_f16_capability_depends_on_referenced_module_types() {
    let varying_half = generate(
        r#"
import { FragmentInvocation, renderPipeline, RenderPipelineSpec, VertexInvocation } from "./typegpu";
import { Vec2f, Vec2h, Vec4f } from "./typegpu-types";
@ValueType class Vertex { position: Vec2f; half: Vec2h; constructor(position: Vec2f, half: Vec2h) { this.position = position; this.half = half; } }
@ValueType class Varyings { position: Vec4f; half: Vec2h; constructor(position: Vec4f, half: Vec2h) { this.position = position; this.half = half; } }
function vert(value: Vertex, ctx: VertexInvocation): Varyings { return new Varyings(new Vec4f(value.position.x, value.position.y, 0.0, 1.0), value.half); }
function frag(input: Varyings, ctx: FragmentInvocation): Vec4f { return input.position; }
const pipeline: RenderPipelineSpec = renderPipeline<Vertex, Varyings, Vec4f>(vert, frag, { format: "rgba8unorm" });
"#,
    );
    assert!(varying_half.pipelines[0].1.starts_with("enable f16;"));
    validate(&varying_half.pipelines[0].1);

    let unrelated_half = generate(
        r#"
import { FragmentInvocation, renderPipeline, RenderPipelineSpec, VertexInvocation } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
import { UnusedHalf_SIZE } from "./render-test.typegpu";
@ValueType class Vertex { position: Vec2f; constructor(position: Vec2f) { this.position = position; } }
@ValueType class UnusedHalf { value: f16; constructor(value: f16) { this.value = value; } }
@ValueType class Varyings { position: Vec4f; constructor(position: Vec4f) { this.position = position; } }
function vert(value: Vertex, ctx: VertexInvocation): Varyings { return new Varyings(new Vec4f(value.position.x, value.position.y, 0.0, 1.0)); }
function frag(input: Varyings, ctx: FragmentInvocation): Vec4f { return input.position; }
const pipeline: RenderPipelineSpec = renderPipeline<Vertex, Varyings, Vec4f>(vert, frag, { format: "rgba8unorm" });
"#,
    );
    assert!(!unrelated_half.pipelines[0].1.starts_with("enable f16;"));
    validate(&unrelated_half.pipelines[0].1);
}

#[test]
fn program_owned_pipeline_lookalikes_are_not_declarations() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, FragmentInvocation, RenderPipelineSpec, VertexInvocation } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
@ValueType class Vertex { position: Vec2f; constructor(position: Vec2f) { this.position = position; } }
@ValueType class Varyings { position: Vec4f; constructor(position: Vec4f) { this.position = position; } }
class Layout {}
function computePipeline<L>(kernel: (res: L, ctx: ComputeInvocation) => void, spec: ComputePipelineSpec): ComputePipelineSpec { return spec; }
function renderPipeline<V, O>(vertex: (value: V, ctx: VertexInvocation) => O, fragment: (input: O, ctx: FragmentInvocation) => Vec4f, spec: RenderPipelineSpec): RenderPipelineSpec { return spec; }
function kernel(res: Layout, ctx: ComputeInvocation): void {}
function vert(value: Vertex, ctx: VertexInvocation): Varyings { return new Varyings(new Vec4f(value.position.x, value.position.y, 0.0, 1.0)); }
function frag(input: Varyings, ctx: FragmentInvocation): Vec4f { return input.position; }
const compute: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "compute", workgroupSize: [1, 1, 1] });
const render: RenderPipelineSpec = renderPipeline<Vertex, Varyings>(vert, frag, { format: "rgba8unorm" });
"#,
    );
    assert!(generated.pipelines.is_empty());
}

#[test]
fn absent_vertex_instance_and_fragment_values_keep_declared_interfaces() {
    for present in 0..=2 {
        let params = ["value: Vertex", "instance: Instance"][..present].join(", ");
        let generated = generate(&format!(
            r#"
import {{ renderPipelineInstanced }} from "./typegpu";
import {{ Vec2f, Vec4f }} from "./typegpu-types";
@ValueType class Vertex {{ constructor(public point: Vec2f) {{}} }}
@ValueType class Instance {{ constructor(public offset: Vec2f) {{}} }}
@ValueType class Varyings {{ constructor(public position: Vec4f) {{}} }}
function vert({params}): Varyings {{ return new Varyings(new Vec4f(0.0, 0.0, 0.0, 1.0)); }}
function frag(): Vec4f {{ return new Vec4f(1.0, 0.0, 0.0, 1.0); }}
const tri = renderPipelineInstanced<Vertex, Instance, Varyings, Vec4f>(vert, frag, {{ format: "rgba8unorm" }});
"#
        ));
        let wgsl = &generated.pipelines[0].1;
        validate(wgsl);
        assert!(
            wgsl.contains("fn frag() -> @location(0u) vec4<f32>"),
            "{wgsl}"
        );
        assert!(!wgsl.contains("vertex_index") && !wgsl.contains("front_facing"));
        let expected = ["value: Vertex", "instance: Instance"][..present].join(", ");
        assert!(wgsl.contains(&format!("fn vert({expected})")), "{wgsl}");
        for slot in 0..2 {
            assert!(generated
                .support_module
                .contains(&format!("tri_VERTEX_LAYOUT{slot}")));
        }
    }
}

#[test]
fn absent_render_layout_keeps_bindings_and_stage_visibility() {
    let generated = generate(
        r#"
import { renderPipelineL, Storage } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
class Layout { constructor(public data: Storage<u32>) {} }
@ValueType class Vertex { constructor(public point: Vec2f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
function vert(): Varyings { return new Varyings(new Vec4f(0.0, 0.0, 0.0, 1.0)); }
function frag(): Vec4f { return new Vec4f(1.0, 0.0, 0.0, 1.0); }
const tri = renderPipelineL<Layout, Vertex, Varyings, Vec4f>(vert, frag, { format: "rgba8unorm" });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    validate(wgsl);
    assert!(
        wgsl.contains("@group(0u) @binding(0u) var<storage, read> data:"),
        "{wgsl}"
    );
    assert!(generated.support_module.contains("tri_LAYOUT0"));
    assert!(
        generated
            .support_module
            .contains("visibility: VERTEX_VISIBILITY + FRAGMENT_VISIBILITY"),
        "{}",
        generated.support_module
    );
}

fn module_path_files() -> Vec<SourceFile> {
    support::program_files(
        &support::root().join("crates/typegpu-gen/tests/fixtures/module-paths/sub/render.ts"),
    )
}

#[test]
fn fragment_calls_both_module_helpers_by_key() {
    let files = module_path_files();
    let generated = subscript_typegpu_gen::generate(&files).expect("generate render helpers");
    let wgsl = &generated.pipelines[0].1;
    for name in ["gain_shared_left", "gain_sub_right"] {
        assert_eq!(wgsl.matches(&format!("{name}()")).count(), 2, "{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn entry_and_module_helpers_with_one_source_name_are_rejected() {
    let mut files = module_path_files();
    let entry = files.last_mut().expect("entry");
    entry.source = entry.source.replace("right()", "gain()");
    entry
        .source
        .push_str("\nfunction gain(): f32 { return 1.0; }");
    let errors = subscript_typegpu_gen::generate(&files).expect_err("entry helper collision");
    let message = subscript_compiler::render_diagnostics(&files, &errors);
    eprintln!("{message}");
    assert!(message.contains("K14: two program declarations share the source name `gain` in one WGSL module (author)"), "{message}");
}

#[test]
fn alias_collision_names_the_source_helper_and_both_modules() {
    let mut files = module_path_files();
    let entry = files.last_mut().expect("entry");
    entry.source = entry
        .source
        .replace("left()", "left() + gain_shared_left()");
    entry
        .source
        .push_str("\nfunction gain_shared_left(): f32 { return 1.0; }");
    let errors = subscript_typegpu_gen::generate(&files).expect_err("WGSL alias collision");
    let message = subscript_compiler::render_diagnostics(&files, &errors);
    eprintln!("{message}");
    assert!(message.contains("K14: helper `gain` in module `shared/left` collides with a WGSL declaration from module `sub/render` (author)"), "{message}");
}

#[test]
fn fragment_target_errors_identify_the_violated_contract() {
    for case in [
        "result",
        "empty",
        "field",
        "count",
        "vec4f",
        "format",
        "blend",
        "nonliteral",
        "entry",
        "nonliteral-format",
    ] {
        let path = support::root().join(format!(
            "crates/typegpu-gen/tests/fixtures/reject/rn23-target-{case}.ts"
        ));
        let files = support::program_files(&path);
        let source = &files.last().expect("fixture entry").source;
        let expected = source
            .lines()
            .find_map(|line| line.strip_prefix("// expected-message: "))
            .expect("fixture message");
        let errors = subscript_typegpu_gen::generate(&files).expect_err(case);
        assert_eq!(errors.len(), 1, "{case}: {errors:?}");
        let message = &errors[0].message;
        assert!(
            message.starts_with("RN23:")
                && message.contains(expected)
                && message.ends_with("(author)"),
            "{case}: {message}"
        );
    }
}

#[test]
fn a_varyings_class_can_also_supply_two_color_outputs() {
    let generated = generate(
        r#"
import { renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";
@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f, public tint: Vec4f) {} }
function vert(v: Vertex): Varyings { return new Varyings(v.point, v.point); }
function colors(v: Varyings): Varyings { return v; }
function frag(v: Varyings): Varyings {
  if (v.position.x > 0.0) return colors(v);
  return colors(v);
}
const tri = renderPipeline(vert, frag, {
  format: "rgba8unorm", targets: [{ format: "rgba8unorm" }, { format: "rgba16float" }],
});
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    validate(wgsl);
    assert!(wgsl.contains("struct _g_ColorResult {\n  @location(0u) position: vec4<f32>,\n  @location(1u) tint: vec4<f32>,\n}"));
    let fragment = wgsl.split_once("@fragment\n").expect("fragment entry").1;
    assert!(fragment.contains("fn frag(v: Varyings) -> _g_ColorResult"));
    assert_eq!(fragment.matches("colors(v)").count(), 2, "{fragment}");
    for index in 0..2 {
        let local = format!("_g_colors_{index}");
        assert!(
            fragment.contains(&format!("let {local} = colors(v);")),
            "{fragment}"
        );
        assert!(
            fragment.contains(&format!(
                "return _g_ColorResult({local}.position, {local}.tint);"
            )),
            "{fragment}"
        );
    }
    assert!(generated
        .support_module
        .contains("tri_TARGET_FORMATS: GPUTextureFormat[] = [\"rgba8unorm\", \"rgba16float\"]"));
}

#[test]
fn a_vertex_schema_can_also_supply_two_color_outputs() {
    let generated = generate(
        r#"
import { renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";
@ValueType class Vertex { constructor(public point: Vec4f, public tint: Vec4f) {} }
@ValueType class Varyings { constructor(public position: Vec4f, public tint: Vec4f) {} }
function vert(v: Vertex): Varyings { return new Varyings(v.point, v.tint); }
function frag(v: Varyings): Vertex { return new Vertex(v.position, v.tint); }
const tri = renderPipeline(vert, frag, {
  format: "rgba8unorm", targets: [{ format: "rgba8unorm" }, { format: "rgba16float" }],
});
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    validate(wgsl);
    assert!(wgsl.contains("struct _g_ColorResult {\n  @location(0u) point: vec4<f32>,\n  @location(1u) tint: vec4<f32>,\n}"));
    assert!(wgsl.contains("fn frag(v: Varyings) -> _g_ColorResult"));
    assert!(wgsl.contains("let _g_colors_0 = Vertex(v.position, v.tint);"));
    assert!(wgsl.contains("return _g_ColorResult(_g_colors_0.point, _g_colors_0.tint);"));
}

#[test]
fn mixed_layout_numbers_inputs_and_skips_their_host_resources() {
    let generated = generate(
        r#"
import { InputAttachment, renderPipelineL, Uniform } from "./typegpu";
import { Vec4f } from "./typegpu-types";
@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Point { constructor(public position: Vec4f) {} }
@ValueType class Colors { constructor(public left: Vec4f, public right: Vec4f) {} }
class Inputs {
  constructor(public first: InputAttachment<f32>, public tint: Uniform<Vec4f>, public second: InputAttachment<f32>) {}
}
function vert(res: Inputs, vertex: Vertex): Point { return new Point(vertex.point); }
function frag(res: Inputs): Colors { return new Colors(res.first.load().add(res.tint.$), res.second.load()); }
const pair = renderPipelineL(vert, frag, { format: "rgba8unorm", location: 2, targets: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "@binding(0u) @input_attachment_index(0u) var first: input_attachment<f32>;",
        "@binding(2u) @input_attachment_index(1u) var second: input_attachment<f32>;",
        "@location(2u) left: vec4<f32>",
        "@location(3u) right: vec4<f32>",
    ] {
        assert!(wgsl.contains(expected), "{wgsl}");
    }
    let support = &generated.support_module;
    assert!(support.contains("class InputsResources {\n  tint!: GPUBuffer;\n}"));
    assert!(support.contains("bufferResource(resources.tint),"));
    assert!(support.contains("pair_LOCATION: u32 = 2;"));
}

#[test]
fn input_only_layout_keeps_its_spec_and_omits_host_resource_helpers() {
    let program = support::root().join("programs/b41-subpass-typed.ts");
    let generated = subscript_typegpu_gen::generate(&support::program_files(&program))
        .expect("generate typed subpass scene");
    let support = &generated.support_module;
    assert!(support.contains("export const copy_LAYOUT0: BindGroupLayoutSpec"));
    assert!(!support.contains("CopyInputsResources"));
    assert!(!support.contains("createCopyBindGroup0"));
    assert!(support.contains("export class SceneResources"));
    assert!(support.contains("export function createSceneBindGroup0"));
}
