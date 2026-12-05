//! J16 guard emission from a joined descriptor and method plan.

use super::*;

#[test]
#[allow(clippy::expect_used)]
fn descriptor_and_method_guards_check_wrappers_before_lowering() {
    let definitions = weedle::parse(
        r#"
        interface GPU { GPUItem make(GPUBatch batch, GPUItem? previous); };
        interface GPUItem {};
        dictionary GPUBatch { required sequence<GPUEntry> entries; };
        dictionary GPUEntry { required sequence<GPUItem> items; };
    "#,
    )
    .expect("fixture IDL");
    let idl = IdlModel::from_definitions(&definitions, &[]).expect("fixture definitions");
    let mirror = MirrorModel::parse(r#"
interface SubscriptTypegpuInstance {
  readonly brand: never;
}
interface SubscriptTypegpuItem {
  readonly brand: never;
}
declare class SubscriptTypegpuBatch {
  entries: SubscriptTypegpuEntry[];
  constructor(entries: SubscriptTypegpuEntry[]);
}
declare class SubscriptTypegpuEntry {
  items: SubscriptTypegpuItem[];
  constructor(items: SubscriptTypegpuItem[]);
}
declare function subscript_typegpu_create_instance(): SubscriptTypegpuInstance;
declare function subscript_typegpu_instance_process_events(instance: SubscriptTypegpuInstance): void;
declare function subscript_typegpu_future_status(instance: SubscriptTypegpuInstance, future: SubscriptTypegpuFutureId): i32;
declare function subscript_typegpu_future_drop(instance: SubscriptTypegpuInstance, future: SubscriptTypegpuFutureId): void;
declare function subscript_typegpu_instance_null(): SubscriptTypegpuInstance;
declare function subscript_typegpu_instance_release(instance: SubscriptTypegpuInstance): void;
declare function subscript_typegpu_item_null(): SubscriptTypegpuItem;
declare function subscript_typegpu_item_release(item: SubscriptTypegpuItem): void;
declare function subscript_typegpu_instance_make(instance: SubscriptTypegpuInstance, batch: SubscriptTypegpuBatch, previous: SubscriptTypegpuItem | null): SubscriptTypegpuItem;
"#).expect("fixture mirror");
    let policy = toml::from_str(r#"
interfaces = ["GPU", "GPUItem"]
dictionaries = ["GPUBatch", "GPUEntry"]
namespaces = []
namespace_reason = "fixture namespaces"
singleton_interface = "GPU"
singleton_boundary = "Instance"
singleton_name = "gpu"
singleton_reason = "fixture singleton"
manual_dispose_reason = "fixture disposal"
generate = [
    { member = "GPU.make", pattern = "operation" },
    { member = "GPUBatch.entries", pattern = "dictionary-field" },
]
deviations = [{ member = "GPUEntry.items", pattern = "dictionary-handle-array", reason = "the boundary takes an array of handles" }]
"#).expect("fixture policy");
    let mut plan = build_plan(&idl, &mirror, policy).expect("joined fixture");
    let api = render(&plan).expect("wrapper methods");
    assert!(api.contains(
        "if (!checkGPUBatch(batch, \"GPU.make\")) {\n      return GPUItem.disposedResult();"
    ));
    assert!(api.contains("if (previous != null) {\n      if (previous.disposed) {\n        recordUsageError(\"GPU.make\" + \": GPUItem is disposed\");\n        return GPUItem.disposedResult();"));
    assert!(api.contains("const result = new GPUItem(nullItem);\n    result.disposedValue = true;\n    return result;"));
    let drain = "  nextUsageError(): string | null {";
    assert_eq!(api.matches(drain).count(), 1);
    let (_, singleton) = api
        .split_once("export class GPU {")
        .expect("singleton class");
    assert!(singleton
        .split_once("\n}")
        .expect("end of singleton")
        .0
        .contains(drain));

    // The pinned boundary has no nullable handle arrays. Exercise that field type
    // directly in the guard emitter without changing the boundary conversion.
    let items = plan
        .descriptors
        .iter_mut()
        .find(|d| d.name == "GPUEntry")
        .and_then(|d| d.fields.iter_mut().find(|f| f.name == "items"))
        .expect("nested wrapper array");
    items.ty.push_str(" | null");
    let mut helpers = String::new();
    UsageChecks::new(&plan).render_helpers(&mut helpers, &plan);
    assert!(helpers.contains("for (const entriesItem of entries) {\n    if (!checkGPUEntry(entriesItem, member)) {\n      return false;"));
    assert!(helpers.contains("const items: GPUItem[] | null = value.items;\n  if (items != null) {\n    for (const itemsItem of items) {\n      if (itemsItem.disposed) {\n        recordUsageError(member + \": GPUItem is disposed\");\n        return false;"));
}
