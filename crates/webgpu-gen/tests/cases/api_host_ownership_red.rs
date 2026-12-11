//! J13's host-owned device seam is policy-required and fail-loud.

use std::path::Path;

use crate::support;

fn repo_file(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("repo root")
        .to_path_buf()
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {relative}: {error}"))
}

fn gpuweb() -> String {
    subscript_typegpu_webgpu_gen::GPUWEB_IDL_INPUTS
        .iter()
        .map(|relative| repo_file(relative))
        .collect::<Vec<_>>()
        .join("\n")
}

fn red(policy: &str, expected: &str) {
    let error = subscript_typegpu_webgpu_gen::generate_api(
        &gpuweb(),
        &support::require_base_mirror!(),
        policy,
    )
    .expect_err("invalid host-ownership fixture unexpectedly generated")
    .to_string();
    eprintln!("{error}");
    assert_eq!(error, expected);
}

#[test]
fn cached_queue_constructor_requires_an_ownership_deviation() {
    let mut policy = repo_file("crates/webgpu-gen/policy.toml");
    let start = policy
        .find("[[api.deviations]]\nmember = \"GPUDevice.@constructor\"")
        .expect("constructor row");
    let end = start + policy[start..].find("\n\n").expect("row end") + 2;
    policy.replace_range(start..end, "");
    red(
        &policy,
        "api policy error (unpoliced): `GPUDevice.@constructor` is reachable from the selected IDL subset but is neither generated, deviation-rowed, nor excluded",
    );
}

#[test]
fn device_ownership_deviation_requires_the_borrowed_device_pattern() {
    let policy = repo_file("crates/webgpu-gen/policy.toml").replace(
        "member = \"GPUDevice.@constructor\"\npattern = \"borrowed-device\"",
        "member = \"GPUDevice.@constructor\"\npattern = \"operation\"",
    );
    red(
        &policy,
        "api policy error (invalid): `GPUDevice.@constructor`: device ownership transfer requires pattern `borrowed-device`, found `operation`",
    );
}

#[test]
fn device_ownership_deviation_rejects_unconsumed_controls() {
    let policy = repo_file("crates/webgpu-gen/policy.toml").replace(
        "pattern = \"borrowed-device\"\nreason =",
        "pattern = \"borrowed-device\"\nnullable_return = true\nreason =",
    );
    red(
        &policy,
        "api policy error (invalid): `GPUDevice.@constructor`: borrowed-device accepts only member, pattern, and reason",
    );
}

#[test]
fn adapter_constructor_requires_an_ownership_deviation() {
    let mut policy = repo_file("crates/webgpu-gen/policy.toml");
    let start = policy
        .find("[[api.deviations]]\nmember = \"GPUAdapter.@constructor\"")
        .expect("constructor row");
    let end = start + policy[start..].find("\n\n").expect("row end") + 2;
    policy.replace_range(start..end, "");
    red(
        &policy,
        "api policy error (unpoliced): `GPUAdapter.@constructor` is reachable from the selected IDL subset but is neither generated, deviation-rowed, nor excluded",
    );
}

#[test]
fn adapter_ownership_deviation_requires_the_borrowed_adapter_pattern() {
    let policy = repo_file("crates/webgpu-gen/policy.toml").replace(
        "member = \"GPUAdapter.@constructor\"\npattern = \"borrowed-adapter\"",
        "member = \"GPUAdapter.@constructor\"\npattern = \"operation\"",
    );
    red(
        &policy,
        "api policy error (invalid): `GPUAdapter.@constructor`: adapter ownership transfer requires pattern `borrowed-adapter`, found `operation`",
    );
}

#[test]
fn adapter_ownership_deviation_rejects_unconsumed_controls() {
    let policy = repo_file("crates/webgpu-gen/policy.toml").replace(
        "pattern = \"borrowed-adapter\"\nreason =",
        "pattern = \"borrowed-adapter\"\nnullable_return = true\nreason =",
    );
    red(
        &policy,
        "api policy error (invalid): `GPUAdapter.@constructor`: borrowed-adapter accepts only member, pattern, and reason",
    );
}

#[test]
fn device_creation_policy_row_is_unknown() {
    let mut policy = repo_file("crates/webgpu-gen/policy.toml");
    policy.push_str(
        r#"
[[api.deviations]]
member = "GPUDeviceCreation.@interface"
pattern = "device-creation-interface"
reason = "Device creation interface."
"#,
    );
    red(&policy, "api policy error (unknown): policy names `GPUDeviceCreation.@interface` but the selected IDL/mirror join has no such construct");
}

#[test]
fn borrowed_device_guards_destroy_and_releases_only_its_queue() {
    let api = subscript_typegpu_webgpu_gen::generate_api(
        &gpuweb(),
        &support::require_base_mirror!(),
        &repo_file("crates/webgpu-gen/policy.toml"),
    )
    .expect("generate borrowed device")
    .source;
    let device = api
        .split_once("export class GPUDevice {")
        .expect("GPUDevice declaration")
        .1
        .split_once("\n}\n")
        .expect("GPUDevice body")
        .0;
    assert_eq!(
        device
            .matches("subscript_typegpu_device_get_queue(this.device)")
            .count(),
        1
    );
    assert!(device.contains("  private queueValue: GPUQueue;"));
    assert!(device.contains("get queue(): GPUQueue {\n    return this.queueValue;"));
    assert!(device.contains("[Symbol.dispose](): void {\n    this.dispose();"));
    assert!(device.contains(
        "  static borrow(instance: SubscriptTypegpuInstance, device: SubscriptTypegpuDevice): GPUDevice {
    const wrapper = new GPUDevice(instance, device);
    wrapper.borrowed = true;
    return wrapper;
  }"
    ));
    assert!(device.contains(
        r#"  popErrorScopeSync(): GPUError | null {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.popErrorScopeSync: GPUDevice is disposed");
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_device_pop_error_scope(this.device);
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    const record: SubscriptTypegpuErrorRecord = new SubscriptTypegpuErrorRecord(SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_NO_ERROR, "");
    if (!subscript_typegpu_pop_error_scope_take(this.instance, future, record)) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return fromSubscriptTypegpuErrorRecord(record);
  }"#
    ));
    assert!(device.contains(
        r#"  destroy(): void {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.destroy: GPUDevice is disposed");
      return;
    }
    if (this.borrowed) {
      recordUsageError("GPUDevice.destroy: GPUDevice is borrowed");
      return;
    }
    subscript_typegpu_device_destroy(this.device);
  }"#
    ));
    assert!(device.contains(
        "  dispose(): void {
    if (this.disposedValue) return;
    this.queueValue.dispose();
    if (!this.borrowed) subscript_typegpu_device_release(this.device);
    this.device = nullDevice;
    this.disposedValue = true;
  }"
    ));
}
