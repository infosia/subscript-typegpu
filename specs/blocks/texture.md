# Block: texture (TX-rules)

P5 contract. Rev 0, 2026-08-23. Rev 1 (TX1, TX2, TX3, TX8),
Rev 2 (TX9, TX10 upload), 2026-08-24. Rev 3 (TX11, TX12 read
access), 2026-08-24. Rev 4 (TX13, TX14 array textures),
2026-09-01. Rev 5 (TX1 Rev 2, TX15 to TX18 depth comparison),
2026-12-12.
2026-08-23. Plan §8 P5 governs this block.
Kernels are `kernel.md`, pipelines `pipeline.md`, render `render.md`.

## Binding wrappers

- **TX1 — The texture wrappers.** Rev 2, 2026-12-12. `Texture2d<f32>` emits
  `var name: texture_2d<f32>`. `Sampler` emits `var name: sampler`.
  `StorageTexture2d<F>` emits `var name: texture_storage_2d<F,
  write>` where `F` is a library format marker class with float
  channels (`Rgba8unorm`, `Rgba16float`, `R32float`, `Rgba32float`)
  and the access is `write`. `Texture2d<i32>`, `Texture2d<u32>`,
  and an integer format are diagnostics in this revision: each
  needs a typed `Vec4i`/`Vec4u` operation set that a later revision
  adds. Rev 2 moves the comparison sampler to TX15. A layout class
  field of any of these kinds is a binding like a buffer wrapper (PI3, PI5). The wrappers
  have real host bodies over a `Vec4f[]` image of known width and
  height, so a kernel runs on the host. An operation the generator
  rejects has a host body that traps with its rule id (RC-9).
- **TX2 — Groups.** Rev 1. `computePipeline2` through
  `computePipeline4` carry up to four layout classes. `renderPipelineL`
  carries one. Group index is parameter order. An empty layout class
  is a diagnostic.

## Kernel operations

- **TX3 — The texture calls.** Methods on the wrappers map to WGSL:
  `tex.dimensions(): Vec2u` → `textureDimensions(tex)`,
  `tex.load(coords: Vec2i, level: u32): Vec4f` → `textureLoad(tex,
  coords, level)`, `tex.sampleLevel(sampler, uv: Vec2f, level: f32):
  Vec4f` → `textureSampleLevel(tex, s, uv, level)`, `tex.sample(sampler,
  uv: Vec2f): Vec4f` → `textureSample(tex, s, uv)`,
  `storage.store(coords: Vec2i, value: Vec4f)` → `textureStore(st,
  coords, value)`. `sample` is legal in a fragment kernel only (it
  needs derivatives). In a compute or vertex kernel it is a
  diagnostic. `store` is a statement. The host bodies implement
  nearest sampling for `sampleLevel` and `sample` at level 0, and
  the live programs compare against that host body with a
  `filterMode: "nearest"` sampler.
- **TX4 — Bind group resources.** Rev 1 of PI9's `createBindGroup`:
  the positional list is `BindingResource[]`, a library `@Descriptor
  BindingResource { buffer?: GPUBuffer | null; textureView?:
  GPUTextureView | null; sampler?: GPUSampler | null }`, one per
  binding in declaration order, and free factories `bufferResource(b)`,
  `textureResource(v)`, `samplerResource(s)`. A resource kind that
  does not match the layout entry's kind traps with the binding
  index and both kinds.
- **TX5 — The layout entry spec.** `BindGroupLayoutEntrySpec` gains
  `kind` values `texture`, `storageTexture`, `sampler`,
  `comparisonSampler`, plus `sampleType`, `format`, and
  `samplerType` members the runtime maps to the API layer's
  descriptors. The generator fills them from the wrapper types.

## Programs

- **TX6 — Gate.** `b11-texture` binds a sampled texture, a sampler,
  a storage texture, and a uniform in a second group, in a compute
  kernel that loads, samples at level 0, and stores. Prints the
  layout entries' kinds by name and the WGSL line count.
- **TX7 — Live.** `x10-live-texture` uploads a 4×4 checkerboard
  through `queue.writeTexture`, runs the compute kernel that
  samples at pixel centers with a nearest sampler into a storage
  texture, copies the storage texture to a buffer, and compares
  every texel with the host body's result. `x11-live-fragment-sample`
  samples the same checkerboard in a fragment kernel over a
  full-screen quad with `sample` and compares with the host.

## Rejections

- **TX8 — The P5 set.** Rev 1. `sample` in a compute kernel (TX3),
  `store` on a sampled texture (TX3), a format marker outside TX1
  (TX1), a `Texture2d<T>` with `T` outside the set (TX1), an empty
  layout class (TX2), a resource kind mismatch (TX4, a trap). Each
  with a fixture. A diagnostic cites the rule in parentheses, never
  TX8.

## Upload (P11 slice 1)

- **TX9 — The upload helpers.** Rev 0, 2026-08-24. `lib/typegpu.ts`
  exports `writeTexturePixels(queue: GPUQueue, texture: GPUTexture,
  pixels: Vec4f[], width: u32, height: u32)` for the float formats
  (each component converted to the texture's format by the encode
  table this rule fixes: `rgba8unorm` scales to a byte with
  round-half-away-from-zero, `rgba16float` converts each channel to
  `f16`, and the 32-bit float formats pass bits through)
  and `writeTextureBytes(queue, texture, bytes: u8[], bytesPerRow:
  u32, width, height)` as the raw form. Both call the API layer's
  `writeTexture` with a full-extent single-mip destination. A
  `bytesPerRow` below the WebGPU 256-byte row alignment for a
  multi-row write traps with `TX9` and the numbers. The host
  `Texture2d` constructor path stays: `writeTexturePixels` and the
  host image hold the same values, so a live program uploads once
  and compares a sampled result against the host body.
- **TX10 — The gate and live programs.** `b18-texture-upload`
  writes a procedural gradient through both helpers, prints the
  first and last encoded bytes by value, and runs the kernel's host
  lane. `x19-live-texture-upload` uploads the gradient, samples it
  on the GPU, and compares against `simulateCompute` with the same
  host pixels. A `t`-style fixture reaches the TX9 row-alignment
  trap.

## Read access (P11 slice 3)

- **TX11 — Read-access storage textures.** Rev 0, 2026-08-24.
  `lib/typegpu.ts` adds `ReadStorageTexture2d<F>` (emits
  `texture_storage_2d<F, read>`, layout entry access `read-only`,
  methods `load(coords): Vec4f` and `dimensions(): Vec2u`) and
  `ReadWriteStorageTexture2d<F>` (emits `read_write`, access
  `read-write`, `load`, `store`, `dimensions`). `F` is the TX1
  format marker set. The backends accept the r32 formats without a
  feature (measured 2026-08-24, `p11-feature-gaps.md`); a program
  that binds a non-r32 `read-write` format first checks
  `hasFeature("texture-formats-tier2")` and reduces or exits with a
  message. Host bodies read and write the `Vec4f[]` image as TX1.
  A `load` on the write-only `StorageTexture2d` stays a diagnostic.
- **TX12 — The programs.** `b20-read-storage` binds one `read-only`
  and one `read-write` `r32float` storage texture, copies through a
  kernel, prints the layout entry kinds and access by name, and
  runs the host lane. `x21-live-read-storage` ping-pongs a small
  blur between a `read-only` source and a write-only target over
  two dispatches and compares against `simulateCompute`. Rejection
  fixtures: a `Vec*b`-style misuse stays with SC5, a `load` on the
  write-only wrapper (the TX11 diagnostic), red.

- **TX13 — Array texture wrappers.** Rev 0, 2026-09-01. An
  `rgba16float` texture can carry array layers. The API layer
  passes `depthOrArrayLayers`, `baseArrayLayer`, `arrayLayerCount`,
  and the `2d-array` view dimension through unchanged.
  `Texture2dArray<f32>` emits `var name: texture_2d_array<f32>`
  with `load(coords, layer, level)`. `ReadStorageTexture2dArray<F>`
  and `WriteStorageTexture2dArray<F>` emit
  `texture_storage_2d_array<F, read>` and `<F, write>` with a
  layer-indexed `load(coords, layer)` and `store(coords, layer,
  value)`. A single-layer `2d` view over an array texture binds to
  the existing 2d wrappers. Host bodies carry the layer the way
  the TX11 bodies carry the plane. A `store` on the read wrapper
  and a `load` on the write wrapper are diagnostics, red.
- **TX14 — The array programs.** `b22-texture-array` binds the
  three array wrappers, copies a two-layer payload through a
  kernel, prints the layout entry kinds and access by name, and
  runs the host lane. `x23-live-texture-array` ping-pongs a
  two-layer payload (color, coordinate) over two dispatches, reads
  one single-layer `2d` view of the result back, and compares
  against the host lane. The backend probe precedes the
  implementation, the P11 slice 3 procedure.

## Depth comparison (P48)

- **TX15 — The depth wrappers.** Rev 0, 2026-12-12. A shadow pass
  reads a depth texture through a comparison sampler (request of
  2026-12-12).
  1. `TextureDepth2d` emits `var name: texture_depth_2d`. Its layout
     entry has the kind `texture`, the sample type `"depth"`, and the
     view dimension `"2d"`.
  2. `ComparisonSampler` emits `var name: sampler_comparison`. Its
     layout entry has the kind `comparisonSampler` and the sampler
     type `"comparison"`.
  3. A layout class field of either wrapper is a binding like the TX1
     wrappers (PI3, PI5). `textureResource` binds a view of a
     `depth32float` or `depth24plus` texture to a `TextureDepth2d`
     entry. `samplerResource` binds a sampler that has `compare` to a
     `ComparisonSampler` entry. TX4 applies unchanged.
  4. The host `TextureDepth2d` holds an `f32[]` image of known width
     and height. Its constructor is `(depths: f32[], width: u32,
     height: u32)`.
  5. The host `ComparisonSampler` holds a `GPUCompareFunction`, a
     filter (`nearest` or `linear`), and the U and V address modes.
     Its constructor is `(compare, filter, addressModeU =
     "clamp-to-edge", addressModeV = "clamp-to-edge")`.
  6. A helper parameter of either wrapper is not in K37. K2 and K5
     keep the rejection.
- **TX16 — The depth calls.** Rev 0, 2026-12-12. Methods on
  `TextureDepth2d` map to WGSL:
  1. `dimensions(): Vec2u` → `textureDimensions(t)`.
  2. `load(coords: Vec2i, level: u32): f32` → `textureLoad(t, coords,
     level)`.
  3. `sampleCompare(sampler: ComparisonSampler, uv: Vec2f, reference:
     f32): f32` → `textureSampleCompare(t, s, uv, reference)`. It is
     legal in a fragment kernel only. In a compute or vertex kernel,
     it is a TX16 diagnostic.
  4. `sampleCompareLevel(sampler: ComparisonSampler, uv: Vec2f,
     reference: f32): f32` → `textureSampleCompareLevel(t, s, uv,
     reference)`. It is legal in each stage.
  5. The host bodies read level 0. A `load` with a level other than 0
     traps with TX16. A `load` outside the image returns 0.
  6. The host compare of one texel applies the sampler's compare
     function as `reference OP depth`, where `OP` is the WebGPU
     function: `never`, `less`, `equal`, `less-equal`, `greater`,
     `not-equal`, `greater-equal`, `always`. A pass is 1 and a fail
     is 0. The host does not clamp the reference.
  7. The host `nearest` filter compares the texel at `floor(uv *
     size)` after the address modes. The host `linear` filter
     compares the four texels around `uv * size - 0.5` after the
     address modes and blends the four results with the bilinear
     weights. `sampleCompare` and `sampleCompareLevel` have the same
     host body.
  8. A GPU applies its own filter weights. A live program compares an
     exact result (0 or 1) exactly, and a blended result within a
     tolerance that the program states.
- **TX17 — The host comparison sampler from a descriptor.** Rev 0,
  2026-12-12. `comparisonSamplerFromDescriptor(descriptor:
  GPUSamplerDescriptor): ComparisonSampler` copies `compare`, the U
  and V address modes, and the filter. The filter is `linear` if
  `magFilter` is `"linear"`, else `nearest`. A descriptor without
  `compare` traps with TX17. `samplerFromDescriptor` does not change.
- **TX18 — The depth programs.** Rev 0, 2026-12-12.
  1. `b46-depth-compare` declares one layout class with both
     wrappers. A compute kernel calls `dimensions`, `load`, and
     `sampleCompareLevel`. A fragment kernel calls `sampleCompare`.
     The program prints the layout entries' kind, sample type, and
     sampler type by name. It runs the host bodies for each compare
     function with the `nearest` and the `linear` filter and prints
     the results.
  2. `x42-live-depth-compare` renders a known depth ramp into a
     `depth32float` texture. A second pass reads it in a fragment
     kernel with `less-equal` comparison samplers at fixed points
     and references. It writes the results to a color target and
     compares the readback with the host bodies. A point between two
     texels with a `linear` sampler gives a value strictly between 0
     and 1.
  3. Rejections, each red: `sampleCompare` in a compute kernel and in
     a vertex kernel (TX16), and a descriptor without `compare` (a
     TX17 trap fixture).
