//! Chain-free projections of the yawgpu tiled ABI (L17).
use crate::naming;
use crate::plan::{DescriptorField, DescriptorFieldKind as K, StructPlan};

pub(crate) const HANDLES: [&str; 2] = ["subpass_pass_layout", "subpass_render_pass_encoder"];
pub(crate) const COMMANDS: [&str; 10] = [
    "set_pipeline",
    "set_bind_group",
    "set_vertex_buffer",
    "set_index_buffer",
    "draw",
    "draw_indexed",
    "set_viewport",
    "set_scissor_rect",
    "next_subpass",
    "end",
];
pub(crate) const CREATES: [(&str, &str, &str, &str); 3] = [
    (
        "device",
        "create_subpass_pass_layout",
        "subpass_pass_layout_descriptor",
        "subpass_pass_layout",
    ),
    (
        "device",
        "create_subpass_render_pipeline",
        "render_pipeline_descriptor",
        "render_pipeline",
    ),
    (
        "command_encoder",
        "begin_subpass_render_pass",
        "subpass_render_pass_descriptor",
        "subpass_render_pass_encoder",
    ),
];

fn field(name: &str, kind: K, ty: &str) -> DescriptorField {
    DescriptorField {
        name: name.into(),
        kind,
        named_type: (!ty.is_empty()).then(|| ty.into()),
        nullable: name == "resolve_target",
        backend_count_name: None,
        public_count_name: None,
        zero_constant: None,
        nested_owns_storage: ty == "subpass_layout",
    }
}

fn array(name: &str, kind: K, ty: &str, count: &str) -> DescriptorField {
    DescriptorField {
        backend_count_name: Some(count.into()),
        public_count_name: Some(format!("{}Count", naming::camel(name))),
        ..field(name, kind, ty)
    }
}

/// Native names differ from webgpu.h for the vendor records and handles.
pub(crate) fn native_type(name: &str) -> String {
    if name.starts_with("subpass_")
        || matches!(
            name,
            "input_attachment_binding_layout" | "attachment_layout"
        )
    {
        format!("YaWGPU{}", naming::pascal(name))
    } else {
        naming::wgpu_type(name)
    }
}

fn record(name: &str, fields: Vec<DescriptorField>) -> StructPlan {
    StructPlan {
        source: name.into(),
        wgpu_struct: native_type(name),
        subscript_typegpu_struct: naming::subscript_typegpu_type(name),
        extensible: name.ends_with("_descriptor"),
        owns_storage: fields
            .iter()
            .any(|f| matches!(f.kind, K::StructArray | K::StructPointer)),
        backend_copy: name == "subpass_layout",
        fields,
    }
}

pub(crate) fn records() -> Vec<StructPlan> {
    let uint = |name| field(name, K::U32, "");
    let boolean = |name| field(name, K::Bool, "");
    let label = || field("label", K::StringView, "");
    let view = || field("view", K::Object, "texture_view");
    vec![
        record(
            "input_attachment_binding_layout",
            vec![
                field("sample_type", K::Enum, "texture_sample_type"),
                boolean("multisampled"),
            ],
        ),
        record(
            "attachment_layout",
            vec![
                field("format", K::Enum, "texture_format"),
                uint("sample_count"),
            ],
        ),
        record(
            "subpass_input_attachment",
            vec![
                uint("group"),
                uint("binding"),
                uint("source_subpass"),
                uint("source_attachment"),
            ],
        ),
        record(
            "subpass_dependency",
            vec![
                uint("src_subpass"),
                uint("dst_subpass"),
                uint("dependency_type"),
                boolean("by_region"),
            ],
        ),
        record(
            "subpass_layout",
            vec![
                array(
                    "color_attachment_indices",
                    K::U32Array,
                    "",
                    "color_attachment_index_count",
                ),
                boolean("uses_depth_stencil"),
                array(
                    "input_attachments",
                    K::StructArray,
                    "subpass_input_attachment",
                    "input_attachment_count",
                ),
            ],
        ),
        record(
            "subpass_pass_layout_descriptor",
            vec![
                label(),
                array(
                    "color_attachments",
                    K::StructArray,
                    "attachment_layout",
                    "color_attachment_count",
                ),
                field(
                    "depth_stencil_attachment",
                    K::StructPointer,
                    "attachment_layout",
                ),
                array(
                    "subpasses",
                    K::StructArray,
                    "subpass_layout",
                    "subpass_count",
                ),
                array(
                    "dependencies",
                    K::StructArray,
                    "subpass_dependency",
                    "dependency_count",
                ),
            ],
        ),
        record(
            "subpass_color_attachment",
            vec![
                view(),
                field("resolve_target", K::Object, "texture_view"),
                field("load_op", K::Enum, "load_op"),
                field("store_op", K::Enum, "store_op"),
                field("clear_value", K::Struct, "color"),
            ],
        ),
        record(
            "subpass_depth_stencil_attachment",
            vec![
                view(),
                field("depth_load_op", K::Enum, "load_op"),
                field("depth_store_op", K::Enum, "store_op"),
                field("depth_clear_value", K::F32, ""),
                field("stencil_load_op", K::Enum, "load_op"),
                field("stencil_store_op", K::Enum, "store_op"),
                uint("stencil_clear_value"),
            ],
        ),
        record(
            "subpass_render_pass_descriptor",
            vec![
                label(),
                field("pass_layout", K::Object, "subpass_pass_layout"),
                field("extent", K::Struct, "extent_3D"),
                array(
                    "color_attachments",
                    K::StructArray,
                    "subpass_color_attachment",
                    "color_attachment_count",
                ),
                field(
                    "depth_stencil_attachment",
                    K::StructPointer,
                    "subpass_depth_stencil_attachment",
                ),
            ],
        ),
    ]
}

pub(crate) fn extend_records(
    structs: &mut Vec<StructPlan>,
) -> Result<(), crate::policy::PolicyError> {
    let mut extra = records().into_iter();
    let index = structs
        .iter()
        .position(|s| s.source == "bind_group_layout_entry")
        .ok_or_else(|| crate::internal("subpass", "missing bind group layout entry"))?;
    let entry = structs
        .get_mut(index)
        .ok_or_else(|| crate::internal("subpass", "missing entry"))?;
    entry.fields.push(field(
        "input_attachment",
        K::StructPointer,
        "input_attachment_binding_layout",
    ));
    entry.owns_storage = true;
    entry.backend_copy = true;
    if let Some(input) = extra.next() {
        structs.insert(index, input);
    }
    let entries = structs
        .iter_mut()
        .find(|s| s.source == "bind_group_layout_descriptor")
        .and_then(|s| s.fields.iter_mut().find(|f| f.name == "entries"))
        .ok_or_else(|| crate::internal("subpass", "missing entries"))?;
    entries.nested_owns_storage = true;
    for shape in structs.iter_mut().filter(|s| {
        matches!(
            s.source.as_str(),
            "buffer_binding_layout"
                | "texture_binding_layout"
                | "sampler_binding_layout"
                | "storage_texture_binding_layout"
        )
    }) {
        shape.backend_copy = true;
    }
    structs.extend(extra);
    Ok(())
}

pub(crate) fn export_names() -> Vec<String> {
    let mut names: Vec<_> = CREATES
        .iter()
        .map(|(owner, method, _, _)| naming::subscript_typegpu_method(owner, method))
        .collect();
    names.extend(
        COMMANDS
            .map(|method| naming::subscript_typegpu_method("subpass_render_pass_encoder", method)),
    );
    for handle in HANDLES {
        for method in ["null", "release"] {
            names.push(naming::subscript_typegpu_method(handle, method));
        }
    }
    names
}

/// Encoder argument shapes match the corresponding ordinary pass commands.
pub(crate) fn exports(
    plan: &crate::plan::Plan,
    header: bool,
) -> Result<String, crate::policy::PolicyError> {
    use crate::patterns::{handle_array, handles, sync};
    use crate::plan::{Chunk, SyncOp, SyncRet};
    let mut out = String::new();
    for (owner, method, desc, result) in CREATES {
        let function = naming::subscript_typegpu_method(owner, method);
        let backend = format!("yawgpu{}{}", naming::pascal(owner), naming::pascal(method));
        let receiver = naming::camel(owner);
        let ty = naming::subscript_typegpu_type(owner);
        let desc_ty = naming::subscript_typegpu_type(desc);
        let result_ty = naming::subscript_typegpu_type(result);
        let pipeline = result == "render_pipeline";
        if header {
            let extra = if pipeline {
                ", SubscriptTypegpuSubpassPassLayout passLayout, uint32_t subpassIndex"
            } else {
                ""
            };
            out.push_str(&format!(
                "{result_ty} {function}({ty} {receiver}, const {desc_ty}* descriptor{extra});\n"
            ));
        } else {
            let extra = if pipeline {
                ", pass_layout: SubscriptTypegpuSubpassPassLayout, subpass_index: u32"
            } else {
                ""
            };
            let guard = if pipeline {
                " || pass_layout.is_null()"
            } else {
                ""
            };
            let layout_guard = if method == "begin_subpass_render_pass" {
                "    if source.pass_layout.is_null() { return std::ptr::null_mut(); }\n"
            } else {
                ""
            };
            let descriptor = if pipeline {
                "YaWGPUSubpassRenderPipelineDescriptor { next_in_chain: std::ptr::null(), base: converted.value, pass_layout, subpass_index }"
            } else {
                "converted.value"
            };
            out.push_str(&format!(r#"/// Creates the tiled {result} and records its owning instance.
#[no_mangle]
pub extern "C" fn {function}({receiver}: {ty}, descriptor: *const {desc_ty}{extra}) -> {result_ty} {{
    let Some(tiled) = tiled_table() else {{ return std::ptr::null_mut(); }};
    if {receiver}.is_null() || descriptor.is_null(){guard} {{ return std::ptr::null_mut(); }}
    // SAFETY: the caller supplies a readable descriptor and nested inputs for the call.
    let source = unsafe {{ *descriptor }};
{layout_guard}    let converted = convert_{desc}(source);
    let descriptor = {descriptor};
    // SAFETY: the converted storage outlives this synchronous call.
    let created = unsafe {{ (tiled.{backend})({receiver}.cast(), &descriptor).cast() }};
    runtime::inherit_handle_instance({receiver} as usize, created as usize);
    created
}}

"#));
        }
    }
    for method in COMMANDS {
        let receiver = "subpass_render_pass_encoder";
        let function = naming::subscript_typegpu_method(receiver, method);
        let backend = format!("yawgpuSubpassRenderPassEncoder{}", naming::pascal(method));
        let ordinary = naming::subscript_typegpu_method(
            "render_pass_encoder",
            if method == "next_subpass" {
                "end"
            } else {
                method
            },
        );
        let item = plan
            .chunks
            .iter()
            .find_map(|chunk| match chunk {
                Chunk::Sync(op) if op.subscript_typegpu_fn == ordinary => {
                    let cmd = SyncOp {
                        receiver: receiver.into(),
                        subscript_typegpu_fn: function.clone(),
                        wgpu_fn: backend.clone(),
                        args: op.args.clone(),
                        ret: SyncRet::Void,
                    };
                    Some(Ok(if header {
                        sync::c_sync_decl(&cmd)
                    } else {
                        sync::rust_sync_export(&cmd, false)
                    }))
                }
                Chunk::Array(op) if op.subscript_typegpu_fn == ordinary => {
                    let mut cmd = op.clone();
                    cmd.receiver = receiver.into();
                    cmd.subscript_typegpu_fn = function.clone();
                    cmd.wgpu_fn = backend.clone();
                    Some(if header {
                        handle_array::c_decl(&cmd)
                    } else {
                        handle_array::rust_export(&cmd)
                    })
                }
                _ => None,
            })
            .ok_or_else(|| crate::internal("subpass", format!("missing {ordinary}")))??;
        out.push_str(&item);
        out.push('\n');
    }
    for handle in HANDLES {
        if header {
            out.push_str(&handles::c_lifetime_decls(handle));
        } else {
            out.push_str(&handles::rust_null_export(handle));
            let ty = naming::subscript_typegpu_type(handle);
            let backend = naming::pascal(handle);
            out.push_str(&format!(
                r#"/// Releases one owned tiled handle.
#[no_mangle]
pub extern "C" fn subscript_typegpu_{handle}_release(handle: {ty}) {{
    let Some(tiled) = tiled_table() else {{ return; }};
    if handle.is_null() {{ return; }}
    runtime::release_handle_instance(handle as usize);
    // SAFETY: the caller owns a live handle.
    unsafe {{ (tiled.yawgpu{backend}Release)(handle.cast()) }}
}}
"#
            ));
        }
        out.push('\n');
    }
    Ok(out)
}

pub(crate) const NATIVE_TYPES: &str = r#"
type YaWGPUSubpassPassLayout = SubscriptTypegpuSubpassPassLayout;
type YaWGPUSubpassRenderPassEncoder = SubscriptTypegpuSubpassRenderPassEncoder;

#[repr(C)]
struct YaWGPUSubpassRenderPipelineDescriptor {
    next_in_chain: *const WGPUChainedStruct,
    base: WGPURenderPipelineDescriptor,
    pass_layout: YaWGPUSubpassPassLayout,
    subpass_index: u32,
}

fn tiled_table() -> Option<&'static TiledTable> {
    runtime::table().and_then(|table| table.tiled.as_ref())
}
"#;
