use subscript_compiler::SourceFile;

use crate::support;

fn generate(source: &str) -> subscript_typegpu_gen::Generated {
    let mut files = support::b01_files();
    files.pop();
    files.push(SourceFile::entry("kernel-test.ts", source));
    subscript_typegpu_gen::generate(&files).unwrap_or_else(|diagnostics| {
        panic!(
            "kernel test generation failed: {}",
            diagnostics
                .iter()
                .map(|item| item.message.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        )
    })
}

fn reject(source: &str) -> subscript_compiler::Diagnostic {
    let mut files = support::b01_files();
    files.pop();
    files.push(SourceFile::entry("kernel-test.ts", source));
    let diagnostics = subscript_typegpu_gen::generate(&files)
        .expect_err("kernel uniformity fixture unexpectedly generated");
    assert_eq!(
        diagnostics.len(),
        1,
        "uniformity fixture must produce one diagnostic: {diagnostics:?}"
    );
    diagnostics.into_iter().next().expect("one diagnostic")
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

#[test]
fn binding_methods_and_indices_emit_identical_wgsl() {
    let method_source = r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, Storage, WorkgroupArray, computePipeline, workgroupArray } from "./typegpu";
class Layout { input: Storage<u32>; output: MutStorage<u32>; constructor(input: Storage<u32>, output: MutStorage<u32>) { this.input = input; this.output = output; } }
const shared: WorkgroupArray<u32> = workgroupArray<u32>(1);
function kernel(res: Layout, ctx: ComputeInvocation): void {
  const index: u32 = ctx.localIndex;
  const inputValue: u32 = res.input.get(index);
  const outputValue: u32 = res.output.get(index);
  const sharedValue: u32 = shared.get(index);
  shared.set(index, inputValue + outputValue + sharedValue);
  res.output.set(index, shared.get(index));
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;
    let index_source = r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, Storage, WorkgroupArray, computePipeline, workgroupArray } from "./typegpu";
class Layout { input: Storage<u32>; output: MutStorage<u32>; constructor(input: Storage<u32>, output: MutStorage<u32>) { this.input = input; this.output = output; } }
const shared: WorkgroupArray<u32> = workgroupArray<u32>(1);
function kernel(res: Layout, ctx: ComputeInvocation): void {
  const index: u32 = ctx.localIndex;
  const inputValue: u32 = res.input[index];
  const outputValue: u32 = res.output[index];
  const sharedValue: u32 = shared[index];
  shared[index] = inputValue + outputValue + sharedValue;
  res.output[index] = shared[index];
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;
    let method_wgsl = &generate(method_source).pipelines[0].1;
    let index_wgsl = &generate(index_source).pipelines[0].1;
    for expected in [
        "let inputValue = input[index];",
        "let outputValue = output[index];",
        "let sharedValue = shared_[index];",
        "shared_[index] = inputValue + outputValue + sharedValue;",
        "output[index] = shared_[index];",
    ] {
        assert!(
            method_wgsl.contains(expected),
            "T21: method form omitted `{expected}` from:\n{method_wgsl}"
        );
    }
    assert_eq!(
        method_wgsl, index_wgsl,
        "T21: method and index forms emitted different WGSL"
    );
}

fn assert_host_runnable(source: &str, expected: bool) {
    let generated = generate(source);
    let pipeline = generated
        .compute_pipelines
        .first()
        .expect("one compute pipeline");
    assert_eq!(pipeline.host_runnable, expected, "{source}");
    assert!(
        generated.support_module.contains(&format!(
            "export const pipeline_HOST_RUNNABLE: boolean = {expected};"
        )),
        "{}",
        generated.support_module,
    );
}

#[test]
fn cl6_storage_barrier_alone_is_not_host_runnable() {
    assert_host_runnable(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline, storageBarrier } from "./typegpu";
class Layout { output: MutStorage<u32>; constructor(output: MutStorage<u32>) { this.output = output; } }
function kernel(res: Layout, ctx: ComputeInvocation): void { storageBarrier(); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
        false,
    );
}

#[test]
fn cl6_storage_atomic_alone_is_not_host_runnable() {
    assert_host_runnable(
        r#"
import { AtomicU32 } from "./typegpu-types";
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
@ValueType class Counter { value: AtomicU32; constructor(value: AtomicU32) { this.value = value; } }
class Layout { counters: MutStorage<Counter>; constructor(counters: MutStorage<Counter>) { this.counters = counters; } }
function kernel(res: Layout, ctx: ComputeInvocation): void { res.counters[0].value.add(1); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
        false,
    );
}

#[test]
fn cl6_written_private_variable_alone_is_not_host_runnable() {
    assert_host_runnable(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, PrivateVar, computePipeline, privateVar } from "./typegpu";
class Layout { output: MutStorage<u32>; constructor(output: MutStorage<u32>) { this.output = output; } }
const state: PrivateVar<u32> = privateVar<u32>(1);
function kernel(res: Layout, ctx: ComputeInvocation): void { state.$ = state.$ + 1; }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
        false,
    );
}

#[test]
fn cl6_workgroup_variable_alone_is_not_host_runnable() {
    assert_host_runnable(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, WorkgroupVar, computePipeline, workgroupVar } from "./typegpu";
class Layout { output: MutStorage<u32>; constructor(output: MutStorage<u32>) { this.output = output; } }
const shared: WorkgroupVar<u32> = workgroupVar<u32>();
function kernel(res: Layout, ctx: ComputeInvocation): void { shared.$ = 1; }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
        false,
    );
}

#[test]
fn cl6_read_private_variable_alone_is_host_runnable() {
    assert_host_runnable(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, PrivateVar, computePipeline, privateVar } from "./typegpu";
class Layout { output: MutStorage<u32>; constructor(output: MutStorage<u32>) { this.output = output; } }
const state: PrivateVar<u32> = privateVar<u32>(1);
function kernel(res: Layout, ctx: ComputeInvocation): void { res.output[0] = state.$; }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
        true,
    );
}

#[test]
fn pipeline_name_must_match_its_declaration() {
    for (source, expected) in [
        (
            r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { output: MutStorage<u32>; constructor(output: MutStorage<u32>) { this.output = output; } }
function kernel(res: Layout, ctx: ComputeInvocation): void { res.output[0] = 1; }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { workgroupSize: [1, 1, 1] });
"#,
            "options omit name",
        ),
        (
            r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { output: MutStorage<u32>; constructor(output: MutStorage<u32>) { this.output = output; } }
function kernel(res: Layout, ctx: ComputeInvocation): void { res.output[0] = 1; }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "other", workgroupSize: [1, 1, 1] });
"#,
            "options name is `other`",
        ),
    ] {
        let diagnostic = reject(source);
        assert!(diagnostic.message.contains("PI1"), "{diagnostic:?}");
        assert!(diagnostic.message.contains(expected), "{diagnostic:?}");
    }
}

#[test]
fn local_shadow_of_a_binding_is_renamed_for_every_reference() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, Uniform, computePipeline } from "./typegpu";
@ValueType class Params { value: u32; constructor(value: u32) { this.value = value; } }
@ValueType class Result { local: u32; reread: u32; constructor(local: u32, reread: u32) { this.local = local; this.reread = reread; } }
class Layout { params: Uniform<Params>; output: MutStorage<Result>; constructor(params: Uniform<Params>, output: MutStorage<Result>) { this.params = params; this.output = output; } }
function shadow(res: Layout, ctx: ComputeInvocation): void {
  let params: Params = res.params.$;
  params.value = params.value + 1;
  const reread: Params = res.params.$;
  res.output[0] = new Result(params.value, reread.value);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(shadow, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("var params_ = params;"), "{wgsl}");
    assert!(
        wgsl.contains("params_.value = params_.value + 1u;"),
        "{wgsl}"
    );
    assert!(wgsl.contains("var reread = params;"), "{wgsl}");
    assert!(!wgsl.contains("var reread = params_;"), "{wgsl}");
    assert!(
        wgsl.contains("output[0u] = Result(params_.value, reread.value);"),
        "{wgsl}"
    );
    validate(wgsl);
}

#[test]
fn uniform_stride_loop_with_conditional_binding_load_emits() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, Storage, WorkgroupArray, workgroupArray, workgroupBarrier } from "./typegpu";
@ValueType class Item { value: f32; constructor(value: f32) { this.value = value; } }
class Layout { input: Storage<Item>; constructor(input: Storage<Item>) { this.input = input; } }
const partials: WorkgroupArray<f32> = workgroupArray<f32>(4);
function reduction(res: Layout, ctx: ComputeInvocation): void {
  const global: u32 = ctx.globalId.x;
  const local: u32 = ctx.localIndex;
  partials[local] = global < 4 ? res.input[global].value : 0.0;
  workgroupBarrier();
  let stride: u32 = 2;
  while (stride > 0) {
    if (local < stride) { partials[local] = partials[local] + partials[local + stride]; }
    workgroupBarrier();
    stride = stride / 2;
  }
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(reduction, { name: "pipeline", workgroupSize: [4, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert_eq!(wgsl.matches("workgroupBarrier();").count(), 2);
    assert!(wgsl.contains("while (stride > 0u)"));
    validate(wgsl);
}

#[test]
fn k22_rejects_non_uniform_continue_from_a_barrier_loop() {
    let loop_exit = reject(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage, workgroupBarrier } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { output: MutStorage<Item>; constructor(output: MutStorage<Item>) { this.output = output; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  let running: boolean = true;
  while (running) {
    if (ctx.localIndex == 0) { continue; }
    workgroupBarrier();
    running = false;
  }
  res.output[0] = new Item(1);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [4, 1, 1] });
"#,
    );
    assert!(loop_exit.message.contains("`continue` statement"));
    assert!(loop_exit.message.contains("builtin `ctx.localIndex`"));
}

#[test]
fn k22_taints_loop_writes_after_non_uniform_exits_and_steps() {
    let loop_exit = reject(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage, workgroupBarrier } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { output: MutStorage<Item>; constructor(output: MutStorage<Item>) { this.output = output; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  let count: u32 = 0;
  for (let index: u32 = 0; index < 4; index += 1) {
    if (ctx.localIndex == 0) { break; }
    count += 1;
  }
  if (count == 4) { workgroupBarrier(); }
  res.output[0] = new Item(count);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [4, 1, 1] });
"#,
    );
    assert!(loop_exit.message.contains("barrier statement"));
    assert!(loop_exit.message.contains("builtin `ctx.localIndex`"));

    let continue_exit = reject(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage, workgroupBarrier } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { output: MutStorage<Item>; constructor(output: MutStorage<Item>) { this.output = output; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  let count: u32 = 0;
  for (let index: u32 = 0; index < 4; index += 1) {
    count += 1;
    if (ctx.localIndex == 0) { continue; }
  }
  if (count == 4) { workgroupBarrier(); }
  res.output[0] = new Item(count);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [4, 1, 1] });
"#,
    );
    assert!(continue_exit.message.contains("barrier statement"));
    assert!(continue_exit.message.contains("builtin `ctx.localIndex`"));

    let non_uniform_step = reject(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage, workgroupBarrier } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { output: MutStorage<Item>; constructor(output: MutStorage<Item>) { this.output = output; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  let index: u32 = 0;
  for (index = 0; index < ctx.localIndex; index += 1) {}
  if (index < 4) { workgroupBarrier(); }
  res.output[0] = new Item(index);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [4, 1, 1] });
"#,
    );
    assert!(non_uniform_step.message.contains("barrier statement"));
    assert!(non_uniform_step
        .message
        .contains("builtin `ctx.localIndex`"));
}

#[test]
fn switch_grouping_module_constants_and_nested_control_flow_emit() {
    let generated = generate(
        r#"
import { Mat2x2f, Vec2u, vec2f, vec2u } from "./typegpu-types";
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { output: MutStorage<Item>; constructor(output: MutStorage<Item>) { this.output = output; } }
const LIMIT: u32 = 4;
const OFFSET: Vec2u = vec2u(1, 2);
const BASIS: Mat2x2f = new Mat2x2f(vec2f(1.0, 0.0), vec2f(0.0, 1.0));
function depth(res: Layout, ctx: ComputeInvocation): void {
  let i: u32 = 0;
  let result: u32 = 0;
  while (i < LIMIT) {
    switch (i) {
      case 0:
      case 1: result += OFFSET.x; break;
      case 2: { i += 1; continue; }
      default: return;
    }
    { result += 1; }
    i += 1;
  }
  switch (result) {
    default:
    case 0: result += 1; break;
  }
  switch (result) {
    case 0:
    default: result += 1; break;
  }
  res.output[0] = new Item(result + (BASIS.mulVec(vec2f(1.0, 0.0)).x as u32));
}
const depthPipeline: ComputePipelineSpec = computePipeline<Layout>(depth, { name: "depthPipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "const LIMIT: u32 = 4u;",
        "const OFFSET: vec2<u32> = vec2<u32>(1u, 2u);",
        "const BASIS: mat2x2<f32> = mat2x2<f32>(vec2<f32>(1.0f, 0.0f), vec2<f32>(0.0f, 1.0f));",
        "case 0u, 1u: {",
        "case 2u: {",
        "continue;",
        "default: {",
        "{\n      result += 1u;\n    }",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
    assert_eq!(wgsl.matches("case 0u, default: {").count(), 2);
    validate(wgsl);
}

#[test]
fn private_workgroup_variables_barriers_and_builtins_emit() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage, PrivateVar, privateVar, WorkgroupArray, workgroupArray, workgroupBarrier, WorkgroupVar, workgroupVar } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
@ValueType class Initial { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { output: MutStorage<Item>; constructor(output: MutStorage<Item>) { this.output = output; } }
const BASE: u32 = 3;
const privateState: PrivateVar<Initial> = privateVar<Initial>(new Initial(BASE));
const sharedValue: WorkgroupVar<u32> = workgroupVar<u32>();
const sharedValues: WorkgroupArray<u32> = workgroupArray<u32>(4);
function variables(res: Layout, ctx: ComputeInvocation): void {
  privateState.$ = new Initial(privateState.$.value + ctx.workgroupId.x + ctx.numWorkgroups.x);
  sharedValue.$ = ctx.localId.x;
  sharedValues[ctx.localIndex] = sharedValue.$;
  workgroupBarrier();
  res.output[ctx.globalId.x] = new Item(sharedValues[(sharedValues.length() - 1)] + privateState.$.value);
}
const variablePipeline: ComputePipelineSpec = computePipeline<Layout>(variables, { name: "variablePipeline", workgroupSize: [4, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "var<private> privateState: Initial = Initial(BASE);",
        "var<workgroup> sharedValue: u32;",
        "var<workgroup> sharedValues: array<u32, 4u>;",
        "@builtin(global_invocation_id) globalId: vec3<u32>",
        "@builtin(local_invocation_id) localId: vec3<u32>",
        "@builtin(workgroup_id) workgroupId: vec3<u32>",
        "@builtin(num_workgroups) numWorkgroups: vec3<u32>",
        "@builtin(local_invocation_index) localIndex: u32",
        "workgroupBarrier();",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn uniform_reads_binding_lengths_and_workgroup_indices_follow_k22() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage, Storage, Uniform, WorkgroupArray, workgroupArray, workgroupBarrier } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { params: Uniform<Item>; input: Storage<Item>; output: MutStorage<Item>; constructor(params: Uniform<Item>, input: Storage<Item>, output: MutStorage<Item>) { this.params = params; this.input = input; this.output = output; } }
const hist: WorkgroupArray<u32> = workgroupArray<u32>(4);
function kernel(res: Layout, ctx: ComputeInvocation): void {
  if (res.params.$.value > 0 && res.input.length() > 0) { workgroupBarrier(); }
  const firstRead: u32 = hist[ctx.localIndex];
  const secondRead: u32 = hist[ctx.localIndex];
  res.output[0] = new Item(firstRead + secondRead);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [4, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("if (params.value > 0u && arrayLength(&input) > 0u)"));
    assert_eq!(wgsl.matches("hist[localIndex]").count(), 2);
    validate(wgsl);
}

#[test]
fn k19_folds_checked_scalar_constant_expressions() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { output: MutStorage<Item>; constructor(output: MutStorage<Item>) { this.output = output; } }
const SUM: u32 = 4 + 5 * 2;
const NEXT: u32 = SUM + 1;
const SCALE: f32 = 1.5 + 2.25;
function kernel(res: Layout, ctx: ComputeInvocation): void { res.output[0] = new Item(NEXT + (SCALE as u32)); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("const SUM: u32 = 14u;"));
    assert!(wgsl.contains("const NEXT: u32 = 15u;"));
    assert!(wgsl.contains("const SCALE: f32 = 3.75f;"));
    validate(wgsl);
}

#[test]
fn k14_suffixes_a_folded_u32_above_i32_max() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { output: MutStorage<Item>; constructor(output: MutStorage<Item>) { this.output = output; } }
const LARGE: u32 = 2147483647 + 1;
const MINIMUM: i32 = -2147483648;
function kernel(res: Layout, ctx: ComputeInvocation): void { res.output[ctx.globalId.x] = new Item(LARGE + (MINIMUM as u32)); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("const LARGE: u32 = 2147483648u;"));
    assert!(wgsl.contains("const MINIMUM: i32 = (-2147483647i - 1i);"));
    validate(wgsl);
}

#[test]
fn atomic_storage_and_workgroup_places_emit_every_operation() {
    let generated = generate(
        r#"
import { AtomicI32, AtomicU32 } from "./typegpu-types";
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage, storageBarrier, WorkgroupVar, workgroupVar } from "./typegpu";
@ValueType class Counters { unsigned: AtomicU32; signed: AtomicI32; constructor(unsigned: AtomicU32, signed: AtomicI32) { this.unsigned = unsigned; this.signed = signed; } }
class Layout { counters: MutStorage<Counters>; constructor(counters: MutStorage<Counters>) { this.counters = counters; } }
const localCounter: WorkgroupVar<AtomicU32> = workgroupVar<AtomicU32>();
function atomics(res: Layout, ctx: ComputeInvocation): void {
  const a: u32 = res.counters[0].unsigned.load();
  res.counters[0].unsigned.store(a);
  res.counters[0].unsigned.add(1);
  res.counters[0].unsigned.sub(1);
  res.counters[0].unsigned.min(2);
  res.counters[0].unsigned.max(3);
  res.counters[0].unsigned.exchange(4);
  localCounter.$.store(ctx.localIndex);
  localCounter.$.add(1);
  res.counters[0].signed.add(-1);
  res.counters[0].signed.store(-2147483648);
  storageBarrier();
}
const atomicPipeline: ComputePipelineSpec = computePipeline<Layout>(atomics, { name: "atomicPipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "unsigned: atomic<u32>",
        "signed: atomic<i32>",
        "var<workgroup> localCounter: atomic<u32>;",
        "atomicLoad(&counters[0u].unsigned)",
        "atomicStore(&counters[0u].unsigned, a)",
        "atomicAdd(&counters[0u].unsigned, 1u)",
        "atomicSub(&counters[0u].unsigned, 1u)",
        "atomicMin(&counters[0u].unsigned, 2u)",
        "atomicMax(&counters[0u].unsigned, 3u)",
        "atomicExchange(&counters[0u].unsigned, 4u)",
        "atomicStore(&localCounter, localIndex)",
        "atomicAdd(&localCounter, 1u)",
        "atomicAdd(&counters[0u].signed, -1i)",
        "atomicStore(&counters[0u].signed, (-2147483647i - 1i))",
        "storageBarrier();",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn atomic_receiver_emits_a_conditional_index_prelude() {
    let generated = generate(
        r#"
import { AtomicU32 } from "./typegpu-types";
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
@ValueType class Counter { value: AtomicU32; constructor(value: AtomicU32) { this.value = value; } }
class Layout { counters: MutStorage<Counter>; constructor(counters: MutStorage<Counter>) { this.counters = counters; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  res.counters[ctx.localIndex == 0 ? 1 : 2].value.add(1);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [4, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    let prelude = wgsl
        .find("var _g_conditional_0: u32;")
        .expect("conditional prelude");
    let atomic = wgsl
        .find("atomicAdd(&counters[_g_conditional_0].value, 1u);")
        .expect("atomic statement");
    assert!(
        prelude < atomic,
        "receiver prelude must precede atomic statement:\n{wgsl}"
    );
    validate(wgsl);
}

#[test]
fn conditional_uses_control_flow_and_all_identifiers_use_one_mangler() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, Storage } from "./typegpu";
@ValueType class Word { let: f32; constructor(value: f32) { this.let = value; } }
class Layout { new: Storage<Word>; constructor(values: Storage<Word>) { this.new = values; } }
function loop(res: Layout, ctx: ComputeInvocation): void {
  const item: Word = res.new[0];
  const value: f32 = ctx.globalId.x > 0 ? item.let : 1.0;
}
const names: ComputePipelineSpec = computePipeline<Layout>(loop, { name: "names", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("struct Word {\n  let_: f32,\n}"));
    assert!(wgsl.contains("var<storage, read> new_: array<Word>;"));
    assert!(wgsl.contains("var _g_conditional_0: f32;\n  if ("));
    assert!(wgsl.contains("fn loop_("));
    assert!(generated
        .support_module
        .contains("names_ENTRY: string = \"loop_\""));
}

#[test]
fn half_vectors_enable_the_capability_and_binding_sizes_use_wgsl_layout() {
    let generated = generate(
        r#"
import { Vec2h } from "./typegpu-types";
import { ComputeInvocation, computePipeline, ComputePipelineSpec, Storage } from "./typegpu";
class HalfLayout { values: Storage<Vec2h>; constructor(values: Storage<Vec2h>) { this.values = values; } }
function half(res: HalfLayout, ctx: ComputeInvocation): void { const value: Vec2h = res.values[0]; }
const halfPipeline: ComputePipelineSpec = computePipeline<HalfLayout>(half, { name: "halfPipeline", workgroupSize: [2, 3, 4] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.starts_with("enable f16;\n\n"));
    assert!(wgsl.contains("array<vec2<f16>>"));
    assert!(generated.support_module.contains("minBindingSize: 4"));
}

#[test]
fn uniform_and_two_layout_bindings_keep_group_order() {
    let generated = generate(
        r#"
import { Vec4f } from "./typegpu-types";
import { ComputeInvocation, computePipeline2, ComputePipelineSpec, Storage, Uniform } from "./typegpu";
class First { params: Uniform<Vec4f>; constructor(params: Uniform<Vec4f>) { this.params = params; } }
class Second { values: Storage<Vec4f>; constructor(values: Storage<Vec4f>) { this.values = values; } }
function groups(a: First, b: Second, ctx: ComputeInvocation): void {
  const params: Vec4f = a.params.$;
  const value: Vec4f = b.values[0];
}

const grouped: ComputePipelineSpec = computePipeline2<First, Second>(groups, { name: "grouped", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("@group(0u) @binding(0u) var<uniform> params: vec4<f32>;"));
    assert!(wgsl.contains("@group(1u) @binding(0u) var<storage, read> values: array<vec4<f32>>;"));
    assert!(
        generated
            .support_module
            .matches("minBindingSize: 16")
            .count()
            == 2
    );
}

#[test]
fn control_flow_operators_casts_helpers_and_builtins_emit_as_wgsl() {
    let generated = generate(
        r#"
import { clamp, fract, sign, Vec4f } from "./typegpu-types";
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage, Storage } from "./typegpu";
@ValueType class Pack { values: FixedArray<Vec4f, 2>; constructor(values: FixedArray<Vec4f, 2>) { this.values = values; } }
class Layout { input: Storage<Pack>; output: MutStorage<Pack>; constructor(input: Storage<Pack>, output: MutStorage<Pack>) { this.input = input; this.output = output; } }
function helper(value: f32): f32 { return clamp(value, 0.0, 1.0); }
function operations(res: Layout, ctx: ComputeInvocation): void {
  let total: f32 = 0.0;
  let index: u32 = 0;
  while (index < 1) { total += helper(-1.0); index += 1; }
  for (let i: u32 = 0; i < 2; i += 1) { total += i as f32; }
  const pack: Pack = res.input[0];
  for (const value of pack.values) { total += value.length(); }
  const inverted: u32 = ~index;
  const flag: boolean = !false;
  const choice: f32 = flag ? fract(total) : sign(total);
  const integer: i32 = choice as i32;
  const unsigned: u32 = integer as u32;
  res.output[0] = pack;
}

const operationPipeline: ComputePipelineSpec = computePipeline<Layout>(operations, { name: "operationPipeline", workgroupSize: [4, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "fn helper(value: f32) -> f32 {",
        "while (index < 1u) {",
        "for (var i = 0u; i < 2u; i += 1u) {",
        "for (var _g_value_index = 0u; _g_value_index < 2u;",
        "total += length(value);",
        "let inverted = ~index;",
        "let flag = !false;",
        "var _g_conditional_0: f32;",
        "let integer = i32(choice);",
        "let unsigned = u32(integer);",
        "output[0u] = pack;",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
}

#[test]
fn lowered_operators_preserve_emitted_wgsl_precedence() {
    let generated = generate(
        r#"
import { Vec3f } from "./typegpu-types";
import { ComputeInvocation, computePipeline, ComputePipelineSpec, Storage } from "./typegpu";
class Layout { values: Storage<Vec3f>; constructor(values: Storage<Vec3f>) { this.values = values; } }
function precedence(res: Layout, ctx: ComputeInvocation): void {
  const a: Vec3f = res.values[0];
  const b: Vec3f = res.values[1];
  const s: f32 = 2.0;
  const first: Vec3f = a.add(b).scale(s);
  const second: Vec3f = a.scale(s).add(b);
  const third: f32 = a.dot(b) * 2.0;
  const fourth: f32 = -(a.x + b.x);
  const rounded: f32 = (Math.fround(1.0 + 2.0) as f32) * s;
}

const precedencePipeline: ComputePipelineSpec = computePipeline<Layout>(precedence, { name: "precedencePipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "var first = (a + b) * s;",
        "var second = a * s + b;",
        "let third = dot(a, b) * 2.0f;",
        "let fourth = -(a.x + b.x);",
        "let rounded = (1.0f + 2.0f) * s;",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
}

#[test]
fn mixed_logical_chains_parenthesize_each_operator_group() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
class Layout { values: MutStorage<u32>; constructor(values: MutStorage<u32>) { this.values = values; } }
function logical(res: Layout, ctx: ComputeInvocation): void {
  const a: boolean = ctx.localId.x < 1;
  const b: boolean = ctx.localId.x < 2;
  const c: boolean = ctx.localId.x < 3;
  const d: boolean = ctx.localId.x < 4;
  if (a && b || c && d) {
    res.values[0] = 1;
  }
}

const logicalPipeline: ComputePipelineSpec = computePipeline<Layout>(logical, { name: "logicalPipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    let expected = "if ((a && b) || (c && d)) {";
    assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
}

#[test]
fn mixed_bitwise_chains_parenthesize_arithmetic_operands() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
class Layout { values: MutStorage<u32>; constructor(values: MutStorage<u32>) { this.values = values; } }
function bitwise(res: Layout, ctx: ComputeInvocation): void {
  const a: u32 = ctx.globalId.x;
  const b: u32 = res.values[0];
  const c: u32 = res.values[1];
  const masked: u32 = a & (b - 1);
  const combined: u32 = (a + 1) | (b * 2);
  const grouped: u32 = a & (b | c);
  res.values[0] = masked + combined + grouped;
}

const bitwisePipeline: ComputePipelineSpec = computePipeline<Layout>(bitwise, { name: "bitwisePipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "let masked = a & (b - 1u);",
        "let combined = (a + 1u) | (b * 2u);",
        "let grouped = a & (b | c);",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
}

#[test]
fn every_k10_and_k11_mapping_reaches_the_emitter() {
    let generated = generate(
        r#"
import { clamp, fract, mix, sign, smoothstep, step, Mat4x4f, Vec3f, Vec3i, Vec3u, Vec4f } from "./typegpu-types";
import { ComputeInvocation, computePipeline, ComputePipelineSpec, Storage } from "./typegpu";
class MappingLayout {
  floats: Storage<Vec3f>;
  ints: Storage<Vec3i>;
  uints: Storage<Vec3u>;
  matrices: Storage<Mat4x4f>;
  vectors4: Storage<Vec4f>;

  constructor(
    floats: Storage<Vec3f>,
    ints: Storage<Vec3i>,
    uints: Storage<Vec3u>,
    matrices: Storage<Mat4x4f>,
    vectors4: Storage<Vec4f>,
  ) {
    this.floats = floats;
    this.ints = ints;
    this.uints = uints;
    this.matrices = matrices;
    this.vectors4 = vectors4;
  }
}
function mappings(res: MappingLayout, ctx: ComputeInvocation): void {
  const a: Vec3f = res.floats[0]; const b: Vec3f = res.floats[1];
  const add: Vec3f = a.add(b); const sub: Vec3f = a.sub(b); const mul: Vec3f = a.mul(b);
  const scale: Vec3f = a.scale(2.0); const dot: f32 = a.dot(b); const cross: Vec3f = a.cross(b);
  const length: f32 = a.length(); const normalized: Vec3f = a.normalize();
  const ia: Vec3i = res.ints[0]; const ib: Vec3i = res.ints[1];
  const iadd: Vec3i = ia.add(ib); const isub: Vec3i = ia.sub(ib); const imul: Vec3i = ia.mul(ib); const iscale: Vec3i = ia.scale(2);
  const ua: Vec3u = res.uints[0]; const ub: Vec3u = res.uints[1];
  const uadd: Vec3u = ua.add(ub); const usub: Vec3u = ua.sub(ub); const umul: Vec3u = ua.mul(ub); const uscale: Vec3u = ua.scale(2);
  const matrix: Mat4x4f = res.matrices[0]; const other: Mat4x4f = res.matrices[1]; const vector: Vec4f = res.vectors4[0];
  const mm: Mat4x4f = matrix.mul(other); const mv: Vec4f = matrix.mulVec(vector); const mt: Mat4x4f = matrix.transpose();
  Math.abs(-1.0); Math.min(1.0, 2.0); Math.max(1.0, 2.0); Math.floor(1.5);
  Math.ceil(1.5); Math.sqrt(4.0); Math.pow(2.0, 3.0); Math.exp(1.0);
  Math.log(1.0); Math.log2(2.0); Math.trunc(1.5); Math.sign(-1.0);
  Math.sin(1.0); Math.cos(1.0); Math.tan(1.0); Math.atan2(1.0, 2.0);
  Math.asin(0.5); Math.acos(0.5); Math.atan(0.5);
  Math.asinh(0.5); Math.acosh(2.0); Math.atanh(0.5);
  Math.sinh(1.0); Math.cosh(1.0); Math.tanh(1.0); Math.fround(1.25);
  const scalar: f32 = 0.5;
  const clamped: f32 = clamp(scalar, 0.0, 1.0); const mixed: f32 = mix(scalar, scalar, 0.5);
  const stepped: f32 = step(0.5, scalar); const smoothed: f32 = smoothstep(0.0, 1.0, scalar);
  const fractional: f32 = fract(scalar); const signed: f32 = sign(scalar);
}

const mappingPipeline: ComputePipelineSpec = computePipeline<MappingLayout>(mappings, { name: "mappingPipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "a + b",
        "a - b",
        "a * b",
        "a * 2.0f",
        "dot(a, b)",
        "cross(a, b)",
        "length(a)",
        "normalize(a)",
        "ia + ib",
        "ua + ub",
        "matrix * other",
        "matrix * vector",
        "transpose(matrix)",
        "abs(-1.0f)",
        "min(1.0f, 2.0f)",
        "max(1.0f, 2.0f)",
        "floor(1.5f)",
        "ceil(1.5f)",
        "sqrt(4.0f)",
        "pow(2.0f, 3.0f)",
        "exp(1.0f)",
        "log(1.0f)",
        "log2(2.0f)",
        "trunc(1.5f)",
        "sign(-1.0f)",
        "sin(1.0f)",
        "cos(1.0f)",
        "tan(1.0f)",
        "atan2(1.0f, 2.0f)",
        "asin(0.5f)",
        "acos(0.5f)",
        "atan(0.5f)",
        "asinh(0.5f)",
        "acosh(2.0f)",
        "atanh(0.5f)",
        "sinh(1.0f)",
        "cosh(1.0f)",
        "tanh(1.0f)",
        "1.25f;",
        "clamp(scalar, 0.0f, 1.0f)",
        "mix(scalar, scalar, 0.5f)",
        "step(0.5f, scalar)",
        "smoothstep(0.0f, 1.0f, scalar)",
        "fract(scalar)",
        "sign(scalar)",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
}

#[test]
fn conditional_preludes_stay_at_their_runtime_evaluation_site() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, Storage } from "./typegpu";
@ValueType class Pack {
  left: FixedArray<f32, 2>;
  right: FixedArray<f32, 2>;
  constructor(left: FixedArray<f32, 2>, right: FixedArray<f32, 2>) { this.left = left; this.right = right; }
}

class Layout { packs: Storage<Pack>; constructor(packs: Storage<Pack>) { this.packs = packs; } }
function control(res: Layout, ctx: ComputeInvocation): void {
  let i: u32 = 0;
  const flag: boolean = ctx.globalId.x == (0 as u32);
  while (i < (2 as u32) ? true : false) {
    const chosen: u32 = flag ? (i > (0 as u32) ? (2 as u32) : (1 as u32)) : (0 as u32);
    i += chosen;
  }
  for (let j: u32 = 0; j < (flag ? (2 as u32) : (1 as u32)); j += 1) { i += j; }
  const pack: Pack = res.packs[0];
  for (const value of (flag ? pack.left : pack.right)) { i += value as u32; }
}
const controlPipeline: ComputePipelineSpec = computePipeline<Layout>(control, { name: "controlPipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    let loop_start = wgsl
        .find("loop {")
        .expect("conditional while becomes a loop");
    let while_cond = wgsl
        .find("var _g_conditional_0: bool;")
        .expect("while conditional prelude exists");
    assert!(
        while_cond > loop_start,
        "while prelude escaped its loop:\n{wgsl}"
    );
    assert!(
        wgsl.contains("if (flag) {\n      var _g_conditional_1: u32;\n      if (i > u32(0i)) {"),
        "nested branch prelude escaped its branch:\n{wgsl}"
    );
    let for_loop = wgsl
        .find("var _g_conditional_3: u32;")
        .expect("for condition prelude exists");
    assert!(for_loop > wgsl.find("var j = 0u;").expect("for initializer"));
    let for_of_prelude = wgsl
        .find("var _g_conditional_4: array<f32, 2u>;")
        .expect("for-of subject prelude exists");
    let for_of = wgsl
        .find("for (var _g_value_index")
        .expect("for-of loop exists");
    assert!(
        for_of_prelude < for_of,
        "for-of prelude was not flushed:\n{wgsl}"
    );
}

#[test]
fn wgsl_shell_uses_the_typed_signature_and_literal_body() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, WgslShellSpec, computePipeline, wgslDeclarations, wgslShell } from "./typegpu";
class Layout { output: MutStorage<u32>; constructor(output: MutStorage<u32>) { this.output = output; } }
wgslDeclarations("const SHELL_BIAS: u32 = 7u;");
function addBias(input: u32): u32 { print(`host=${input}`); return input + 100; }
const shell: WgslShellSpec = wgslShell<(input: u32) => u32>(addBias, { body: "return input + SHELL_BIAS;" });
function kernel(res: Layout, ctx: ComputeInvocation): void { res.output[0] = addBias(5); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(
        wgsl.starts_with("const SHELL_BIAS: u32 = 7u;\n\n"),
        "{wgsl}"
    );
    assert!(
        wgsl.contains("fn addBias(input: u32) -> u32 {\n  return input + SHELL_BIAS;\n}"),
        "{wgsl}"
    );
    assert!(!wgsl.contains("input + 100"), "{wgsl}");
    assert!(!wgsl.contains("host="), "{wgsl}");
    assert!(wgsl.find("fn addBias").unwrap() < wgsl.find("@group").unwrap());
    let span = generated
        .wgsl_spans
        .iter()
        .find(|span| span.label == "shell addBias")
        .expect("shell span");
    assert_eq!(span.start_line, span.end_line);
    validate(wgsl);
}

#[test]
fn wgsl_shell_preserves_relative_indentation_and_empty_lines() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, WgslShellSpec, computePipeline, wgslShell } from "./typegpu";
class Layout { output: MutStorage<u32>; constructor(output: MutStorage<u32>) { this.output = output; } }
function choose(input: u32): u32 { return input; }
const shell: WgslShellSpec = wgslShell<(input: u32) => u32>(choose, {
  body: "    if (input > 0u) {\n      return input;\n\n    }\n    return 0u;",
});
function kernel(res: Layout, ctx: ComputeInvocation): void { res.output[0] = choose(1); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(
        wgsl.contains(
            "fn choose(input: u32) -> u32 {\n  if (input > 0u) {\n    return input;\n\n  }\n  return 0u;\n}"
        ),
        "{wgsl}"
    );
    assert!(!wgsl.lines().any(|line| line.ends_with(' ')), "{wgsl}");
    validate(wgsl);
}

#[test]
fn guarded_pipeline_emits_the_hidden_last_binding_and_three_axis_fence() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { output: MutStorage<u32>; constructor(output: MutStorage<u32>) { this.output = output; } }
function kernel(res: Layout, ctx: ComputeInvocation): void { res.output[ctx.globalId.x] = 9; }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [4, 2, 1], guarded: true });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(
        wgsl.contains("@group(0u) @binding(1u) var<uniform> pipeline_guard: vec3<u32>;"),
        "{wgsl}"
    );
    assert!(
        wgsl.contains("if (globalId.x < pipeline_guard.x && globalId.y < pipeline_guard.y && globalId.z < pipeline_guard.z)"),
        "{wgsl}"
    );
    assert!(
        generated.support_module.contains(
            "binding: 1, visibility: COMPUTE_VISIBILITY, kind: \"guard\", minBindingSize: 16"
        ),
        "{}",
        generated.support_module
    );
    assert!(!generated.support_module.contains("pipeline_guard!:"));
    assert!(
        generated
            .support_module
            .contains("  ], pipeline.guardBuffer(0));"),
        "{}",
        generated.support_module
    );
    validate(wgsl);
}

#[test]
fn k7_local_without_initializer_and_updates_emit_as_statements() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, MutStorage } from "./typegpu";
@ValueType class Item { value: u32; constructor(value: u32) { this.value = value; } }
class Layout { output: MutStorage<Item>; constructor(output: MutStorage<Item>) { this.output = output; } }
function declared(res: Layout, ctx: ComputeInvocation): void {
  let picked: u32;
  if (ctx.globalId.x > 2) { picked = 1; } else { picked = 2; }
  let count: u32 = 0;
  for (let i: u32 = 0; i < 4; i++) { count++; }
  --count;
  res.output[0] = new Item(picked + count);
}

const declaredPipeline: ComputePipelineSpec = computePipeline<Layout>(declared, { name: "declaredPipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "var picked: u32;",
        "picked = 1u;",
        "for (var i = 0u; i < 4u; i += 1u) {",
        "count += 1u;",
        "count -= 1u;",
    ] {
        assert!(wgsl.contains(expected), "missing `{expected}` in:\n{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn k7_for_steps_keep_their_hir_and_wgsl_shapes() {
    use subscript_compiler::{
        hir::{BinOp, ExprKind, Stmt, UpdateKind},
        CheckOptions,
    };
    let mut updates = Vec::new();
    for (update, expected_update) in [
        ("i++", Some(UpdateKind::Postfix)),
        ("i += 1", None),
        ("", None),
    ] {
        let source = format!(
            r#"
import {{ ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline }} from "./typegpu";
class Layout {{ out: MutStorage<u32>; constructor(out: MutStorage<u32>) {{ this.out = out; }} }}
function kernel(res: Layout, ctx: ComputeInvocation): void {{
  for (let i: u32 = 0; i < 2; {update}) {{ res.out[ctx.localIndex] = i; }}
}}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, {{ name: "pipeline", workgroupSize: [1, 1, 1] }});
"#
        );
        let files = support::source_files(SourceFile::entry("for-step.ts", &source));
        let module = subscript_compiler::check_program_with(&files, &CheckOptions::default())
            .expect("check for step");
        let kernel = module
            .functions
            .iter()
            .find(|function| function.name == "kernel")
            .expect("kernel");
        let Stmt::For { step, .. } = &kernel.body[0] else {
            panic!("expected for loop")
        };
        if update.is_empty() {
            assert!(step.is_empty());
        } else {
            let [Stmt::Expr(expr)] = step.as_slice() else {
                panic!("expected one expression statement")
            };
            let ExprKind::Assign { update, op, .. } = &expr.kind else {
                panic!("expected assignment")
            };
            assert_eq!(*update, expected_update);
            assert_eq!(*op, Some(BinOp::Add));
        }
        let wgsl = generate(&source).pipelines[0].1.clone();
        validate(&wgsl);
        if update.is_empty() {
            assert!(wgsl.contains("for (var i = 0u; i < 2u; )"), "{wgsl}");
        } else {
            updates.push(wgsl);
        }
    }
    assert_eq!(updates[0], updates[1]);
}

#[test]
fn multi_argument_array_push_lowers_to_seq() {
    use subscript_compiler::{
        hir::{ExprKind, Stmt},
        CheckOptions,
    };
    let files = [SourceFile::entry(
        "push.ts",
        "function append(values: u32[]): i32 { return values.push(1, 2); }",
    )];
    let module = subscript_compiler::check_program_with(&files, &CheckOptions::default())
        .expect("check array push");
    let append = module
        .functions
        .iter()
        .find(|function| function.name == "append")
        .expect("append");
    let Stmt::Return {
        value: Some(value), ..
    } = append.body.last().expect("return")
    else {
        panic!("expected return");
    };
    let ExprKind::Seq { effects, value } = &value.kind else {
        panic!("expected sequence");
    };
    assert_eq!(effects.len(), 1);
    for expression in [&effects[0], value.as_ref()] {
        assert!(
            matches!(&expression.kind, ExprKind::Call { callee: subscript_compiler::hir::Callee::Method { name, .. }, args: _, reference_writes: _, box_fill: _ } if name.source_name() == "push")
        );
    }
}

#[test]
fn k7_do_while_runs_condition_after_continue() {
    let source = r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { out: MutStorage<u32>; constructor(out: MutStorage<u32>) { this.out = out; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  let i: u32 = 0;
  do { i++; if (i == 1) { continue; } res.out[ctx.localIndex] = i; }
  while (ctx.localIndex == 0 ? i < 3 : i < 2);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;
    let generated = generate(source);
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("loop {"), "{wgsl}");
    assert!(wgsl.contains("continue;"), "{wgsl}");
    let continuing = wgsl.split_once("continuing {").expect("continuing").1;
    assert!(continuing.contains("var _g_conditional_0: bool;"), "{wgsl}");
    assert!(
        continuing.contains("break if !(_g_conditional_0);"),
        "{wgsl}"
    );
    validate(wgsl);
}

#[test]
fn k7_rejects_generator_for_of_before_helper_validation() {
    use subscript_compiler::{hir::Stmt, CheckOptions};
    let source = support::read(
        &support::root().join("crates/typegpu-gen/tests/fixtures/reject/k7-generator-for-of.ts"),
    );
    let files = support::source_files(SourceFile::entry("generator-for-of.ts", &source));
    let module = subscript_compiler::check_program_with(&files, &CheckOptions::default())
        .expect("check generator loop");
    let kernel = module
        .functions
        .iter()
        .find(|function| function.name == "kernel")
        .expect("kernel");
    assert!(matches!(kernel.body[0], Stmt::GeneratorForOf { .. }));
    let diagnostic = reject(&source);
    assert_eq!(
        diagnostic.message,
        "K7: statement is outside the current kernel subset (author)"
    );
}

#[test]
fn k7_rejects_a_for_step_with_synthetic_statements() {
    use subscript_compiler::{hir::Stmt, CheckOptions};
    let source = support::read(
        &support::root().join("crates/typegpu-gen/tests/fixtures/reject/k7-for-step-statements.ts"),
    );
    let files = support::source_files(SourceFile::entry("for-step-statements.ts", &source));
    let module = subscript_compiler::check_program_with(&files, &CheckOptions::default())
        .expect("check compound update");
    let kernel = module
        .functions
        .iter()
        .find(|function| function.name == "kernel")
        .expect("kernel");
    let Stmt::For { step, .. } = &kernel.body[0] else {
        panic!("expected for loop")
    };
    assert!(matches!(step.as_slice(), [Stmt::Let { .. }, Stmt::Expr(_)]));
    let diagnostic = reject(&source);
    assert_eq!(
        diagnostic.message,
        "K7: a `for` step must be one expression statement (author)"
    );
}

#[test]
fn k7_loop_form_for_runs_step_in_continuing() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { out: MutStorage<u32>; constructor(out: MutStorage<u32>) { this.out = out; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  for (let i: u32 = 0; i < (ctx.localIndex > (2 as u32) ? (4 as u32) : (8 as u32)); i++) {
    if (i == 1) { continue; }
    res.out[i] = i;
  }
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(
        wgsl.contains("continuing {\n        i += 1u;\n      }"),
        "{wgsl}"
    );
    validate(wgsl);
}

#[test]
fn k9_constructor_emits_arguments_in_field_order() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
@ValueType class P { a: f32; b: f32; constructor(b: f32, a: f32) { this.a = a; this.b = b; } }
class Layout { out: MutStorage<P>; constructor(out: MutStorage<P>) { this.out = out; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  res.out[ctx.localIndex] = new P(1.0, 5.0);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("P(5.0f, 1.0f)"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k9_constructor_body() {
    let source = include_str!("../fixtures/reject/k9-constructor-body.ts");
    let diagnostic = reject(source);
    assert!(diagnostic.message.starts_with("K9:"), "{diagnostic:?}");
    assert!(diagnostic.message.contains("`P`"));
}

#[test]
fn k9_constructor_missing_field() {
    let source = include_str!("../fixtures/reject/k9-constructor-missing-field.ts");
    let diagnostic = reject(source);
    assert!(diagnostic.message.starts_with("K9:"), "{diagnostic:?}");
    assert!(diagnostic.message.contains("`P`"));
}

#[test]
fn sc11_private_name() {
    let source = include_str!("../fixtures/reject/sc11-private-name.ts");
    let diagnostic = reject(source);
    assert!(diagnostic.message.starts_with("SC11:"), "{diagnostic:?}");
    assert!(diagnostic.message.contains("`P`"));
}

#[test]
fn k9_parameter_properties_emit_arguments_in_field_order() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
@ValueType class P { constructor(public a: f32, public b: f32) {} }
class Layout { out: MutStorage<P>; constructor(out: MutStorage<P>) { this.out = out; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  res.out[ctx.localIndex] = new P(1.0, 5.0);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("P(1.0f, 5.0f)"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k7_loop_form_for_keeps_step_prelude_in_continuing() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { out: MutStorage<u32>; constructor(out: MutStorage<u32>) { this.out = out; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  for (let i: u32 = 0; i < (ctx.localIndex > (2 as u32) ? (4 as u32) : (8 as u32)); i += (ctx.localIndex > (2 as u32) ? (1 as u32) : (2 as u32))) {
    if (i == 1) { continue; }
    res.out[i] = i;
  }
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    let continuing = wgsl.split_once("continuing {").expect("continuing block").1;
    assert!(continuing.contains("var _g_conditional_1: u32;"), "{wgsl}");
    assert!(continuing.contains("i += _g_conditional_1;"), "{wgsl}");
    assert!(!wgsl.contains("break if"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k7_logical_assignment_statement() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
import { Vec2b } from "./typegpu-types";
class Layout { out: MutStorage<u32>; constructor(out: MutStorage<u32>) { this.out = out; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  let p: boolean = ctx.localIndex == 0;
  p &&= ctx.localIndex < 2;
  p ||= false;
  let v: Vec2b = new Vec2b(true, false);
  v.x &&= p;
  v.y ||= p;
  if (v.x) { res.out[0] = 1; }
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for expected in [
        "if (p) {\n    p = localIndex < 2u;",
        "if (!(p)) {\n    p = false;",
        "if (v.x) {\n    v.x = p;",
        "if (!(v.y)) {\n    v.y = p;",
    ] {
        assert!(wgsl.contains(expected), "{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn k11_scalar_math_casts_and_folds() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { out: MutStorage<f32>; constructor(out: MutStorage<f32>) { this.out = out; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  const a: f32 = 1.0;
  const b: f32 = Math.max(a as f64, (a + 2.0) as f64) as f32;
  const c: f32 = Math.min(a as f64, b as f64, (b + 3.0) as f64) as f32;
  res.out[0] = Math.sqrt(c as f64) as f32;
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for text in ["max(a, a + 2.0f)", "min(min(a, b), b + 3.0f)", "sqrt(c)"] {
        assert!(wgsl.contains(text), "{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn k11_empty_math_calls() {
    for source in [
        include_str!("../fixtures/reject/k11-max-empty.ts"),
        include_str!("../fixtures/reject/k11-min-empty.ts"),
    ] {
        let diagnostic = reject(source);
        assert!(diagnostic.message.starts_with("K11:"), "{diagnostic:?}");
    }
}

#[test]
fn k11_isnan_diagnostic() {
    let diagnostic = reject(include_str!("../fixtures/reject/k11-isnan.ts"));
    assert!(diagnostic.message.starts_with("K11:"), "{diagnostic:?}");
    assert!(
        diagnostic
            .message
            .contains("NaN and infinity tests are not portable in WGSL"),
        "{diagnostic:?}"
    );
}

#[test]
fn k11_isfinite_diagnostic() {
    let diagnostic = reject(include_str!("../fixtures/reject/k11-isfinite.ts"));
    assert!(diagnostic.message.starts_with("K11:"), "{diagnostic:?}");
    assert!(
        diagnostic
            .message
            .contains("NaN and infinity tests are not portable in WGSL"),
        "{diagnostic:?}"
    );
}

#[test]
fn k11_number_isnan_diagnostic() {
    let diagnostic = reject(include_str!("../fixtures/reject/k11-number-isnan.ts"));
    assert!(diagnostic.message.starts_with("K11:"), "{diagnostic:?}");
    assert!(
        diagnostic
            .message
            .contains("NaN and infinity tests are not portable in WGSL"),
        "{diagnostic:?}"
    );
}

#[test]
fn k11_number_isfinite_diagnostic() {
    let diagnostic = reject(include_str!("../fixtures/reject/k11-number-isfinite.ts"));
    assert!(diagnostic.message.starts_with("K11:"), "{diagnostic:?}");
    assert!(
        diagnostic
            .message
            .contains("NaN and infinity tests are not portable in WGSL"),
        "{diagnostic:?}"
    );
}

#[test]
fn k32_enum_values_types_casts_and_exhaustive_switch() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { out: MutStorage<u32>; constructor(out: MutStorage<u32>) { this.out = out; } }
enum Mode { A = 2, B = 4 }
enum Signed { A = -1, B = 3 }
function identity(m: Mode): Mode { return m; }
function pick(m: Mode): u32 { switch (m) { case Mode.A: return 1; case Mode.B: return 2; } }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  const mode: Mode = identity(Mode.B);
  const signed: Signed = Signed.A;
  const a: i32 = mode as i32;
  const b: u32 = signed as u32;
  const c: i32 = signed as i32;
  res.out[0] = pick(mode) + (mode as u32) + b + (a as u32) + (c as u32);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for text in [
        "fn identity(m: u32) -> u32",
        "case 4u, default:",
        "let signed = -1i;",
        "let a = i32(mode);",
        "let b = u32(signed);",
        "let c = signed;",
    ] {
        assert!(wgsl.contains(text), "{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn k33_helper_forms() {
    let source = r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
import { Vec2f, Mat2x2f, vec2f } from "./typegpu-types";
class Layout { out: MutStorage<f32>; constructor(out: MutStorage<f32>) { this.out = out; } }
interface Scaled { scale(): f32; }
@ValueType class P implements Scaled { constructor(public v: f32) {} scale(): f32 { return this.v * 2.0; } }
@ValueType class Q implements Scaled { constructor(public v: f32) {} scale(): f32 { return this.v * 3.0; } }
function id<T>(x: T): T { return x; }
function first<A, B>(a: A, b: B): A { return a; }
function apply<T extends Scaled>(x: T): f32 { return x.scale(); }
function h1(): f32 { function f(x: f32): f32 { return x * 2.0; } return f(1.0); }
function h2(): f32 { function f(x: f32): f32 { return x * 3.0; } return f(1.0); }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  const v: Vec2f = id<Vec2f>(vec2f(1.0, 2.0));
  const matrix: Mat2x2f = id<Mat2x2f>(new Mat2x2f(v, v));
  const p: P = id<P>(new P(3.0));
  const pair: f32 = first<f32, u32>(2.0, 3);
  res.out[0] = id<f32>(1.0) + (id<u32>(2) as f32) + apply(p) + apply(new Q(4.0)) + p.scale() + h1() + h2() + matrix.mulVec(v).x + pair;
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;
    let generated = generate(source);
    let wgsl = &generated.pipelines[0].1;
    for text in [
        "fn id_f32(",
        "fn id_u32(",
        "fn id_Vec2f(x: vec2<f32>) -> vec2<f32>",
        "fn id_Mat2x2f(x: mat2x2<f32>) -> mat2x2<f32>",
        "fn id_P(x: P) -> P",
        "fn first_f32_u32(a: f32, b: u32) -> f32",
        "fn P_scale(self_: P)",
        "fn apply_P(",
        "fn apply_Q(",
        "fn Q_scale(self_: Q)",
        "fn h1_f(",
        "fn h2_f(",
        "return self_.v * 2.0f;",
        "P_scale(x)",
    ] {
        assert!(wgsl.contains(text), "{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn k33_this_write_fixture() {
    let diagnostic = reject(include_str!("../fixtures/reject/k33-this-write.ts"));
    assert!(diagnostic.message.starts_with("K33:"), "{diagnostic:?}");
    assert!(
        diagnostic.message.contains("cannot write a field of this"),
        "{diagnostic:?}"
    );
}

#[test]
fn k33_name_collision_fixture() {
    let diagnostic = reject(include_str!("../fixtures/reject/k33-name-collision.ts"));
    assert!(diagnostic.message.starts_with("K14:"), "{diagnostic:?}");
    assert!(
        diagnostic
            .message
            .contains("two program declarations share the source name `id_u32`"),
        "{diagnostic:?}"
    );
}

#[test]
fn k7_logical_assignment_value_fixture() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k7-logical-assignment-value.ts"
    ));
    assert!(diagnostic.message.starts_with("K7:"), "{diagnostic:?}");
    assert!(
        diagnostic
            .message
            .contains("an assignment is used as a value"),
        "{diagnostic:?}"
    );
}

#[test]
fn k33_method_receiver_keeps_parameter_names_distinct() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
@ValueType class P {
  constructor(public value: f32) {}
  plus(self_: f32): f32 { return this.value + self_; }
}
class Layout { out: MutStorage<f32>; constructor(out: MutStorage<f32>) { this.out = out; } }
function kernel(res: Layout, ctx: ComputeInvocation): void { res.out[0] = new P(2.0).plus(3.0); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(
        wgsl.contains("fn P_plus(self_: P, self__: f32) -> f32"),
        "{wgsl}"
    );
    assert!(wgsl.contains("return self_.value + self__;"), "{wgsl}");
    assert!(wgsl.contains("P_plus(P(2.0f), 3.0f)"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k33_generic_local_function_keeps_its_enclosing_name() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { out: MutStorage<u32>; constructor(out: MutStorage<u32>) { this.out = out; } }
function outer(): u32 { function id<T>(x: T): T { return x; } return id<u32>(2); }
function kernel(res: Layout, ctx: ComputeInvocation): void { res.out[0] = outer(); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("fn outer_id_u32("), "{wgsl}");
    assert!(wgsl.contains("return outer_id_u32(2u);"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k33_name_collision_schema() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k33-name-collision-schema.ts"
    ));
    assert!(diagnostic.message.starts_with("K14:"), "{diagnostic:?}");
    assert!(diagnostic.message.contains("`id_f32`"), "{diagnostic:?}");
}

#[test]
fn k33_name_collision_binding() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k33-name-collision-binding.ts"
    ));
    assert!(diagnostic.message.starts_with("K14:"), "{diagnostic:?}");
    assert!(diagnostic.message.contains("`id_u32`"), "{diagnostic:?}");
}

#[test]
fn k33_name_collision_method() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k33-name-collision-method.ts"
    ));
    assert!(diagnostic.message.starts_with("K14:"), "{diagnostic:?}");
    assert!(diagnostic.message.contains("`P_read`"), "{diagnostic:?}");
}

#[test]
fn k33_name_collision_local() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k33-name-collision-local.ts"
    ));
    assert!(diagnostic.message.starts_with("K14:"), "{diagnostic:?}");
    assert!(
        diagnostic.message.contains("`outer_local`"),
        "{diagnostic:?}"
    );
}

#[test]
fn k22_logical_assignments_taint_locals_and_fields() {
    for body in [
        "let p: boolean = true; p &&= ctx.localIndex == 0; if (p) { workgroupBarrier(); }",
        "let p: boolean = false; p ||= ctx.localIndex == 0; if (p) { workgroupBarrier(); }",
        "let p = new Vec2b(true, false); p.x &&= ctx.localIndex == 0; if (p.x) { workgroupBarrier(); }",
        "let p = new Vec2b(true, false); p.y ||= ctx.localIndex == 0; if (p.y) { workgroupBarrier(); }",
    ] {
        let source = format!(r#"
import {{ ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline, workgroupBarrier }} from "./typegpu";
import {{ Vec2b }} from "./typegpu-types";
class Layout {{ constructor(public out: MutStorage<u32>) {{}} }}
function kernel(res: Layout, ctx: ComputeInvocation): void {{ {body} }}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, {{ name: "pipeline", workgroupSize: [1, 1, 1] }});
"#);
        let diagnostic = reject(&source);
        assert!(diagnostic.message.starts_with("K22:"), "{diagnostic:?}");
    }
}

#[test]
fn k22_do_while_uses_while_uniformity_rules() {
    let source = r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline, workgroupBarrier } from "./typegpu";
class Layout { constructor(public out: MutStorage<u32>) {} }
function kernel(res: Layout, ctx: ComputeInvocation): void {
  let i: u32 = 0;
  do { workgroupBarrier(); i++; } while (i < 2);
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;
    let generated = generate(source);
    validate(&generated.pipelines[0].1);
    let diagnostic = reject(&source.replace("i < 2", "i < ctx.localIndex"));
    assert!(diagnostic.message.starts_with("K22:"), "{diagnostic:?}");
}

#[test]
fn k32_signed_enum_switch_and_boundary_members() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { constructor(public out: MutStorage<i32>) {} }
enum Signed { Low = -2147483648, High = 2147483647 }
function choose(value: Signed): i32 {
  switch (value) { case Signed.Low: return -1; case Signed.High: return 1; }
}
function kernel(res: Layout, ctx: ComputeInvocation): void {
  const low: Signed = Signed.Low;
  if (low != Signed.High && low == Signed.Low) { res.out[0] = choose(low); }
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    for text in [
        "fn choose(value: i32) -> i32",
        "case (-2147483647i - 1i):",
        "case 2147483647i, default:",
        "low != 2147483647i",
        "low == (-2147483647i - 1i)",
    ] {
        assert!(wgsl.contains(text), "{wgsl}");
    }
    validate(wgsl);
}

#[test]
fn k33_receiver_reserves_the_source_name_self() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
@ValueType class P {
  constructor(public value: f32) {}
  plus(self: f32): f32 { return this.value + self; }
}
class Layout { out: MutStorage<f32>; constructor(out: MutStorage<f32>) { this.out = out; } }
function kernel(res: Layout, ctx: ComputeInvocation): void { res.out[0] = new P(2.0).plus(3.0); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(
        wgsl.contains("fn P_plus(self_: P, self__: f32) -> f32"),
        "{wgsl}"
    );
    assert!(wgsl.contains("return self_.value + self__;"), "{wgsl}");
    assert!(wgsl.contains("P_plus(P(2.0f), 3.0f)"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k33_receiver_does_not_shadow_a_module_helper() {
    let generated = generate(
        r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
@ValueType class P { constructor(public value: f32) {} read(): f32 { return this.value; } }
class Layout { constructor(public out: MutStorage<f32>) {} }
function self(): f32 { return 1.0; }
function kernel(res: Layout, ctx: ComputeInvocation): void { res.out[0] = new P(2.0).read() + self(); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("fn P_read(self__: P) -> f32"), "{wgsl}");
    assert!(wgsl.contains("return self__.value;"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k33_value_method_on_a_storage_copy() {
    let generated = generate(
        r#"
import { ComputeInvocation, computePipeline, ComputePipelineSpec, Storage } from "./typegpu";
@ValueType class Item { value: f32; constructor(value: f32) { this.value = value; } double(): f32 { return this.value * 2.0; } }
class Layout { input: Storage<Item>; constructor(input: Storage<Item>) { this.input = input; } }
function kernel(res: Layout, ctx: ComputeInvocation): void { const item: Item = res.input[0]; const doubled: f32 = item.double(); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(
        wgsl.contains("fn Item_double(self_: Item) -> f32"),
        "{wgsl}"
    );
    assert!(wgsl.contains("let doubled = Item_double(item);"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k33_fragment_value_method_uses_a_helper() {
    let generated = generate(
        r#"
import { FragmentInvocation, renderPipeline, RenderPipelineSpec, VertexInvocation } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
@ValueType class Vertex { position: Vec2f; constructor(position: Vec2f) { this.position = position; } }
@ValueType class Varyings { position: Vec4f; constructor(position: Vec4f) { this.position = position; } }
function vert(value: Vertex, ctx: VertexInvocation): Varyings { return new Varyings(new Vec4f(value.position.x, value.position.y, 0.0, 1.0)); }
@ValueType class Sample { value: Vec4f; constructor(value: Vec4f) { this.value = value; } textureSample(): Vec4f { return this.value; } }
function frag(input: Varyings, ctx: FragmentInvocation): Vec4f { const sample = new Sample(input.position); return sample.textureSample(); }
const pipeline: RenderPipelineSpec = renderPipeline<Vertex, Varyings, Vec4f>(vert, frag, { format: "rgba8unorm" });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(
        wgsl.contains("fn Sample_textureSample(self_: Sample) -> vec4<f32>"),
        "{wgsl}"
    );
    assert!(
        wgsl.contains("return Sample_textureSample(sample);"),
        "{wgsl}"
    );
    validate(wgsl);
}

#[test]
fn k10_sampler_host_method_fixture() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k10-sampler-host-method.ts"
    ));
    assert!(diagnostic.message.starts_with("K10:"), "{diagnostic:?}");
    assert!(diagnostic.message.contains("isNearest"), "{diagnostic:?}");
}

#[test]
fn k33_name_collision_vertex() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k33-name-collision-vertex.ts"
    ));
    assert!(diagnostic.message.starts_with("K14:"), "{diagnostic:?}");
    assert!(diagnostic.message.contains("`id_f32`"), "{diagnostic:?}");
}

#[test]
fn k33_name_collision_varyings() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k33-name-collision-varyings.ts"
    ));
    assert!(diagnostic.message.starts_with("K14:"), "{diagnostic:?}");
    assert!(diagnostic.message.contains("`id_f32`"), "{diagnostic:?}");
}

#[test]
fn k18_repeated_literal_switch_selector() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k18-duplicate-literal-case.ts"
    ));
    assert!(diagnostic.message.starts_with("K18:"), "{diagnostic:?}");
    assert!(
        diagnostic
            .message
            .contains("repeated switch selector value 1"),
        "{diagnostic:?}"
    );
}

#[test]
fn k18_repeated_enum_switch_selector() {
    let diagnostic = reject(include_str!(
        "../fixtures/reject/k18-duplicate-enum-case.ts"
    ));
    assert!(diagnostic.message.starts_with("K18:"), "{diagnostic:?}");
    assert!(
        diagnostic
            .message
            .contains("repeated switch selector value 1"),
        "{diagnostic:?}"
    );
}

#[test]
fn k11_non_finite_literals() {
    let source = include_str!("../fixtures/reject/k11-non-finite-literal.ts");
    for literal in ["Infinity", "-Infinity", "NaN"] {
        let diagnostic = reject(&source.replace("Infinity", literal));
        assert!(diagnostic.message.starts_with("K11:"), "{diagnostic:?}");
        assert!(
            diagnostic
                .message
                .contains(&format!("non-finite float literal {literal}")),
            "{diagnostic:?}"
        );
    }
}

#[test]
fn k18_empty_last_switch_case() {
    let generated = generate(
        r#"import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { constructor(public out: MutStorage<f32>) {} }
enum E { A = 1, B = 2, C = 3 }
function kernel(res: Layout, ctx: ComputeInvocation): void { const e: E = E.A; switch (e) { case E.A: break; case E.B: break; case E.C: } }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#,
    );
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("case 3u, default: {\n"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k11_single_argument_max() {
    single_argument_math("max");
}

#[test]
fn k11_single_argument_min() {
    single_argument_math("min");
}

fn single_argument_math(name: &str) {
    let source = r#"import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { constructor(public out: MutStorage<f32>) {} }

function kernel(res: Layout, ctx: ComputeInvocation): void { const x: f32 = 2.0; res.out[0] = Math.NAME(x as f64) as f32; res.out[1] = x as f64 as f32; res.out[2] = 2.0 * ((x + 1.0) as f64 as f32); }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;
    let generated = generate(&source.replace("NAME", name));
    let wgsl = &generated.pipelines[0].1;
    assert!(wgsl.contains("out[0u] = x;"), "{wgsl}");
    assert!(wgsl.contains("out[1u] = x;"), "{wgsl}");
    assert!(wgsl.contains("out[2u] = 2.0f * (x + 1.0f);"), "{wgsl}");
    validate(wgsl);
}

#[test]
fn k12_rejects_other_f64_casts() {
    let source = r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { constructor(public out: MutStorage<f32>) {} }
function kernel(res: Layout, ctx: ComputeInvocation): void { const x: f32 = 2.0; BODY }
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;
    for body in [
        "const y: f64 = x as f64;",
        "res.out[0] = (1 as i32) as f64 as f32;",
        "res.out[0] = (1 as u32) as f64 as f32;",
        "res.out[0] = (x as f64) as i32 as f32;",
        "res.out[0] = (x as f64) + 1.0 as f32;",
    ] {
        let diagnostic = reject(&source.replace("BODY", body));
        assert!(
            diagnostic.message.starts_with("K12:"),
            "{body}: {diagnostic:?}"
        );
    }
}

#[test]
fn k18_constant_switch_selectors_use_their_values() {
    let source = r#"
import { ComputeInvocation, ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { constructor(public out: MutStorage<f32>) {} }
const first: i32 = -2;
function kernel(res: Layout, ctx: ComputeInvocation): void {
  switch (ctx.localIndex as i32) { case first: break; case -1: break; default: }
}
const pipeline: ComputePipelineSpec = computePipeline<Layout>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;
    let generated = generate(source);
    validate(&generated.pipelines[0].1);
    let diagnostic = reject(&source.replace("case -1:", "case -2:"));
    assert!(
        diagnostic
            .message
            .contains("K18: repeated switch selector value -2"),
        "{diagnostic:?}"
    );
}

#[test]
fn absent_compute_parameters_keep_declared_layouts_without_builtins() {
    for count in 1..=4 {
        for present in 0..=count {
            let classes = (0..count)
                .map(|index| {
                    format!(
                        "class L{index} {{ constructor(public data{index}: Storage<u32>) {{}} }}"
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let types = (0..count)
                .map(|index| format!("L{index}"))
                .collect::<Vec<_>>()
                .join(", ");
            let params = (0..present)
                .map(|index| format!("res{index}: L{index}"))
                .collect::<Vec<_>>()
                .join(", ");
            let form = if count == 1 {
                "computePipeline".to_owned()
            } else {
                format!("computePipeline{count}")
            };
            let generated = generate(&format!(
                r#"
import {{ {form}, Storage }} from "./typegpu";
{classes}
function kernel({params}): void {{}}
const pipe = {form}<{types}>(kernel, {{ name: "pipe", workgroupSize: [1, 1, 1] }});
"#
            ));
            let wgsl = &generated.pipelines[0].1;
            assert!(wgsl.contains("fn kernel()"), "{wgsl}");
            assert!(!wgsl.contains("@builtin"), "{wgsl}");
            for group in 0..count {
                assert!(
                    wgsl.contains(&format!("@group({group}u) @binding(0u)")),
                    "{wgsl}"
                );
                assert!(generated
                    .support_module
                    .contains(&format!("pipe_LAYOUT{group}")));
            }
            validate(wgsl);
        }
    }
}

#[test]
fn source_forwarding_lambdas_keep_the_k1_diagnostic() {
    for lambda in ["(res: Layout): void => kernel(res)", "(): void => empty()"] {
        let error = reject(&format!(
            r#"
import {{ computePipeline, Storage }} from "./typegpu";
class Layout {{ constructor(public data: Storage<u32>) {{}} }}
function kernel(res: Layout): void {{}}
function empty(): void {{}}
const pipe = computePipeline<Layout>({lambda}, {{ name: "pipe", workgroupSize: [1, 1, 1] }});
"#
        ));
        assert_eq!(
            error.message,
            "K1: pipeline kernel is not a named function (author)"
        );
    }
}

#[test]
fn value_returning_kernels_name_the_function_and_result_type() {
    for params in ["res: Layout, ctx: ComputeInvocation", "res: Layout", ""] {
        let error = reject(&format!(
            r#"
import {{ ComputeInvocation, computePipeline, Storage }} from "./typegpu";
class Layout {{ constructor(public data: Storage<u32>) {{}} }}
function kernel({params}): f32 {{ return 0.0; }}
const pipe = computePipeline<Layout>(kernel, {{ name: "pipe", workgroupSize: [1, 1, 1] }});
"#
        ));
        assert_eq!(
            error.message,
            "K1: kernel `kernel` returns `f32`; a kernel returns void (author)"
        );
    }
}

const CALL_KERNEL: &str = r#"
import { ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
class Layout { constructor(public output: MutStorage<u32>) {} }
DECLARATIONS
function kernel(res: Layout): void { BODY }
const pipeline: ComputePipelineSpec = computePipeline(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;

fn check_calls(declarations: &str, body: &str, expected: &[&str]) {
    let source = CALL_KERNEL
        .replace("DECLARATIONS", declarations)
        .replace("BODY", body);
    let wgsl = &generate(&source).pipelines[0].1;
    validate(wgsl);
    for text in expected {
        assert!(wgsl.contains(text), "missing {text} in {wgsl}");
    }
}

#[test]
fn call_shapes_helper_default_and_explicit_zero() {
    check_calls(
        "function pair(a: u32, b: u32 = 7): u32 { return a + b; }",
        "res.output[0] = pair(2); res.output[1] = pair(2, 0);",
        &["pair(2u, 7u)", "pair(2u, 0u)"],
    );
}

#[test]
fn call_shapes_generic_and_local_defaults() {
    check_calls(
        "function choose<T>(x: T, b: u32 = 7): u32 { return b; }",
        "function inner(b: u32 = 7): u32 { return b; } res.output[0] = choose<u32>(1) + inner();",
        &["choose_u32(1u, 7u)", "inner(7u)"],
    );
}

#[test]
fn call_shapes_method_and_constructor_defaults() {
    check_calls("@ValueType class Sample { constructor(public value: u32 = 7) {} plus(b: u32 = 7): u32 { return this.value + b; } }",
        "const s = new Sample(); res.output[0] = s.plus();", &["Sample(7u)", "Sample_plus(s, 7u)"]);
}

#[test]
fn call_shapes_default_reaches_helper_and_global() {
    check_calls("const bias: u32 = 5; function offset(): u32 { return 2; } function pair(b: u32 = offset() + bias): u32 { return b; }",
        "res.output[0] = pair();", &["pair(offset() + bias)"]);
}

const BATCH_TYPES: &str = r#"
@ValueType class Item { constructor(public value: u32) {} }
@ValueType class Batch { constructor(public slots: FixedArray<Item, 2>, public scale: f32) {} }
"#;

fn check_batch(types: &str, source: &str) {
    let wgsl = &generate(&source.replace("TYPES", types)).pipelines[0].1;
    validate(wgsl);
    assert_eq!(wgsl.matches("struct Item {").count(), 1);
}

const COPY_BATCH: &str = r#"
import { MutStorage, ComputePipelineSpec, computePipeline } from "./typegpu";
TYPES
class Layout { constructor(public data: MutStorage<Batch>) {} }
function copy(res: Layout): void { res.data[1] = res.data[0]; }
const pipeline: ComputePipelineSpec = computePipeline(copy, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;

#[test]
fn call_shapes_array_child_compute() {
    check_batch(BATCH_TYPES, COPY_BATCH);
}

#[test]
fn compute_struct_order_follows_members_through_arrays() {
    let types = r#"
@ValueType class B { constructor(public value: u32) {} }
@ValueType class C { constructor(public value: u32) {} }
@ValueType class Inner { constructor(public value: u32) {} }
@ValueType class A { constructor(public items: FixedArray<Inner, 2>, public c: C, public b: B) {} }
"#;
    let source = COPY_BATCH
        .replace("MutStorage<Batch>", "MutStorage<A>")
        .replace("TYPES", types);
    let wgsl = &generate(&source).pipelines[0].1;
    let structs: Vec<_> = wgsl
        .lines()
        .filter_map(|line| line.strip_prefix("struct "))
        .collect();
    assert_eq!(structs, ["A {", "Inner {", "C {", "B {"]);
    validate(wgsl);
}

#[test]
fn call_shapes_nested_array_child() {
    check_batch(
        &BATCH_TYPES.replace("FixedArray<Item, 2>", "FixedArray<FixedArray<Item, 2>, 2>"),
        COPY_BATCH,
    );
}

#[test]
fn call_shapes_array_child_render() {
    check_batch(
        BATCH_TYPES,
        r#"
import { Storage, RenderPipelineSpec, renderPipelineL } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
TYPES
@ValueType class Vertex { constructor(public xy: Vec2f) {} }
@ValueType class Varyings { constructor(public position: Vec4f) {} }
class Layout { constructor(public data: Storage<Batch>) {} }
function vert(res: Layout, vertex: Vertex): Varyings { return new Varyings(new Vec4f(vertex.xy.x, vertex.xy.y, 0.0, 1.0)); }
function frag(res: Layout, input: Varyings): Vec4f { return new Vec4f(res.data[0].scale, 0.0, 0.0, 1.0); }
const pipeline: RenderPipelineSpec = renderPipelineL(vert, frag, { format: "rgba8unorm" });
"#,
    );
}

const COPY_PIXELS: &str = r#"
import { Storage, MutStorage, ComputePipelineSpec, computePipeline2 } from "./typegpu";
class A { constructor(public pixels: Storage<u32>) {} }
class B { constructor(public pixels: MutStorage<u32>) {} }
function copy(a: A, b: B): void { b.pixels[0] = a.pixels[0]; }
const pipeline: ComputePipelineSpec = computePipeline2<A, B>(copy, { name: "pipeline", workgroupSize: [1, 1, 1] });
"#;

fn check_pixels(source: &str, read_name: &str, access: &str) {
    let wgsl = &generate(source).pipelines[0].1;
    validate(wgsl);
    for text in [
        format!("@group(0u) @binding(0u) var<storage, {access}> {read_name}:"),
        "@group(1u) @binding(0u) var<storage, read_write> pixels_1:".to_owned(),
        format!("pixels_1[0u] = {read_name}[0u];"),
    ] {
        assert!(wgsl.contains(&text), "missing {text} in {wgsl}");
    }
}

#[test]
fn call_shapes_shared_fields() {
    check_pixels(COPY_PIXELS, "pixels_0", "read");
}

#[test]
fn call_shapes_repeated_layout() {
    check_pixels(
        &COPY_PIXELS
            .replace("a: A", "a: B")
            .replace("<A, B>", "<B, B>"),
        "pixels_0",
        "read_write",
    );
}

#[test]
fn call_shapes_generated_binding_collision() {
    let source = COPY_PIXELS
        .replace(
            "function copy",
            "function pixels_0(): u32 { return 1; } function copy",
        )
        .replace("= a.pixels[0];", "= a.pixels[0]; b.pixels[1] = pixels_0();");
    check_pixels(&source, "pixels_0_", "read");
}

mod evaluation_order;
mod matrix_columns;
mod written_parameters;
