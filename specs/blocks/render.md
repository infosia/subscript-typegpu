# Block: render (RN-rules)

P3 contract. Rev 0, 2026-08-22. Rev 3 (RN18–RN19 index format,
cull), 2026-08-23. Rev 4 (RN20 strip), 2026-08-24. Rev 5 (RN21 blending), 2026-08-24. Rev 6 (RN1, RN2 inferred type arguments), 2026-10-27. Rev 7 (RN22 depth state), 2026-11-23. Rev 8 (RN27, RN28 depth-only pipeline), 2026-12-12. Rev 9 (RN29, RN30 depth pipeline with a fragment kernel, RN27 Rev 1, RN28 Rev 1), 2026-12-18. Plan §8 P3 governs this block.
Kernels are `kernel.md` (K-rules) and apply to vertex and fragment
kernels. Pipelines are `pipeline.md` (PI-rules) where this block
does not say otherwise. Schemas are `schema.md`.

## The declaration

- **RN1 — A render pipeline is a module-level `const`.** The
  generator recognizes the declaration functions by declaring file
  (`typegpu.ts`) and name, never by name alone.
  `const tri = renderPipeline(vert, frag,
  { format: "rgba8unorm" });`. `renderPipeline` is a library generic
  function with a real body that returns a `RenderPipelineSpec` (the
  target format, the primitive topology, the cull mode). The
  generator finds the call at module level, reads the two kernels
  from the `FuncRef` arguments, and reads the descriptor literal.
  `renderPipelineL<L, Vertex, Varyings>` takes a layout class first
  for pipelines with bindings. A second vertex schema for instance
  data is `renderPipelineInstanced<Vertex, Instance, Varyings>`.
  RN23 adds the fragment result type as the last type argument, for
  example `renderPipeline<Vertex, Varyings, Vec4f>`. A call that
  writes no type argument does not change.
- **RN2 — Kernel signatures.** The vertex kernel is `(v: Vertex,
  ctx: VertexInvocation): Varyings`, with a layout class before `v`
  under `renderPipelineL` and an instance schema after `v` under
  `renderPipelineInstanced`. The fragment kernel is `(input:
  Varyings, ctx: FragmentInvocation): Vec4f`, with the same layout
  class first under `renderPipelineL`. The generator checks the
  types against the declaration's type arguments (PI2). The script
  can omit them, and the checker infers them from the kernels.
- **RN3 — Builtins.** Rev 1, 2026-08-23. `VertexInvocation {
  vertexIndex: u32; instanceIndex: u32 }` emits `@builtin(vertex_index)`
  and `@builtin(instance_index)` for the fields the kernel reads.
  `FragmentInvocation { frontFacing: boolean }` emits
  `@builtin(front_facing)` the same way. The fragment position is
  the varyings' `position` field (RN7), never a second builtin: WGSL
  admits one `@builtin(position)` per entry point.

## Vertex input

- **RN4 — The vertex schema is a `@ValueType` class.** Its fields are
  the attributes, in declaration order, at `@location(n)` from 0.
  The vertex buffer layout is the schema's layout: `arrayStride` is
  `X_STRIDE`, each attribute's `offset` is `X_OFFSET_<field>`, and
  its `format` is the field type's format (RN5). The step mode is
  `vertex` for the vertex schema and `instance` for the instance
  schema, whose locations continue after the vertex schema's.
- **RN5 — Formats.** `f32` → `float32`, `Vec2f` → `float32x2`,
  `Vec3f` → `float32x3`, `Vec4f` → `float32x4`, `u32` → `uint32`,
  `Vec2u`…`Vec4u` → `uint32x2`…`uint32x4`, `i32` → `sint32`,
  `Vec2i`…`Vec4i` → `sint32x2`…`sint32x4`, `Vec2h` → `float16x2`,
  `Vec4h` → `float16x4`. A matrix, a nested schema, a `FixedArray`,
  `f16`, and `Vec3h` are not vertex attributes in P3 and are a
  diagnostic.
- **RN6 — The generated vertex layout.** The support module exports
  `<name>_VERTEX_LAYOUT<s>: VertexBufferLayoutSpec` per vertex
  buffer slot `s` (0 for the vertex schema, 1 for the instance
  schema), a library `@Descriptor` with `arrayStride`, `stepMode`,
  and `attributes: VertexAttributeSpec[]` (`format`, `offset`,
  `shaderLocation`). Constants only, as PI8.

## Inter-stage data

- **RN7 — The varyings class.** Rev 1, 2026-08-23. A `@ValueType`
  class whose field named `position` of type `Vec4f` is
  `@builtin(position)`, and whose other fields are `@location(n)` in
  declaration order from 0, with `@interpolate(flat)` for integer
  types. A varying field is `f32`, `i32`, `u32`, a library `f32`,
  `i32`, or `u32` vector, or a library `f16` vector (which puts
  `enable f16;` on the module). `boolean`, a matrix, a schema class,
  `f16`, and a `FixedArray` are diagnostics. The class is not a
  schema: it is never laid out for a buffer and never gets layout
  constants, and the same class cannot also be a binding item or a
  vertex schema. A varyings class with no `position: Vec4f` field is
  a diagnostic.
- **RN8 — The fragment output.** A `Vec4f` return is `@location(0)
  vec4<f32>`. A multiple-target form (a `@ValueType` return with one
  `@location(n)` per `Vec4f` field) arrives with a library overload
  that types it, in a later phase. Until then every declaration
  types the fragment return as `Vec4f`, and a different return fails
  subscript's checker. Rev 1, 2026-12-06: RN23 types the fragment
  result with a type parameter. A class result is RN23, and any other
  result that is not `Vec4f` is an RN23 diagnostic.

## Emission

- **RN9 — One module, two entries.** The render pipeline's module
  holds the structs, the module constants and private variables the
  two kernels reach (K19, K20), the bindings, the helpers, `@vertex
  fn <vert>`, and `@fragment fn <frag>`, in that order (K14). The kernels that
  reach a binding decide its visibility: vertex, fragment, or both.
  A binding no kernel reaches is a diagnostic. `enable f16;` depends
  on the types this module references. The golden is
  `programs/<stem>.<name>.wgsl` (K16).
- **RN10 — The support module.** `<name>_WGSL`, `<name>_VERTEX_ENTRY`,
  `<name>_FRAGMENT_ENTRY`, `<name>_LAYOUT<g>` as PI8, the RN6 vertex
  layouts, and `<name>_TARGET_FORMAT: GPUTextureFormat`. RN23 adds
  `<name>_TARGET_FORMATS: GPUTextureFormat[]`.

## The runtime

- **RN11 — `createRenderPipeline`.** `lib/typegpu.ts` exports
  `createRenderPipeline(device, wgsl, vertexEntry, fragmentEntry,
  layouts: BindGroupLayoutSpec[], vertexLayouts:
  VertexBufferLayoutSpec[], spec: RenderPipelineSpec): RenderPipeline`
  over `lib/webgpu.ts`, with `bindGroupLayout(g)`, `bind(pass,
  groups: GPUBindGroup[], vertexBuffers: GPUBuffer[])` (sets the
  pipeline, the bind groups, and each vertex buffer with its full
  size), and `dispose()`. Draw calls, index buffers, render passes,
  and attachments stay with the API layer, because they are
  WebGPU-shaped already.
- **RN12 — The spec.** `RenderPipelineSpec { format:
  GPUTextureFormat; topology?: GPUPrimitiveTopology =
  "triangle-list"; cullMode?: GPUCullMode = "none"; frontFace?:
  GPUFrontFace = "ccw" }`. The generator reads the literal members
  it needs (`format`) and the runtime reads the rest. RN23 adds
  `targets`, which the generator reads.

## Programs

- **RN13 — Gate programs print structure.** `b06-render` creates the
  pipeline, one vertex buffer through `Buffer<Vertex>`, an
  offscreen `rgba8unorm` texture, a render pass with a clear, binds,
  draws three vertices, submits, and prints markers, the vertex
  layout constants by name, and the WGSL line count. Noop draws
  nothing, so no pixel is read.
- **RN14 — Live programs compare pixels with a host rasterizer.**
  Rev 3, 2026-08-25. `x05-live-triangle` draws one flat-colored
  triangle into a 64×64 `rgba8unorm` target whose vertices put no
  pixel center on an edge, copies the texture to a buffer
  (`bytesPerRow` 256), maps, reads, and compares every pixel with
  the host's own point-in-triangle test at pixel centers: inside →
  the color, outside → the clear color. It prints `PASS` or `FAIL
  x=<n> y=<n> expected=<rgba> got=<rgba>`. No reference hash exists.
  A color constant in a pixel-oracle program must keep its product
  with 255 away from a half-integer. The rule covers every color
  the program compares and every color a blend consumes (RN21). An
  exact `.5` product is one failure. A product near a half-integer
  is the same failure, because an implementation computes the
  product in its own pipeline. T19 sets the margin and gates the
  rule.
  The float-to-unorm rounding of a tie is implementation-defined:
  for `0.5`, NVIDIA (Vulkan and D3D12) returns 127 and Apple
  (Metal) returns 128 (measured 2026-08-24, `x17-live-indirect`
  pixel 1,2). `0.6` maps to 153 on both.
- **RN15 — Draw variants.** `b07-draw-variants` and
  `x06-live-draw-variants` cover `drawIndexed` with an index buffer
  and an instanced draw through `renderPipelineInstanced`, with the
  same host rasterizer: the host knows every triangle.
- **RN17 — Render bindings.** `b08-render-bindings` declares a
  pipeline through `renderPipelineL` with a uniform read by the
  vertex kernel and a storage buffer read by the fragment kernel,
  and prints each layout entry's visibility by name.
  `x07-live-render-uniform` offsets the triangle through the uniform
  and tints it through the storage buffer, compared with the host
  rasterizer.

## Index format and cull (P8 slice 2)

- **RN18 — The index format is a spec member.** `RenderPipelineSpec`
  gains `indexFormat?: GPUIndexFormat = "undefined"`. The generator
  emits `<name>_INDEX_FORMAT: GPUIndexFormat` when the literal names
  a format. `RenderPipeline` gains `setIndexBuffer(pass, buffer:
  GPUBuffer)`, which sets the buffer with the spec's format, offset
  0, and the buffer's full size. On a pipeline whose spec has no
  format the method traps with `RN18`. `pass.setIndexBuffer` and
  `pass.drawIndexed` stay available (RN11). `b07-draw-variants`
  moves to the spec form and prints `quad_INDEX_FORMAT` by name.
- **RN19 — Cull mode is proven live.** `x18-live-cull` draws one
  triangle twice with `cullMode: "back"` and `frontFace: "ccw"`:
  once with the indices `0, 1, 2` and once with `0, 2, 1`. Before
  the second draw the program reads the index buffer back and
  asserts it holds `0, 2, 1`, because a dropped write also yields
  an empty image. The host rasterizer (RN14) gains the same cull
  rule: it computes the signed area in clip space and drops a
  triangle whose winding the spec culls. The program compares both
  images with the host rasterizer and prints `PASS`. `b17-index-cull`
  prints the `_INDEX_FORMAT` constant and the spec's `cullMode` and
  `frontFace` by name on both tiers.

- **RN20 — The strip topology is proven.** Rev 0, 2026-08-24.
  `RenderPipelineSpec.topology` already reaches the pipeline
  descriptor (RN12). `b19-strip` declares `topology:
  "triangle-strip"`, draws four vertices as two triangles, prints
  the spec's topology by name, and `x20-live-strip` compares the
  strip image against the host rasterizer, whose triangle list for
  a strip of `n` vertices is the `n - 2` triangles with the even-odd
  winding flip. `stripIndexFormat` stays with the API layer.

- **RN21 — Blending.** Rev 2, 2026-08-25. `RenderPipelineSpec`
  gains `blend?: GPUBlendState | null = null`. The runtime passes it
  into the color target. The generator does not read it. The host
  rasterizer (RN14) blends a covered pixel with the destination
  under the same equation for the factor pairs the programs use
  (`src-alpha`/`one-minus-src-alpha` and `one`/`one`), and a factor
  outside the host's set is a `RN21` trap in the host lane only.
  `b21-blend` prints the spec's blend factors by name on both
  tiers, and `x22-live-blend` draws two overlapping triangles with
  alpha blending and compares against the host rasterizer.

  A source color that a blend consumes must be an exact multiple of
  1/255. An implementation can convert the source color to the
  target format before it blends. For the source `0.9` with
  `src-alpha` `0.6` over a zero destination, NVIDIA (Vulkan)
  converts the source to 229 and returns 137. Apple (Metal) and
  Dawn blend the float value and return 138 (measured 2026-08-25,
  `x22-live-blend` pixel 39,14). An exact source removes the
  difference.

  A host oracle that draws more than once into one target must
  convert the destination to the target format after each draw. The
  target holds 8-bit values, so the next draw reads a converted
  destination.

  T19 gates the source-color rule.

- **RN22 — Depth state.** Rev 0, 2026-11-23. `RenderPipelineSpec`
  gains `depthStencil?: GPUDepthStencilState | null = null`. The
  three declaration functions copy it into their result, and the
  runtime passes it into the pipeline descriptor. The generator does
  not read it. A spec without it keeps a pipeline with no depth
  state, so every color-only declaration stays valid. The depth
  attachment of a pass stays with the API layer (RN11).

  `b29-depth` declares the spec below, creates a `depth24plus`
  texture, clears it to 1.0 in a render pass, draws, and prints the
  spec's depth format, write flag, and compare function by name on
  both tiers.

  ```ts
  { format: "rgba8unorm",
    depthStencil: { format: "depth24plus",
      depthWriteEnabled: true, depthCompare: "less" } }
  ```

  `x27-live-depth` draws two opaque triangles that overlap. All three
  vertices of one triangle share one depth value, and the two values
  differ. The program draws the pair in both orders, each into a
  cleared color target and a depth attachment cleared to 1.0. The
  host rasterizer (RN14) keeps one depth value per pixel and applies
  the `less` test. The program compares every pixel of both images
  with the host rasterizer and prints `PASS`. Inside the overlap,
  both images hold the color of the nearer triangle.

- **RN23 — More than one color target.** Rev 0, 2026-12-06.
  Source: a request of 2026-12-06 from a downstream renderer. A
  G-buffer pass writes two colors or more. RN8 types the fragment
  result as `Vec4f`, so a fragment writes one color at location 0.
  1. `lib/typegpu.ts` exports `ColorTargetSpec { format:
     GPUTextureFormat; blend?: GPUBlendState | null = null }` as a
     `@Descriptor`. `RenderPipelineSpec` gains `targets?:
     ColorTargetSpec[] = []`.
  2. The three declaration functions type the fragment result with a
     type parameter `F`, the last type parameter. `F` is `Vec4f` or a
     `@ValueType` class whose fields are all `Vec4f`. subscript at
     `b7d6e788` rejects a default type argument (S100), so a call
     site that writes its type arguments writes `F`.
  3. A `Vec4f` result with an empty `targets` is RN8, with no change.
  4. A class result is the WGSL output struct. Field `i`, in
     declaration order, is `@location(i) vec4<f32>`. `targets` holds
     one entry for each field, in the same order. If `targets` is not
     empty, `format` equals `targets[0].format`, and the spec has no
     `blend`. Each target carries its own blend.
  5. The runtime gives the pipeline one color target for each entry
     of `targets`, with its format and blend. With an empty `targets`,
     it gives one target from `format` and `blend`.
  6. The support module exports `<name>_TARGET_FORMATS:
     GPUTextureFormat[]`. `<name>_TARGET_FORMAT` stays and is the first
     entry.
  7. Diagnostics (RN16): a result that is neither `Vec4f` nor a class,
     a class with no field, a class with a field outside `Vec4f`, a
     `targets` length that is not the field count, more than one
     `targets` entry for a `Vec4f` result, a `format` that is not
     `targets[0].format`, a spec `blend` with a non-empty `targets`, a
     non-literal `targets`, a `targets` entry that is not a descriptor
     literal, and a target format that is not a literal.
  8. A location that is not 0 for a single output, and a gap between
     locations, are not in this rule. The pinned
     `GPUTextureFormat` has no value for an unused target, so a
     standard pipeline cannot skip a location.
  Tests: `programs/b39-color-targets.ts` declares a fragment that
  returns a class with two `Vec4f` fields, renders one triangle into
  two `rgba8unorm` textures, and prints structure as RN13 states:
  the pipeline marker, `tri_TARGET_FORMATS` by name, the WGSL line
  count, and the submit marker, on dev and ship. Noop draws nothing,
  so b39 reads no pixel. Its WGSL golden shows the output struct. A
  red fixture for each diagnostic of rule 7.
  `programs/x34-live-color-targets.ts` draws the same scene on a
  device and compares each target with the host rasterizer (RN14).
  Red: b39 fails the checker without rule 2.

- **RN24 — The output location.** Rev 0, 2026-12-06. Source: the
  request of `facade.md` L16, item 7. A subpass fragment writes a
  global color slot of the pass layout, and yawgpu `80e3c63` maps the
  `@location` of the WGSL to that slot. The pipeline targets are the
  targets of the subpass only.
  1. `RenderPipelineSpec` gains `location?: u32 = 0`.
  2. The fragment output `i` (RN23 rule 4, or the one `Vec4f` of RN8)
     is `@location(location + i)`. The targets of rule 5 of RN23 do
     not change.
  3. `createRenderPipeline` with a `location` that is not 0 traps with
     RN24. The pinned `GPUTextureFormat` has no unused target value,
     so a standard pipeline cannot start at a later location.
  4. Diagnostic (RN16): a non-literal `location`.
  5. The support module exports `<name>_LOCATION: u32`.
  A subpass whose color slots are not consecutive is not in this
  rule.

- **RN25 — The input attachment resource.** Rev 0, 2026-12-06.
  Source: the request of `facade.md` L16, item 6.
  1. `lib/typegpu.ts` exports `InputAttachment<T>`, beside
     `Texture2d<T>`, with `T` = `f32`
     only, and the kernel method `load(): Vec4f`.
  2. An `InputAttachment<f32>` field of a layout class (RN17) is
     `@group(g) @binding(b) @input_attachment_index(n) var <field>:
     input_attachment<f32>;`. `n` is the order of the field among the
     input attachment fields of the class, from 0. `load()` is
     `inputAttachmentLoad(<field>)`.
  3. If a module has an input attachment, its first line is `enable
     chromium_internal_input_attachments;`.
  4. The layout entry has the kind `inputAttachment`, the fragment
     visibility, and `sampleType` `float`. The runtime gives the
     native entry `inputAttachment: { sampleType: "float",
     multisampled: false }` (`api-layer.md` J20 rule 5).
  5. `createBindGroup` takes no resource for an `inputAttachment`
     entry and gives the bind group no entry for it. A program sets no
     bind group for a group that holds only input attachments (P38
     record: yawgpu accepts it on Metal).
  6. The harness does not give naga a module that starts with the
     line of rule 3 (owner decision 2026-12-06, plan P36–P39). The
     program that creates the pipeline holds the PI14 scope, and the
     backend validates the module.
  7. Diagnostics (RN16): an input attachment in a vertex kernel, an
     input attachment in a compute kernel, a type argument other than
     `f32`, and a `load()` result that is not used as a `Vec4f`.

- **RN26 — The subpass pipeline.** Rev 0, 2026-12-06. Source: the
  request of `facade.md` L16, item 4.
  1. `createSubpassRenderPipeline(device, passLayout:
     GPUSubpassPassLayout, subpassIndex: u32, wgsl, vertexEntry,
     fragmentEntry, layouts, vertexLayouts, spec): RenderPipeline` has
     the arguments of `createRenderPipeline` after the first three. It
     calls `GPUDevice.createSubpassRenderPipeline` (`api-layer.md`
     J20 rule 2). It accepts each `location`.
  2. `RenderPipeline.bind` and `RenderPipeline.setIndexBuffer` accept
     a `GPUSubpassRenderPassEncoder` as the pass. If the pinned
     subscript cannot type one parameter with the two encoder classes,
     the forms are `bindSubpass` and `setIndexBufferSubpass`, and the
     tracking file records the diagnostic.
  3. `docs/tiled-rendering.md` is the guide: discovery, the pass
     layout, the two pipelines, the pass, and the rules of RN24 and
     RN25. Its code blocks come from the programs of this rule.
  Tests:
  - `programs/b41-subpass-typed.ts` runs headless. It declares a
    subpass 0 pipeline (a depth test, an indexed instanced quad, and a
    storage buffer read) and a subpass 1 pipeline that reads slot 0
    through an input attachment and writes slot 1 (`location: 1`). It
    creates both, records a subpass pass, and prints the RN13 markers
    and `validation=null`. Its WGSL goldens show rules 2 and 3 of
    RN25 and rule 2 of RN24.
  - `programs/x37-live-subpass-typed.ts` is criterion 1 of the
    request. It draws the b41 scene with slot 0 and the depth slot
    `TRANSIENT_ATTACHMENT`, and draws the same scene with two ordinary
    passes and `textureLoad`. It prints `equal=true` if the two
    readbacks of the output are equal.
  - `programs/x38-live-subpass-outputs.ts` is criterion 2. Subpass 0
    writes two colors. Subpass 1 reads both and writes their sum. It
    compares the readback with a host calculation.
  - A red fixture for each diagnostic of RN24 rule 4 and RN25 rule 7,
    and a trap fixture for RN24 rule 3.
  Red: b41 fails the checker before RN26.

- **RN27 — The depth-only pipeline.** Rev 0, 2026-12-12. A shadow
  pass writes one depth attachment and no color attachment (request
  of 2026-12-12).
  1. `renderPipelineDepth<V, O>(vertex: (value: V, ctx:
     VertexInvocation) => O, spec)` and `renderPipelineDepthL<L, V,
     O>(vertex: (res: L, value: V, ctx: VertexInvocation) => O,
     spec)` declare a pipeline with a vertex kernel and no fragment
     kernel. Each returns a `RenderPipelineSpec` with `depthOnly:
     true`. RN1 applies: a module-level `const`, found by declaring
     file and name.
  2. `RenderPipelineSpec` gains `depthOnly?: boolean = false`. The
     other declaration functions copy it. Rev 1: a `depthOnly` member
     in a spec literal is an RN29 diagnostic (RN29 rule 7).
  3. `O` follows RN7: it needs `position: Vec4f`. RN2 applies to the
     vertex kernel.
  4. The module holds `@vertex fn <vert>` and no `@fragment` entry.
     RN9 applies otherwise. Each binding the vertex kernel reaches has
     the vertex visibility. A binding that the kernel does not reach
     is the RN9 diagnostic.
  5. The support module exports `<name>_FRAGMENT_ENTRY` as `""`, so
     the `createRenderPipeline` call keeps its RN11 form.
     `<name>_TARGET_FORMAT` and `<name>_TARGET_FORMATS` are not
     exported. `<name>_LOCATION` is exported as for RN24.
  6. The spec literal must have a `depthStencil` member that is not
     `null`. An absent member or the literal `null` is an RN27
     diagnostic. `format` stays a required member and the generator
     and the runtime do not use it. A `targets` member that is not
     empty is an RN27 diagnostic.
  7. `createRenderPipeline` with `spec.depthOnly` true and an empty
     `fragmentEntry` gives a descriptor with `fragment` null. It traps
     with RN27 if `spec.depthStencil` is null. Rev 1: a non-empty
     `fragmentEntry` is the RN29 form and no longer traps.
     `createSubpassRenderPipeline` with `spec.depthOnly` true traps
     with RN27.
  8. `depthBias`, `depthBiasSlopeScale`, and `depthBiasClamp` of
     `spec.depthStencil` reach the native pipeline unchanged (RN22).
  9. The draw calls of RN11 do not change. The render pass of a
     depth-only pipeline has an empty `colorAttachments` list and one
     depth attachment (API layer).
- **RN28 — The depth-only programs.** Rev 0, 2026-12-12.
  1. `b47-depth-only` declares a `renderPipelineDepthL` pipeline that
     reads a uniform in the vertex kernel and a `renderPipelineDepth`
     pipeline. It creates both on the gate backend, records one pass
     with no color attachment, and prints the RN13 markers,
     `depthOnly`, the fragment entry length, and the layout entry
     visibility by name. Its WGSL goldens have one `@vertex` entry and
     no `@fragment` entry.
  2. `x43-live-depth-only` draws a depth ramp into a `depth32float`
     texture with a depth-only pipeline and no color attachment. A
     second depth-only pipeline with a non-zero `depthBias` draws a
     flat quad into a second region. A compute kernel reads the
     texture through `TextureDepth2d.load` (TX16) into a storage
     buffer. The program compares the ramp with the host values
     exactly. It checks that the biased depth is greater than the
     same quad without bias, and that the difference is below a
     bound that the program states. The program has one PI14 scope
     around all creation calls and the passes, and prints
     `validation=null`.
  3. Rejections, each red: a depth-only declaration with no
     `depthStencil`, with `depthStencil: null`, and with a non-empty
     `targets` (RN27 rule 6), and a `renderPipelineDepthL` vertex
     kernel that reaches no binding (RN9). A trap fixture for each
     RN27 rule 7 trap: a null `depthStencil` and
     `createSubpassRenderPipeline`. Rev 1, 2026-12-18: the trap
     fixture for a non-empty `fragmentEntry` is removed, because RN29
     makes that call legal.

- **RN29 — The depth pipeline with a fragment kernel.** Rev 0,
  2026-12-18. A shadow pass and a depth pass of an alpha-cut material
  sample an opacity texture and call `discard()` (K38) with no color
  target (request of 2026-12-18). A `renderPipelineL` with zero
  targets and a fragment kernel that returns `void` is the RN23
  diagnostic.
  1. `renderPipelineDepthFragment<V, O>(vertex: (value: V, ctx:
     VertexInvocation) => O, fragment: (input: O, ctx:
     FragmentInvocation) => void, spec)` and
     `renderPipelineDepthFragmentL<L, V, O>(vertex: (res: L, value: V,
     ctx: VertexInvocation) => O, fragment: (res: L, input: O, ctx:
     FragmentInvocation) => void, spec)` declare a depth-only pipeline
     with a fragment kernel. Each returns a `RenderPipelineSpec` with
     `depthOnly: true`. RN1, RN2, and RN7 apply as for RN27.
  2. The fragment result type is `void`. Another result type is an
     RN29 diagnostic. Its message names `renderPipelineL` with a
     color target as the form for a color result. A fragment kernel
     with the result type `void` in `renderPipeline`,
     `renderPipelineL`, or `renderPipelineInstanced` is the RN23
     diagnostic. Its message names `renderPipelineDepthFragment` and
     `renderPipelineDepthFragmentL`.
  3. The module holds `@vertex fn <vert>` and `@fragment fn <frag>`.
     The fragment function has no result and no `@location`
     attribute. RN9 applies to both kernels, and each binding has
     the visibility of the kernels that reach it. A kernel that omits
     the layout parameter keeps the K1 rule of a color pipeline: its
     stage is in the visibility of each binding. K38 applies:
     `discard()` is legal in the fragment kernel and its helpers.
  4. The support module exports `<name>_FRAGMENT_ENTRY` as the
     fragment function name. `<name>_TARGET_FORMAT` and
     `<name>_TARGET_FORMATS` are not exported. `<name>_LOCATION` is
     exported as for RN24.
  5. RN27 rule 6 applies: `depthStencil` must be present and not
     `null`, and `targets` must be empty.
  6. `createRenderPipeline` with `spec.depthOnly` true and a
     non-empty `fragmentEntry` gives a descriptor with a fragment
     state: the shader module, the entry, and an empty `targets`
     list. The RN27 rule 7 trap for a null `depthStencil` applies.
     `createSubpassRenderPipeline` with `spec.depthOnly` true traps
     with RN27, as before.
  7. A `depthOnly` member in the spec literal of any declaration is an
     RN29 diagnostic. The declaration function sets the member.
- **RN30 — The depth pipeline programs with a fragment kernel.** Rev
  0, 2026-12-18.
  1. `b50-depth-fragment` declares a `renderPipelineDepthFragmentL`
     pipeline whose fragment kernel samples a texture with a sampler
     and calls `discard()` below a limit, and a
     `renderPipelineDepthFragment` pipeline with no layout. It creates
     both on the gate backend in one PI14 scope, records one pass
     with no color attachment, and prints the RN13 markers,
     `depthOnly`, the fragment entry, and the layout entry visibility
     by name. Its WGSL goldens have one `@vertex` entry and one
     `@fragment` entry with no result.
  2. `x46-live-depth-fragment` draws one quad at depth 0.25 into a
     `depth32float` texture with no color attachment. The fragment
     kernel samples an opacity texture with a nearest sampler and
     discards where the opacity is below 0.5. The opacity is 0 in the
     left half and 1 in the right half. A compute kernel reads the
     depth through `TextureDepth2d.load` (TX16). The program checks
     the clear depth 1 at each cut texel and 0.25 at each opaque
     texel, prints `validation=null` from one PI14 scope, and prints
     `PASS`.
  3. Rejections, each red: a fragment kernel with a `Vec4f` result in
     `renderPipelineDepthFragmentL` (RN29 rule 2), a fragment kernel
     with the result `void` in `renderPipelineL` (RN23), a `depthOnly`
     member in a `renderPipelineL` spec literal (RN29 rule 7), and a
     `renderPipelineDepthFragment` with no `depthStencil` (RN27 rule
     6).

## Rejections

- **RN16 — Each rejection is a named diagnostic with a red fixture.**
  Rev 1 adds: `setIndexBuffer` on a pipeline without an index format
  (RN18 trap, `t`-style) and a non-literal `indexFormat`.
  Rev 1, 2026-08-23. The generator's set: a vertex schema field
  outside RN5, a varyings class without `position: Vec4f`, a varying
  field outside RN7, a vertex kernel that writes any storage binding
  (the check walks every write and reports the first), a binding no
  kernel reaches (RN9), a
  class that is both a varyings class and a schema. Two cases fail
  subscript's checker first, because the library's declaration
  types them: a fragment return outside `Vec4f` and a kernel
  signature outside RN2. Rev 2, 2026-12-06: with RN23, a fragment
  return outside `Vec4f` reaches the generator when the call writes
  no type argument, and RN23 rule 7 names it. Their fixtures assert the checker's
  diagnostic (PI13 Rev 1). A `textureSample` call is a K10 method
  outside the table until P5, and its fixture asserts K10.
