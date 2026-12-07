//! L16 exercises the public exports against a library missing only the last tiled symbol.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented,
    clippy::indexing_slicing
)]

use super::*;
use std::path::{Path, PathBuf};
use std::{env, fs, process::Command};

struct StubDirectory(PathBuf);

impl Drop for StubDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn check_subpass_exports_without_table() {
    use std::ptr::{dangling, dangling_mut};

    // Non-null sentinels would abort if any stub were called. The absent table
    // must also be checked before reading a caller's descriptor.
    let pass = dangling_mut();
    let layout = dangling_mut();
    assert!(
        subscript_typegpu_device_create_subpass_pass_layout(dangling_mut(), dangling()).is_null()
    );
    assert!(subscript_typegpu_device_create_subpass_render_pipeline(
        dangling_mut(),
        dangling(),
        layout,
        0
    )
    .is_null());
    assert!(subscript_typegpu_command_encoder_begin_subpass_render_pass(
        dangling_mut(),
        dangling()
    )
    .is_null());
    subscript_typegpu_subpass_render_pass_encoder_set_pipeline(pass, dangling_mut());
    subscript_typegpu_subpass_render_pass_encoder_set_bind_group(
        pass,
        0,
        dangling_mut(),
        1,
        dangling(),
    );
    subscript_typegpu_subpass_render_pass_encoder_set_vertex_buffer(pass, 0, dangling_mut(), 0, 4);
    subscript_typegpu_subpass_render_pass_encoder_set_index_buffer(pass, dangling_mut(), 1, 0, 4);
    subscript_typegpu_subpass_render_pass_encoder_draw(pass, 3, 1, 0, 0);
    subscript_typegpu_subpass_render_pass_encoder_draw_indexed(pass, 3, 1, 0, 0, 0);
    subscript_typegpu_subpass_render_pass_encoder_set_viewport(pass, 0., 0., 1., 1., 0., 1.);
    subscript_typegpu_subpass_render_pass_encoder_set_scissor_rect(pass, 0, 0, 1, 1);
    subscript_typegpu_subpass_render_pass_encoder_next_subpass(pass);
    subscript_typegpu_subpass_render_pass_encoder_end(pass);
    subscript_typegpu_subpass_render_pass_encoder_release(pass);
    subscript_typegpu_subpass_pass_layout_release(layout);
    let null_pass = subscript_typegpu_subpass_render_pass_encoder_null();
    let null_layout = subscript_typegpu_subpass_pass_layout_null();
    assert!(null_pass.is_null());
    assert!(null_layout.is_null());
    subscript_typegpu_subpass_render_pass_encoder_release(null_pass);
    subscript_typegpu_subpass_pass_layout_release(null_layout);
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
        check_subpass_exports_without_table();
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
