# Block: texture (TX-rules)

P5 contract. Rev 0, 2026-08-23. Rev 1 (TX1, TX2, TX3, TX8),
Rev 2 (TX9, TX10 upload), 2026-08-24. Rev 3 (TX11, TX12 read
access), 2026-08-24. Rev 4 (TX13, TX14 array textures),
2026-09-01. Rev 5 (TX1 Rev 2, TX15 to TX18 depth comparison),
2026-12-12. Rev 6 (TX19 to TX21 cube depth comparison), 2026-12-14.
Rev 7 (TX15 rule 6 and TX19 rule 4 Rev 1, K37 Rev 1), 2026-12-19.
Rev 8 (TX22, TX23 explicit gradients), 2026-12-20.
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
  6. Rev 1, 2026-12-19: a helper parameter of either wrapper is a
     binding parameter under K37 rule 8. Rev 0 kept it a K5
     rejection.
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

## Cube depth comparison (P50)

- **TX19 — The cube depth wrapper.** Rev 0, 2026-12-14. A point-light
  shadow reads six depth faces through one cube binding (request of
  2026-12-14).
  1. `TextureDepthCube` emits `var name: texture_depth_cube`. Its
     layout entry has the kind `texture`, the sample type `"depth"`,
     and the view dimension `"cube"`.
  2. A layout class field of `TextureDepthCube` is a binding like the
     TX15 wrappers. `textureResource` binds a view with the dimension
     `"cube"` of a `depth32float` or `depth24plus` texture with six
     array layers. TX4 applies unchanged.
  3. The host `TextureDepthCube` holds six square `f32[]` faces in one
     array, face after face, each face row-major. Its constructor is
     `(depths: f32[], size: u32)`. Face `k` is array layer `k`, in the
     order `+x`, `-x`, `+y`, `-y`, `+z`, `-z`.
  4. Rev 1, 2026-12-19: a helper parameter of `TextureDepthCube` is a
     binding parameter under K37 rule 8. Rev 0 kept it a K5
     rejection.
  5. Methods map to WGSL:
     - `dimensions(): Vec2u` → `textureDimensions(t)`.
     - `sampleCompare(sampler: ComparisonSampler, direction: Vec3f,
       reference: f32): f32` → `textureSampleCompare(t, s, direction,
       reference)`. It is legal in a fragment kernel only. In a compute
       or vertex kernel, it is a TX19 diagnostic.
     - `sampleCompareLevel(sampler: ComparisonSampler, direction:
       Vec3f, reference: f32): f32` → `textureSampleCompareLevel(t, s,
       direction, reference)`. It is legal in each stage.
     WGSL has no `textureLoad` for a cube texture, so the wrapper has
     no `load`.
  6. A view with the dimension `"2d"`, `baseArrayLayer` k, and
     `arrayLayerCount` 1 of the six-layer texture is the depth
     attachment that writes face k. A `renderPipelineDepth` or
     `renderPipelineDepthL` pass (RN27) writes it. No new type exists
     for the writer.
- **TX20 — The host cube compare.** Rev 0, 2026-12-14.
  1. The host selects the face from the major axis of the direction
     `(x, y, z)`. The x axis wins if `|x| >= |y|` and `|x| >= |z|`.
     Else the y axis wins if `|y| >= |z|`. Else the z axis wins. The
     sign of the winning component selects the positive or the
     negative face. A GPU result for a tie between two axes is not
     defined by this block.
  2. The face gives `sc`, `tc`, and `ma`. This is the WebGPU cube
     selection table, the same as Vulkan's. x44 checks it on a GPU:

     | face | layer | `sc` | `tc` | `ma` |
     |------|-------|------|------|------|
     | `+x` | 0 | `-z` | `-y` | `x` |
     | `-x` | 1 | `+z` | `-y` | `x` |
     | `+y` | 2 | `+x` | `+z` | `y` |
     | `-y` | 3 | `+x` | `-z` | `y` |
     | `+z` | 4 | `+x` | `-y` | `z` |
     | `-z` | 5 | `-x` | `-y` | `z` |

     Then `u = (sc / |ma| + 1) / 2` and `v = (tc / |ma| + 1) / 2`.
  3. The host `nearest` filter compares the texel at `floor(u * size)`
     and `floor(v * size)`, each clamped to `[0, size - 1]`. The
     sampler address modes have no effect on a cube texture. The
     compare is the TX16 rule 6 compare.
  4. The host `linear` filter is not supported. A host compare with a
     `linear` sampler traps with TX20. A GPU filters across the face
     edges, and the host does not model it.
  5. A zero direction returns 0 on the host. A GPU result for a zero
     direction is not defined.
  6. `sampleCompare` and `sampleCompareLevel` have the same host body.
     `dimensions` returns `(size, size)`.
- **TX21 — The cube depth programs.** Rev 0, 2026-12-14.
  1. `b48-depth-cube` declares one layout class with a
     `TextureDepthCube` and a `ComparisonSampler`. A compute kernel
     calls `dimensions` and `sampleCompareLevel`. A fragment kernel
     calls `sampleCompare`. The program prints the layout entries'
     kind, sample type, view dimension, and sampler type by name. It
     runs the host body on a 4x4 cube with the rule 2 planes. It
     prints the rule 3 face sums, the rule 4 texel results, the
     results for a tie between two axes, and the result for a zero
     direction. The headless gate thus holds the face table, the u
     and v signs, and the layer order.
  2. `x44-live-depth-cube` creates a `depth32float` texture with six
     array layers of size 4x4. For each layer k, a
     `renderPipelineDepthL` pass through a `"2d"` view of layer k
     writes the plane `depth = c_k + 0.004 * px + 0.008 * py` at texel
     `(px, py)`, where `c_k = 0.125 * (k + 1)`. A compute kernel
     reads a `"cube"` view through a `less-equal` `nearest` comparison
     sampler.
  3. x44 compares one direction for each face (`+x`, `-x`, `+y`,
     `-y`, `+z`, `-z`) against the seven references `0.125 * j +
     0.0625` for j in 0 to 6. The face depths lie in `[c_k, c_k +
     0.036]`, so the sum of the passes for face k is `k + 1`, and each
     direction shows its own layer.
  4. x44 compares, for two texels of each face, a direction at the
     texel center against the host depth minus 0.002 and plus 0.002.
     With `less-equal`, the results are 1 and 0. A flipped u, a
     flipped v, or a swap of u and v gives another texel of the face,
     whose depth differs by at least 0.004, and fails.
  5. x44 compares each GPU result with the host body on the same
     image.
  6. Rejections, each red: `sampleCompare` in a compute kernel and in
     a vertex kernel (TX19), and a host compare with a `linear`
     sampler (a TX20 trap fixture).

## Explicit gradients (P57)

- **TX22 — `Texture2d.sampleGrad`.** Rev 0, 2026-12-20. Source: a
  request of 2026-12-20 from a downstream renderer. A terrain with
  three projections skips a projection whose weight is small, so its
  texture reads are in non-uniform control flow. `sample` must be in
  uniform control flow, and `sampleLevel` takes one scalar level and
  loses the anisotropic footprint. The requester measured, on Metal
  at 1920 x 1080, a frame 0.94 ms to 1.05 ms shorter with the skip
  and a largest pixel change of 90 of 255 with `sampleLevel`.
  1. `Texture2d<T>` gets `sampleGrad(sampler: Sampler, uv: Vec2f,
     ddx: Vec2f, ddy: Vec2f): Vec4f`. It emits
     `textureSampleGrad(tex, s, uv, ddx, ddy)`.
  2. The call is legal in each stage and in non-uniform control flow,
     the same as `sampleLevel`. WGSL restricts `textureSampleGrad`
     neither to the fragment stage nor to uniform control flow
     *(docs)*. The K40 uniformity check does not apply.
  3. The receiver can be a K37 binding parameter, and the sampler
     argument can be a sampler binding parameter (K37 rule 9).
  4. The host body ignores `ddx` and `ddy` and returns the value of
     `sampleLevel(sampler, uv, 0)`. A sampler with a filter that is
     not `nearest` traps with TX3, with the method name
     `sampleGrad`.
  5. `Texture2dArray<T>` gets no `sampleGrad`. It has no sampling
     method on the GPU (TX13), so `load` is its only read.
- **TX23 — The gradient programs.** Rev 0, 2026-12-20.
  1. `b54-sample-grad` declares a render pipeline whose fragment
     kernel calls `sampleGrad` inside an `if` on a varying, and a
     helper with a `Texture2d<f32>` parameter and a `Sampler`
     parameter that calls `sampleGrad`. The WGSL golden shows
     `textureSampleGrad`, and `naga` validates it. The program
     creates the pipeline in one PI14 validation scope. It also runs
     `sampleGrad` and `sampleLevel` at level 0 on the host with a
     `nearest` sampler and prints that the values are equal.
  2. `x49-live-sample-grad` draws a plane at a grazing angle into
     `rgba8unorm` targets. It samples a mipmapped `rgba8unorm`
     texture with a `linear` sampler with `maxAnisotropy` 8. Each mip
     level holds a different pattern, so a coarser level gives
     different pixels. The program draws three times: with `sample`,
     with `sampleGrad` and `dpdx(uv)` and `dpdy(uv)`, and with
     `sampleGrad` and four times those derivatives. The derivatives
     are computed before a branch on a varying that holds the
     `sampleGrad` call. The `sampleGrad` calls are in a K37 helper.
     The program checks that the first two targets differ by at most
     4 of 255 in each channel, and that the third target differs from
     the first in at least a quarter of the pixels. One mip level
     step is 16 of 255, so 4 is a quarter of a level. It prints the
     largest difference between the first two targets and the count
     of changed pixels of the third. It runs under dev and ship.
     Rev 1, 2026-12-20: the limit was 1 in Rev 0. Metal measured 2 at
     `3cea057`.
  3. A trap fixture shows the TX3 host trap of `sampleGrad` with a
     `linear` sampler.
  Red: b54 fails before TX22, because `Texture2d` has no
  `sampleGrad`. The third x49 draw is the red of the second.
