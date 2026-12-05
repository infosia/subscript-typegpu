//! A6 requires the queue byte write and its matching J15 API deviation.

use crate::support::repo_file;

fn policy() -> toml::Table {
    repo_file("crates/webgpu-gen/policy.toml")
        .parse()
        .expect("parse pinned policy")
}

fn rejection(policy: &toml::Table) -> String {
    let yml = repo_file("third_party/webgpu-headers/webgpu.yml");
    let policy = toml::to_string(policy).expect("serialize modified policy");
    subscript_typegpu_webgpu_gen::generate(&yml, &policy)
        .expect_err("invalid range policy unexpectedly generated")
        .to_string()
}

#[test]
fn rejects_another_source() {
    let mut policy = policy();
    policy["write_buffer_range"]["source"] = "buffer.write_mapped_range".into();
    assert_eq!(
        rejection(&policy),
        "policy error (invalid): `write_buffer_range`: expected source queue.write_buffer and a nonempty reason"
    );
}

#[test]
fn rejects_range_row_without_deviation() {
    let mut policy = policy();
    policy["api"]["deviations"]
        .as_array_mut()
        .expect("API deviations")
        .retain(|row| row["member"].as_str() != Some("GPUQueue.writeBuffer"));
    assert_eq!(
        rejection(&policy),
        "policy error (invalid): `write_buffer_range`: requires the GPUQueue.writeBuffer range deviation"
    );
}

#[test]
fn rejects_range_deviation_without_range_row() {
    let mut policy = policy();
    policy.remove("write_buffer_range").expect("A6 policy row");
    assert_eq!(
        rejection(&policy),
        "policy error (invalid): `GPUQueue.writeBuffer`: write-buffer-range requires the write_buffer_range policy row"
    );
}
