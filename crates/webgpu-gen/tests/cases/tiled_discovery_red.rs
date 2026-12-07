//! L16 requires a reason for each discovery export and a matching J19 deviation.

use crate::support::repo_file;

const AVAILABLE: &str = "subscript_typegpu_tiled_available";

fn policy() -> toml::Table {
    repo_file("crates/webgpu-gen/policy.toml")
        .parse()
        .expect("parse pinned policy")
}

fn exports(policy: &mut toml::Table) -> &mut Vec<toml::Value> {
    policy["tiled_exports"]
        .as_array_mut()
        .expect("tiled exports")
}

fn available_index(rows: &[toml::Value]) -> usize {
    rows.iter()
        .position(|row| row["name"].as_str() == Some(AVAILABLE))
        .expect("availability export")
}

fn rejection(policy: &toml::Table) -> String {
    let policy = toml::to_string(policy).expect("serialize modified policy");
    let yml = repo_file("third_party/webgpu-headers/webgpu.yml");
    subscript_typegpu_webgpu_gen::generate(&yml, &policy)
        .expect_err("invalid tiled policy unexpectedly generated")
        .to_string()
}

#[test]
fn missing_export() {
    let mut policy = policy();
    let rows = exports(&mut policy);
    rows.remove(available_index(rows));
    assert_eq!(rejection(&policy),
        "policy error (unpoliced): `subscript_typegpu_tiled_available` is reachable from the subset but has neither a rule pattern nor a policy entry");
}

#[test]
fn unknown_export() {
    let mut policy = policy();
    let rows = exports(&mut policy);
    let index = available_index(rows);
    rows[index]["name"] = "subscript_typegpu_tiled_unknown".into();
    assert_eq!(rejection(&policy),
        "policy error (invalid): `subscript_typegpu_tiled_unknown`: expected an L16 export and a nonempty reason");
}

#[test]
fn duplicate_export() {
    let mut policy = policy();
    let rows = exports(&mut policy);
    rows.push(rows[available_index(rows)].clone());
    assert_eq!(
        rejection(&policy),
        "policy error (duplicate): policy lists `subscript_typegpu_tiled_available` more than once"
    );
}

#[test]
fn empty_export_reason() {
    let mut policy = policy();
    let rows = exports(&mut policy);
    let index = available_index(rows);
    rows[index]["reason"] = "".into();
    assert_eq!(rejection(&policy),
        "policy error (invalid): `subscript_typegpu_tiled_available`: expected an L16 export and a nonempty reason");
}

#[test]
fn missing_discovery_deviation() {
    let mut policy = policy();
    policy["api"]["deviations"]
        .as_array_mut()
        .expect("API deviations")
        .retain(|row| row["member"].as_str() != Some("GPU.tiled"));
    assert_eq!(rejection(&policy),
        "policy error (unpoliced): `GPU.tiled` is reachable from the subset but has neither a rule pattern nor a policy entry");
}

#[test]
fn tiled_capabilities_value_class() {
    let api = repo_file("lib/webgpu.ts");
    let (_, class) = api
        .split_once("\n@ValueType\nexport class GPUTiledCapabilities {\n")
        .expect("expected @ValueType directly above export class GPUTiledCapabilities");
    let (params, _) = class
        .trim_start()
        .strip_prefix("constructor(")
        .and_then(|constructor| constructor.split_once(')'))
        .expect("expected GPUTiledCapabilities constructor parameters");
    assert_eq!(
        params.split(',').map(str::trim).collect::<Vec<_>>(),
        [
            "readonly maxSubpasses: u32",
            "readonly maxSubpassColorAttachments: u32",
            "readonly maxInputAttachments: u32",
            "readonly estimatedTileMemoryBytes: u32",
        ]
    );
    for line in api.lines() {
        if let Some((_, target)) = line
            .trim_start()
            .strip_prefix("export type ")
            .and_then(|alias| alias.split_once('='))
        {
            assert!(
                !target.trim_start().starts_with("SubscriptTypegpu"),
                "unexpected exported substrate type alias: {line}"
            );
        }
    }
}
