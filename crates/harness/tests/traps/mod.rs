use std::path::{Path, PathBuf};

use subscript_codegen::ReloadSession;

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("harness crate is under the repository root")
        .to_path_buf()
}

fn assert_trap(fixture: &Path, expected: &str) {
    assert_trap_export(fixture, "main", expected);
}

fn assert_trap_export(fixture: &Path, export: &str, expected: &str) {
    let files = subscript_typegpu_harness::program_files(fixture)
        .unwrap_or_else(|error| panic!("load {}: {error}", fixture.display()));
    let libraries = [subscript_typegpu_harness::facade_library()];
    let mut session = ReloadSession::new_with_native_libraries(&files, &libraries)
        .unwrap_or_else(|error| panic!("compile {} dev: {error}", fixture.display()));
    let mut trapped = session.call_export(export).is_err();
    while !trapped && session.async_pending() != 0 {
        trapped = session.async_step().is_err();
    }
    assert!(
        trapped,
        "{} unexpectedly passed with output:\n{}",
        fixture.display(),
        String::from_utf8_lossy(&session.take_output()),
    );
    let text = String::from_utf8(session.take_output())
        .unwrap_or_else(|error| panic!("{} output is not UTF-8: {error}", fixture.display()));
    assert!(
        text.contains(expected),
        "{} trap lacks `{expected}`:\n{text}",
        fixture.display(),
    );
}

fn assert_accept_export(fixture: &Path, export: &str) {
    let files = subscript_typegpu_harness::program_files(fixture)
        .unwrap_or_else(|error| panic!("load {}: {error}", fixture.display()));
    let libraries = [subscript_typegpu_harness::facade_library()];
    let mut session = ReloadSession::new_with_native_libraries(&files, &libraries)
        .unwrap_or_else(|error| panic!("compile {} dev: {error}", fixture.display()));
    let mut trapped = session.call_export(export).is_err();
    while !trapped && session.async_pending() != 0 {
        trapped = session.async_step().is_err();
    }
    assert!(
        !trapped,
        "{} export `{export}` unexpectedly trapped with output:\n{}",
        fixture.display(),
        String::from_utf8_lossy(&session.take_output()),
    );
}

#[test]
fn comparison_sampler_descriptor_requires_compare() {
    let fixture = repository_root()
        .join("crates/harness/tests/fixtures/trap/comparison-sampler-missing-compare.ts");
    assert_trap(
        &fixture,
        "TX17 comparisonSamplerFromDescriptor descriptor is missing compare (author)",
    );
}

#[test]
fn depth_cube_comparison_requires_nearest() {
    let fixture =
        repository_root().join("crates/harness/tests/fixtures/trap/depth-cube-linear-sampler.ts");
    assert_trap(
        &fixture,
        "TX20 TextureDepthCube.sampleCompareLevel filter=linear is not supported (author)",
    );
}

#[test]
fn fragment_discard_traps_on_the_host() {
    let fixture = repository_root().join("crates/harness/tests/fixtures/trap/discard-on-host.ts");
    assert_trap(
        &fixture,
        "K38 discard requires a GPU fragment invocation (author)",
    );
}

#[test]
fn fragment_derivative_traps_on_the_host() {
    let fixture =
        repository_root().join("crates/harness/tests/fixtures/trap/derivative-on-host.ts");
    assert_trap(
        &fixture,
        "K40 dpdx requires a GPU fragment invocation (author)",
    );
}

#[test]
fn sample_grad_requires_nearest_on_the_host() {
    let fixture =
        repository_root().join("crates/harness/tests/fixtures/trap/sample-grad-linear-sampler.ts");
    assert_trap(
        &fixture,
        "TX3 sampleGrad filterMode is not nearest (author)",
    );
}

#[test]
fn depth_only_pipeline_traps_are_named() {
    if !super::differential::backend_is_available() {
        return;
    }
    let directory = repository_root().join("crates/harness/tests/fixtures/trap");
    for (name, expected) in [
        (
            "depth-only-null-depth-stencil.ts",
            "RN27 createRenderPipeline depth-only pipeline requires a depthStencil state (author)",
        ),
        (
            "depth-only-subpass.ts",
            "RN27 createSubpassRenderPipeline depth-only pipeline is unavailable for subpasses (author)",
        ),
    ] {
        assert_trap(&directory.join(name), expected);
    }
}

#[test]
fn runtime_traps_are_named_and_numbered() {
    if !super::differential::backend_is_available() {
        return;
    }
    let directory = repository_root().join("crates/harness/tests/fixtures/trap");
    for (name, expected) in [
        (
            "patch-past-field.ts",
            "EG2 Buffer.patch fieldOffset=3 byteLength=2 elementSize=4",
        ),
        (
            "patch-unaligned.ts",
            "BF2 Buffer.patch byteOffset=2 byteLength=2",
        ),
        (
            "copy-unaligned.ts",
            "BF8 Buffer.copyTo byteOffset=0 byteLength=2",
        ),
        (
            "write-past-end.ts",
            "BF8 Buffer.write elementIndex=1 elementCount=2 count=2",
        ),
        (
            "write-non-multiple.ts",
            "BF8 Buffer.write byteLength=3 elementSize=4 remainder=3",
        ),
        (
            "read-unaligned.ts",
            "BF9 Buffer.read byteOffset=0 byteLength=2",
        ),
        (
            "read-past-end.ts",
            "BF8 readOne elementIndex=2 elementCount=1 count=2",
        ),
        (
            "owned-read-past-end.ts",
            "BF9 Buffer.read elementIndex=1 elementCount=1 count=1",
        ),
        (
            "owned-read-one-past-end.ts",
            "BF9 Buffer.readOne elementIndex=1 elementCount=1 count=1",
        ),
        (
            "map-failure.ts",
            "BF9 Buffer.read elementIndex=0 elementCount=1 count=1",
        ),
        (
            "write-unaligned.ts",
            "BF2 Buffer.write byteOffset=0 byteLength=6",
        ),
        ("read-without-copy-src.ts", "BF10 Buffer.read usage=8"),
        ("write-without-copy-dst.ts", "BF10 Buffer.write usage=4"),
        (
            "write-one-without-copy-dst.ts",
            "BF10 Buffer.writeOne usage=4",
        ),
        ("patch-without-copy-dst.ts", "BF10 Buffer.patch usage=4"),
        (
            "resource-kind-mismatch.ts",
            "TX4 createBindGroup binding=3 expected=texture actual=buffer",
        ),
        (
            "resource-count-mismatch.ts",
            "PI9 createBindGroup expected 1 resources but received 0",
        ),
        (
            "resource-two-fields.ts",
            "TX4 createBindGroup binding=1 resourceFields=2",
        ),
        (
            "sampled-texture-store.ts",
            "TX3 store is not legal on Texture2d",
        ),
        (
            "storage-texture-no-format.ts",
            "TX5 storageTexture binding=2 has no format",
        ),
        (
            "unknown-layout-kind.ts",
            "TX5 bind group layout binding=4 has unknown kind=mystery",
        ),
        (
            "simulate-storage-barrier.ts",
            "CL2 simulateCompute pipeline=blocked",
        ),
        (
            "guarded-indirect.ts",
            "PI16 ComputePipeline.dispatchIndirect guarded=true",
        ),
        (
            "ordinary-output-location.ts",
            "RN24 createRenderPipeline location=1",
        ),
        (
            "index-buffer-without-format.ts",
            "RN18 RenderPipeline.setIndexBuffer indexFormat=undefined",
        ),
        (
            "subpass-index-buffer-without-format.ts",
            "RN18 RenderPipeline.setIndexBufferSubpass indexFormat=undefined",
        ),
        (
            "texture-row-alignment.ts",
            "TX9 writeTextureBytes bytesPerRow=8 height=2",
        ),
        (
            "unsupported-host-blend.ts",
            "RN21 hostBlend color srcFactor=zero dstFactor=one-minus-src-alpha operation=add",
        ),
    ] {
        assert_trap(&directory.join(name), expected);
    }
}

#[test]
fn ui_runtime_traps_are_named_and_numbered() {
    let directory = repository_root().join("crates/harness/tests/fixtures/trap");
    assert_accept_export(&directory.join("ui-current-container.ts"), "accept");
    assert_trap_export(
        &directory.join("ui-current-container.ts"),
        "outsideFrame",
        "UIT2 currentContainer frame=0 (author)",
    );
    assert_trap_export(
        &directory.join("ui-quad-capacity.ts"),
        "zeroScissorScale",
        "UIT1 uiScissor scale=0 (author)",
    );
    if super::differential::backend_is_available() {
        assert_trap(
            &directory.join("ui-quad-capacity.ts"),
            "UIT1 UiRenderer.build capacity=1 count=2 (author)",
        );
        for (export, expected) in [
            ("zeroScale", "UIT1 UiRenderer.render scale=0 (author)"),
            (
                "nonFiniteScale",
                "UIT1 UiRenderer.render scale=NaN (author)",
            ),
            (
                "zeroCapacity",
                "UIT1 UiRenderer capacity=0 maximum=16384 (author)",
            ),
            (
                "stripTopology",
                "UIT1 UiRenderer topology=triangle-strip (author)",
            ),
            (
                "wideIndexFormat",
                "UIT1 UiRenderer indexFormat=uint32 (author)",
            ),
            (
                "excessiveCapacity",
                "UIT1 UiRenderer capacity=16385 maximum=16384 (author)",
            ),
        ] {
            assert_trap_export(&directory.join("ui-quad-capacity.ts"), export, expected);
        }
    }
    for (name, expected) in [
        (
            "ui-container-pool.ts",
            "UIT4 container slots=48 available=0 (author)",
        ),
        (
            "ui-tree-pool.ts",
            "UIT4 treeHeader slots=48 available=0 (author)",
        ),
        (
            "ui-current-container.ts",
            "UIT2 currentContainer depth=0 (author)",
        ),
        ("ui-end-window.ts", "UIT2 endWindow depth=0 (author)"),
        (
            "ui-row-widths.ts",
            "UIT3 layoutRow widths=17 maximum=16 (author)",
        ),
    ] {
        assert_trap(&directory.join(name), expected);
    }
}
