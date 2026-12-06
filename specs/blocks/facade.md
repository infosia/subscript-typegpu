# Block: facade runtime (L-rules)

P0 contract. Rev 0, 2026-08-22. CLAUDE.md invariants 1 through 4 and
7 govern this block. Plan §5 "The facade" names the shape. The
generator's own rules (F-, S-, and area rules) live in
`facade-generator.md`. This block holds the loader, the pump, and
the export shape, under the letter L so that the two sets never
collide.

## The loader

- **L1 — One library, named by one variable.**
  `subscript_typegpu_create_instance` reads
  `SUBSCRIPT_TYPEGPU_BACKEND_LIB`. The value is a path to a shared
  library that exports the webgpu.h functions the plan uses. The
  facade loads it with `libloading` on the first call and keeps it
  loaded for the process lifetime.
- **L2 — Loud absence.** If the variable is absent, the function
  prints one line to stderr: `subscript-typegpu: set
  SUBSCRIPT_TYPEGPU_BACKEND_LIB to the webgpu.h shared library`, and
  returns a null instance. If the library fails to load, the line
  carries the path and the loader's error text. If a symbol is
  missing, the line carries the symbol name and the path. In every
  case the return is a null instance and no other export is called.
- **L3 — Every symbol resolves before any call.** The table is
  filled completely or not at all. A partial table never exists.
- **L4 — One backend name in the facade.** Rev 2, 2026-08-24. The
  facade knows webgpu.h and one companion extension: the Tier-1
  backend's instance backend-select chained struct (yawgpu,
  `YAWGPU_STYPE_INSTANCE_BACKEND_SELECT`, a `u32` backend id). It
  knows nothing else about the implementations. The loader records
  whether the loaded library exports
  `yawgpuDeviceCreateExternalTexture`. That marker identifies a
  yawgpu library, and the facade sends the extension chain only
  then.
  Correction (Rev 1 → Rev 2): Rev 1 claimed that a library without
  the extension ignores the chain *(docs)*. Dawn rejects an unknown
  `sType` on the instance descriptor chain and returns a null
  instance (measured 2026-08-23, `webgpu_dawn.dll`:
  `Unexpected chained struct of type SType::1879048193`).
- **L13 — The backend request.** Rev 1, 2026-08-24.
  `subscript_typegpu_create_instance` reads
  `SUBSCRIPT_TYPEGPU_BACKEND`. Absent means no chain and no adapter
  filter: the library's default (yawgpu: Noop, Dawn: its platform
  choice). The accepted values are `metal`, `vulkan`, `gles`,
  `d3d11`, and `d3d12`, each the lower-case name of a pinned
  `WGPUBackendType` constant (`gles` maps to `OpenGLES`). Any other
  value prints one stderr line with the value and the accepted set,
  and returns a null instance. When the library is yawgpu (L4
  marker), `metal`, `vulkan`, and `gles` select the backend through
  the L4 extension, and `d3d11` and `d3d12` print one stderr line
  (`backend \`<value>\` is not a yawgpu backend`) and return a null
  instance. When the library is not yawgpu, no chain is sent and the
  request rides on L15 alone. A null instance from the library after
  a request prints one line that names the request and the library
  path. The gate never sets the variable. The live lane sets it.
- **L16 — The optional tiled table.** Rev 0, 2026-12-06. Source: a
  request of 2026-12-06 from a downstream renderer, and owner
  decisions of the same date (`specs/subscript-typegpu-project-plan.md`
  P36–P39). yawgpu built with the cargo feature `tiled` exports 18
  `yawgpu*` symbols for subpasses in one native render pass
  (`yawgpu/src/ffi/tiled.rs` at yawgpu `80e3c63`). This rule extends
  L4: the facade knows this second companion extension.
  1. After the webgpu.h table (L3), the loader resolves the 18 tiled
     symbols into a second table. If each one resolves, the table
     exists. If one is missing, the table is absent. A partial table
     never exists, and an absent table is not a load error.
  2. `subscript_typegpu_tiled_available(void) -> int32_t` returns 1 if
     the table exists and 0 if not. It loads the library if no other
     export loaded it.
  3. `subscript_typegpu_adapter_has_multi_subpass(adapter) ->
     int32_t` returns 1 if the table exists and
     `wgpuAdapterHasFeature(adapter, 0x70010001)` is true, else 0.
     `subscript_typegpu_device_has_multi_subpass(device)` is the same
     for `wgpuDeviceHasFeature`. `0x70010001` is
     `YaWGPUFeatureName_MultiSubpass` in yawgpu `80e3c63`
     `yawgpu/src/lib.rs`.
  4. `subscript_typegpu_adapter_get_tiled_capabilities(adapter,
     SubscriptTypegpuTiledCapabilities *out) -> int32_t` fills `out`
     with `maxSubpasses`, `maxSubpassColorAttachments`,
     `maxInputAttachments`, and `estimatedTileMemoryBytes`, each a
     `uint32_t`, and returns 1. With no table, a null handle, or a
     backend error status, it writes nothing and returns 2.
  5. When the table exists and the adapter has the feature, each
     device request adds `0x70010001` to the required features. The
     facade request exports and the window host get the feature with
     no program change. A device request on a library with no table
     does not change.
  6. Each export of this rule is generated, with one policy row and a
     reason, as for A6.
  Tests: a facade unit test fills the tiled table from a symbol set
  with one name missing and asserts that the table is absent and that
  each rule 2 to rule 4 export returns its no-table value.
  `programs/b40-tiled-discovery.ts` prints `tiled=true`, the feature
  on the adapter and on the device (`false` on Noop), and the four
  capabilities (0 on Noop). `programs/x35-live-tiled-discovery.ts`
  prints the feature on the adapter and on the device (`true` on an
  Apple GPU) and `maxSubpasses>=2`. Red: b40 fails the checker before
  the API members of `api-layer.md` J19 exist.

- **L17 — The tiled objects.** Rev 0, 2026-12-06. Source: the
  request of L16, items 3 to 5. The shapes are the yawgpu `80e3c63`
  declarations in `yawgpu/src/lib.rs` and `yawgpu/src/ffi/tiled.rs`.
  1. Two handle types: `SubscriptTypegpuSubpassPassLayout` and
     `SubscriptTypegpuSubpassRenderPassEncoder`. Each has a release
     export and an A7 null export.
  2. The descriptor structs follow the yawgpu structs field by field.
     A pointer and a count follow B1. `dependencyType` is a `uint32_t`
     with the values 0 (`ColorToInput`), 1 (`DepthToInput`), and 2
     (`ColorDepthToInput`).
  3. The exports are
     `subscript_typegpu_device_create_subpass_pass_layout`,
     `subscript_typegpu_device_create_subpass_render_pipeline`
     (the existing render pipeline descriptor, the pass layout, and
     the subpass index), `subscript_typegpu_command_encoder_begin_subpass_render_pass`,
     and one export for each encoder function: `next_subpass`, `end`,
     `set_pipeline`, `set_bind_group`, `set_vertex_buffer`,
     `set_index_buffer`, `draw`, `draw_indexed`, `set_viewport`, and
     `set_scissor_rect`.
  4. With no L16 table, each export calls nothing. A creation export
     returns a null handle. A creation export with a null receiver
     also returns a null handle (L-rule null checks).
  5. The bind group layout entry gains an input attachment kind. If
     the entry selects it and the table exists, the lowering chains a
     `YaWGPUInputAttachmentBindingLayout` (`sType` `0x70000010`,
     `sampleType`, `multisampled`) on the entry.
  6. A created pass layout and a created subpass encoder follow L11.
  Tests: a facade unit test calls each export with no table and
  asserts the null result. The API layer programs of `api-layer.md`
  J20 reach each export.

- **L14 — The surface family is host-only and resolved on demand.**
  Rev 0, 2026-08-23. The ten webgpu.h surface functions
  (`wgpuInstanceCreateSurface`, `wgpuSurfaceConfigure`,
  `wgpuSurfaceUnconfigure`, `wgpuSurfaceGetCapabilities`,
  `wgpuSurfaceCapabilitiesFreeMembers`, `wgpuSurfaceGetCurrentTexture`,
  `wgpuSurfacePresent`, `wgpuSurfaceAddRef`, `wgpuSurfaceRelease`,
  `wgpuSurfaceSetLabel`) and their structs are generated from the
  pinned header into the facade crate as a Rust-only module
  `surface` (F23). The loader does not resolve them at instance
  creation. `surface::table()` resolves the ten symbols from the
  loaded library on first use and returns an error that names the
  missing symbol when the backend lacks one. No surface construct
  enters `subscript-typegpu.h`, the mirror, or the symbol table.
  The window host (W-rules) is the only consumer.
- **L15 — The adapter backend filter.** Rev 0, 2026-08-24. When
  `SUBSCRIPT_TYPEGPU_BACKEND` holds an accepted value,
  `subscript_typegpu_instance_request_adapter` passes a
  `WGPURequestAdapterOptions` with every field at its `INIT` value
  and `backendType` set to the mapped constant. When the variable is
  absent, the call passes NULL options, unchanged. The pinned header
  defines the field: an implementation that honors it returns no
  adapter of another backend. Dawn honors it (measured 2026-08-23,
  CTS `cts.exe`: `vulkan` and `d3d12` requests each returned the
  named backend). yawgpu honors it from
  https://github.com/infosia/yawgpu commit `13ac0b4` (rule IB5
  there): a mismatch fails with `WGPURequestAdapterStatus_Unavailable`
  and a message. The facade adds no post-request check.
- **L5 — The ship tier links the same crate.** The facade builds as
  `lib` and `staticlib`. The staticlib carries `libloading` and the
  platform's dynamic loader library. No other link input exists.

## Async

- **L6 — Futures are integers.** An async export returns a `u64`
  future id. `subscript_typegpu_future_status(instance, id)` returns
  `0` pending, `1` success, a negative backend status on failure,
  and `-100` for an unknown id. `subscript_typegpu_future_drop`
  releases a slot. A typed `*_take` export transfers the result once.
- **L7 — AllowProcessEvents only.** Every future callback info the
  facade registers uses `WGPUCallbackMode_AllowProcessEvents`. The
  uncaptured-error callback info has no mode field in the pinned
  header. It only records into the device's queue (facade-generator.md
  G3). A generated
  callback runs inside `runtime::callback_guard`, copies every string
  out, records the outcome in the slot, and returns. It never calls a
  webgpu.h function and never unwinds. An unwind inside the guard
  aborts the process.
- **L8 — The pump order.** `subscript_typegpu_instance_process_events`
  calls `wgpuInstanceProcessEvents`, then releases the handles the
  callbacks deferred. Scripts pump, poll, then take.

## Exports

- **L9 — Null in, zero out.** Every export checks each handle and
  pointer parameter for null first and returns the typed zero:
  nothing for `void`, `0` for ids and counts, `false` for probes,
  null for handles.
- **L10 — Panic-free bodies.** No export body can panic. The only
  `catch_unwind` is `callback_guard`. Every `unsafe` block carries a
  `// SAFETY:` comment the generator emits.
- **L11 — Create owns.** A creation export records the created
  handle's owning instance. `*_release` exports are the only path
  that frees. No finalizer exists.
  Rev 1, 2026-11-13: the ownership index counts references. Before
  this revision only instance release removed an entry, so a released
  child kept its entry for the instance lifetime (review R2,
  2026-11-13, static analysis at `3afd663`). Rule: an entry holds the
  owning instance and a count. Each recorded owned acquisition of a
  handle adds one. Each `*_release` export of that handle subtracts
  one before the backend release and removes the entry at zero. A
  release of a handle with no entry changes nothing. Instance release
  removes every entry of that instance, whatever its count.
- **L12 — The header is the contract.** `subscript-typegpu.h` is
  generated with the facade and committed. Every construct in it is
  mapped by `subscript bind` without loss (CLAUDE.md invariant 1).
  The mirror regen test proves it on every run.
