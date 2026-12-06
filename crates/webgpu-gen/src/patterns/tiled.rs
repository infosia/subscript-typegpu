//! Optional yawgpu tiled ABI and the four discovery queries (L16, J19).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Query {
    Available,
    AdapterFeature,
    DeviceFeature,
    Capabilities,
}

impl Query {
    pub(crate) const ALL: [Self; 4] = [
        Self::Available,
        Self::AdapterFeature,
        Self::DeviceFeature,
        Self::Capabilities,
    ];

    pub(crate) fn export(self) -> &'static str {
        match self {
            Self::Available => "subscript_typegpu_tiled_available",
            Self::AdapterFeature => "subscript_typegpu_adapter_has_multi_subpass",
            Self::DeviceFeature => "subscript_typegpu_device_has_multi_subpass",
            Self::Capabilities => "subscript_typegpu_adapter_get_tiled_capabilities",
        }
    }

    pub(crate) fn member(self) -> &'static str {
        match self {
            Self::Available => "GPU.tiled",
            Self::AdapterFeature => "GPUAdapter.hasMultiSubpass",
            Self::DeviceFeature => "GPUDevice.hasMultiSubpass",
            Self::Capabilities => "GPUAdapter.tiledCapabilities",
        }
    }

    pub(crate) fn c_decl(self) -> String {
        let params = match self {
            Self::Available => "void",
            Self::AdapterFeature => "SubscriptTypegpuAdapter adapter",
            Self::DeviceFeature => "SubscriptTypegpuDevice device",
            Self::Capabilities => {
                "SubscriptTypegpuAdapter adapter, SubscriptTypegpuTiledCapabilities* out"
            }
        };
        format!("int32_t {}({params});", self.export())
    }
}

pub(crate) const FIELDS: [&str; 4] = [
    "maxSubpasses",
    "maxSubpassColorAttachments",
    "maxInputAttachments",
    "estimatedTileMemoryBytes",
];

pub(crate) fn c_record() -> String {
    let mut out = String::from("typedef struct SubscriptTypegpuTiledCapabilities {\n");
    for field in FIELDS {
        out.push_str(&format!("    uint32_t {field};\n"));
    }
    out.push_str("} SubscriptTypegpuTiledCapabilities;\n");
    out
}

// yawgpu 80e3c63, ffi/tiled.rs. The table is present only when every symbol resolves.
const SYMBOLS: &[(&str, &str)] = &[
    (
        "yawgpuAdapterGetTiledCapabilities",
        "(WGPUAdapter, *mut YaWGPUTiledCapabilities) -> u32",
    ),
    (
        "yawgpuDeviceCreateSubpassPassLayout",
        "(WGPUDevice, *const YaWGPUSubpassPassLayoutDescriptor) -> YaWGPUSubpassPassLayout",
    ),
    ("yawgpuSubpassPassLayoutAddRef", "(YaWGPUSubpassPassLayout)"),
    ("yawgpuSubpassPassLayoutRelease", "(YaWGPUSubpassPassLayout)"),
    (
        "yawgpuDeviceCreateSubpassRenderPipeline",
        "(WGPUDevice, *const YaWGPUSubpassRenderPipelineDescriptor) -> WGPURenderPipeline",
    ),
    (
        "yawgpuCommandEncoderBeginSubpassRenderPass",
        "(WGPUCommandEncoder, *const YaWGPUSubpassRenderPassDescriptor) -> YaWGPUSubpassRenderPassEncoder",
    ),
    ("yawgpuSubpassRenderPassEncoderNextSubpass", "(YaWGPUSubpassRenderPassEncoder)"),
    ("yawgpuSubpassRenderPassEncoderEnd", "(YaWGPUSubpassRenderPassEncoder)"),
    (
        "yawgpuSubpassRenderPassEncoderSetPipeline",
        "(YaWGPUSubpassRenderPassEncoder, WGPURenderPipeline)",
    ),
    (
        "yawgpuSubpassRenderPassEncoderSetBindGroup",
        "(YaWGPUSubpassRenderPassEncoder, u32, WGPUBindGroup, usize, *const u32)",
    ),
    (
        "yawgpuSubpassRenderPassEncoderSetVertexBuffer",
        "(YaWGPUSubpassRenderPassEncoder, u32, WGPUBuffer, u64, u64)",
    ),
    (
        "yawgpuSubpassRenderPassEncoderSetIndexBuffer",
        "(YaWGPUSubpassRenderPassEncoder, WGPUBuffer, u32, u64, u64)",
    ),
    (
        "yawgpuSubpassRenderPassEncoderDraw",
        "(YaWGPUSubpassRenderPassEncoder, u32, u32, u32, u32)",
    ),
    (
        "yawgpuSubpassRenderPassEncoderDrawIndexed",
        "(YaWGPUSubpassRenderPassEncoder, u32, u32, u32, i32, u32)",
    ),
    (
        "yawgpuSubpassRenderPassEncoderSetViewport",
        "(YaWGPUSubpassRenderPassEncoder, f32, f32, f32, f32, f32, f32)",
    ),
    (
        "yawgpuSubpassRenderPassEncoderSetScissorRect",
        "(YaWGPUSubpassRenderPassEncoder, u32, u32, u32, u32)",
    ),
    ("yawgpuSubpassRenderPassEncoderAddRef", "(YaWGPUSubpassRenderPassEncoder)"),
    ("yawgpuSubpassRenderPassEncoderRelease", "(YaWGPUSubpassRenderPassEncoder)"),
];

pub(crate) fn rust_table() -> String {
    let mut out = String::from("#[allow(dead_code)] // Discovery requires every entry, including both AddRef functions.\nstruct TiledTable {\n");
    for (name, signature) in SYMBOLS {
        out.push_str(&format!("    // SAFETY: signature from yawgpu ffi/tiled.rs.\n    {name}: unsafe extern \"C\" fn{signature},\n"));
    }
    out.push_str("}\n\nimpl TiledTable {\n    fn load(library: &libloading::Library) -> Option<Self> {\n        // SAFETY: each field has the yawgpu tiled signature, and WebgpuTable owns the library.\n        unsafe { Some(Self {\n");
    for (name, _) in SYMBOLS {
        out.push_str(&format!(
            "            {name}: *library.get(b\"{name}\\0\").ok()?,\n"
        ));
    }
    out.push_str("        }) }\n    }\n}\n\n");
    out
}

pub(crate) fn rust_discovery() -> String {
    let mut out = String::from("/// Tiled rendering limits returned by the adapter (L16).\n#[repr(C)]\n#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]\npub struct SubscriptTypegpuTiledCapabilities {\n");
    for field in FIELDS {
        out.push_str(&format!(
            "    /// The backend's `{field}` value.\n    pub {}: u32,\n",
            crate::naming::snake(field)
        ));
    }
    out.push_str(r#"}

#[repr(C)]
struct YaWGPUTiledCapabilities {
    next_in_chain: *const WGPUChainedStruct,
    limits: SubscriptTypegpuTiledCapabilities,
}

const MULTI_SUBPASS: WGPUFeatureName = 0x7001_0001;

/// Reports whether the loaded backend exports the entire tiled extension.
#[no_mangle]
pub extern "C" fn subscript_typegpu_tiled_available() -> i32 {
    i32::from(runtime::initialize_table() && runtime::table().is_some_and(|table| table.tiled.is_some()))
}

/// Reports whether a tiled adapter supports multi-subpass rendering.
#[no_mangle]
pub extern "C" fn subscript_typegpu_adapter_has_multi_subpass(adapter: SubscriptTypegpuAdapter) -> i32 {
    i32::from(runtime::table().is_some_and(|table| table.tiled.is_some())
        && subscript_typegpu_adapter_has_feature(adapter, MULTI_SUBPASS))
}

/// Reports whether a tiled device enabled multi-subpass rendering.
#[no_mangle]
pub extern "C" fn subscript_typegpu_device_has_multi_subpass(device: SubscriptTypegpuDevice) -> i32 {
    i32::from(runtime::table().is_some_and(|table| table.tiled.is_some())
        && subscript_typegpu_device_has_feature(device, MULTI_SUBPASS))
}

/// Fills all four tiled limits on success (1). A failure (2) preserves the caller's output.
#[no_mangle]
pub extern "C" fn subscript_typegpu_adapter_get_tiled_capabilities(
    adapter: SubscriptTypegpuAdapter,
    out: *mut SubscriptTypegpuTiledCapabilities,
) -> i32 {
    if adapter.is_null() || out.is_null() {
        return 2;
    }
    let Some(tiled) = runtime::table().and_then(|table| table.tiled.as_ref()) else {
        return 2;
    };
    let mut caps = YaWGPUTiledCapabilities {
        next_in_chain: std::ptr::null(),
        limits: SubscriptTypegpuTiledCapabilities::default(),
    };
    // SAFETY: the caller guarantees a live adapter, and caps is writable with a null extension chain.
    if unsafe { (tiled.yawgpuAdapterGetTiledCapabilities)(adapter.cast(), &mut caps) } != 1 {
        return 2;
    }
    // SAFETY: the caller provides a writable output record, checked for null above.
    unsafe { out.write(caps.limits) };
    1
}
"#);
    out
}

// The local vector keeps the appended array live across wgpuAdapterRequestDevice.
// Leave the descriptor untouched when it already requires the feature.
pub(crate) const REQUEST_FEATURE: &str = r#"    let mut extended_features;
    if subscript_typegpu_adapter_has_multi_subpass(adapter) == 1
        && (descriptor.required_feature_count == 0 || !descriptor.required_features.is_null())
    {
        let requested = if descriptor.required_feature_count == 0 {
            &[]
        } else {
            // SAFETY: the caller supplies required_feature_count readable feature names.
            unsafe { std::slice::from_raw_parts(descriptor.required_features, descriptor.required_feature_count) }
        };
        if !requested.contains(&MULTI_SUBPASS) {
            extended_features = requested.to_vec();
            extended_features.push(MULTI_SUBPASS);
            descriptor.required_features = extended_features.as_ptr();
            descriptor.required_feature_count = extended_features.len();
        }
    }
"#;
