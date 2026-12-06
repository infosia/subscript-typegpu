//! L16 exercises the public exports against a library missing only the last tiled symbol.

use super::*;
use std::path::{Path, PathBuf};
use std::{env, fs, process::Command};

struct StubDirectory(PathBuf);

impl Drop for StubDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn one_missing_tiled_symbol_disables_discovery() {
    const CHILD: &str = "SUBSCRIPT_TYPEGPU_PARTIAL_TILED_TEST";
    if env::var_os(CHILD).is_some() {
        // Discovery must load the library even when no instance has been created.
        assert_eq!(subscript_typegpu_tiled_available(), 0);
        assert!(runtime::table().is_some());

        // Non-null handles ensure it is the missing table that prevents a backend call.
        let adapter = std::ptr::dangling_mut();
        assert_eq!(subscript_typegpu_adapter_has_multi_subpass(adapter), 0);
        assert_eq!(
            subscript_typegpu_device_has_multi_subpass(std::ptr::dangling_mut()),
            0
        );
        let sentinel = SubscriptTypegpuTiledCapabilities {
            max_subpasses: 17,
            max_subpass_color_attachments: 18,
            max_input_attachments: 19,
            estimated_tile_memory_bytes: 20,
        };
        let mut out = sentinel;
        assert_eq!(
            subscript_typegpu_adapter_get_tiled_capabilities(adapter, &mut out),
            2
        );
        assert_eq!(out, sentinel);
        return;
    }

    // Export the pinned webgpu.h symbols and 17 tiled names. None may be called.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("repository root");
    let header = fs::read_to_string(root.join("third_party/webgpu-headers/webgpu.h"))
        .expect("read pinned webgpu.h");
    let standard = header.lines().filter_map(|line| {
        let declaration = line.strip_prefix("WGPU_EXPORT ")?.split_once('(')?.0;
        declaration
            .split_ascii_whitespace()
            .last()
            .filter(|name| name.starts_with("wgpu"))
    });
    let tiled = [
        "yawgpuAdapterGetTiledCapabilities",
        "yawgpuDeviceCreateSubpassPassLayout",
        "yawgpuSubpassPassLayoutAddRef",
        "yawgpuSubpassPassLayoutRelease",
        "yawgpuDeviceCreateSubpassRenderPipeline",
        "yawgpuCommandEncoderBeginSubpassRenderPass",
        "yawgpuSubpassRenderPassEncoderNextSubpass",
        "yawgpuSubpassRenderPassEncoderEnd",
        "yawgpuSubpassRenderPassEncoderSetPipeline",
        "yawgpuSubpassRenderPassEncoderSetBindGroup",
        "yawgpuSubpassRenderPassEncoderSetVertexBuffer",
        "yawgpuSubpassRenderPassEncoderSetIndexBuffer",
        "yawgpuSubpassRenderPassEncoderDraw",
        "yawgpuSubpassRenderPassEncoderDrawIndexed",
        "yawgpuSubpassRenderPassEncoderSetViewport",
        "yawgpuSubpassRenderPassEncoderSetScissorRect",
        "yawgpuSubpassRenderPassEncoderAddRef",
        // yawgpuSubpassRenderPassEncoderRelease deliberately absent.
    ];
    let mut source = String::new();
    for name in standard.chain(tiled) {
        source.push_str(&format!(
            "#[no_mangle] pub extern \"C\" fn {name}() {{ std::process::abort() }}\n"
        ));
    }

    let dir = env::temp_dir().join(format!(
        "subscript-typegpu-partial-tiled-{}",
        std::process::id()
    ));
    fs::create_dir(&dir).expect("create stub library directory");
    let dir = StubDirectory(dir);
    let input = dir.0.join("partial.rs");
    let library = dir.0.join(format!("partial{}", env::consts::DLL_SUFFIX));
    fs::write(&input, source).expect("stub source");
    let build = Command::new("rustc")
        .arg("--crate-type=cdylib")
        .arg(input)
        .arg("-o")
        .arg(&library)
        .output()
        .expect("compile stub library");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let child = Command::new(env::current_exe().expect("facade test binary"))
        .args([
            "--exact",
            "tiled_tests::one_missing_tiled_symbol_disables_discovery",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .env("SUBSCRIPT_TYPEGPU_BACKEND_LIB", library)
        .output()
        .expect("run discovery against stub library");
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stderr)
    );
}
