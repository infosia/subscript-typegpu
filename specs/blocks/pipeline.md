# Block: pipeline (PI-rules)

P2 contract. Rev 0, 2026-08-22. Rev 5 (PI15–PI18 guarded dispatch,
indirect), 2026-08-23. Rev 6 (PI15 Rev 1, PI18 Rev 1), 2026-08-23. Rev 7 (PI15 Rev 2
wrapper identity), 2026-08-24. Rev 8 (PI3 Rev 1, the layout
constructor), 2026-09-12. Rev 9 (PI2 Rev 1 inferred type arguments,
PI3 Rev 2 parameter properties), 2026-10-27. Rev 10 (the guard queue
Rev 3: always borrowed), 2026-10-30. Rev 11 (PI6 Rev 1 shared field
names), 2026-11-28. Plan §3 D1, D3, D10 and §4 govern
this block. Kernels are `kernel.md`. The runtime classes live in
`lib/typegpu.ts`.

## The declaration

- **PI1 — A pipeline is a module-level `const`.**
  `const stepPipeline = computePipeline(step,
  { workgroupSize: [64, 1, 1] });`. `computePipeline` is a library
  generic function in `lib/typegpu.ts`, with a real body that returns
  a `ComputePipelineSpec` (the kernel name and the workgroup size).
  The generator finds every call to `computePipeline` at module
  level, reads the kernel from the `FuncRef` argument, and reads the
  workgroup size from the descriptor literal. A non-literal size, a
  non-`FuncRef` kernel, or a declaration inside a function is a
  diagnostic. Rev 1: the descriptor names the pipeline with a string
  literal equal to the `const` name (the generator keys its outputs
  by it), and a workgroup axis of 0 is a diagnostic.
- **PI2 — The kernel signature by layout count.** `computePipeline<L0>`
  takes `(res: L0, ctx: ComputeInvocation) => void`.
  `computePipeline2<L0, L1>`, `computePipeline3<L0, L1, L2>`, and
  `computePipeline4<L0, L1, L2, L3>` take the two-, three-, and
  four-layout forms. Group index is parameter order. Measured
  2026-08-22: the checker accepts a named function as a generic
  function argument typed by a function type (RC-2 closed). The
  generator reads the layout classes from the kernel's parameter
  types and checks that each equals the declaration's type argument.
  Rev 1, 2026-10-27: the script can omit the type arguments, and the
  checker infers them from the kernel (subscript §149).
- **PI3 — A layout class is a plain class of binding fields.** Every
  field is a binding wrapper (PI5, TX1). Binding index is
  declaration order from 0. The class is not `@ValueType` and not
  `@Descriptor`. Rev 1, 2026-09-12: **the class declares one
  constructor and no other member.** The constructor takes one
  parameter per field, in declaration order, each typed as its
  field, and its body is the assignments `this.<field> =
  <parameter>` in the same order and nothing else. The generator
  reads the field list and never reads the constructor. A
  constructor of any other form, a method, an index signature, or
  an accessor is a PI3 diagnostic that names the class and the
  first departure. Rev 2, 2026-10-27: a constructor parameter
  property (subscript §198) declares its field and the assignment,
  so `constructor(public a: Uniform<A>) {}` is the same form. The GPU lane never constructs a layout class.
  The CPU lane constructs one with `new L(...)` and passes it to
  `simulateCompute` (CL1). *(Rev 0 spelled every field `name!:
  Wrapper<T>` with no constructor, and the CPU lane assigned the
  fields after `new L()`. subscript §108, measured at `403f8fc`,
  requires every field to hold a value before the constructor
  returns, and a `!` assertion does not count. The reply of
  2026-09-12 in `specs/tracking/language-request.md` declined a
  language change. The constructor is the spelling the S100
  diagnostic names.)*
- **PI4 — `ComputeInvocation` carries the builtins.** A library
  class with `globalId: Vec3u`, `localId: Vec3u`, `workgroupId:
  Vec3u`, `numWorkgroups: Vec3u`, `localIndex: u32`. The generator
  emits a `@builtin` parameter for each field the kernel reads and
  no other. The host never constructs one.

## Binding wrappers

- **PI5 — The buffer wrappers.** (P5 adds the texture wrappers, TX1.) `Uniform<T>`: the read accessor `$: T`. WGSL
  `var<uniform> name: T`. `Storage<T>`: `[index: u32]: T` readonly
  through `get(i)`, `length(): u32`. WGSL `var<storage, read> name:
  array<T>`. `MutStorage<T>`: `[index: u32]: T` through `get(i)` and
  `set(i, v)`, `length(): u32`. WGSL `var<storage, read_write>`.
  `T` is a schema class, a library vector or matrix, or `f32`,
  `i32`, `u32`. The wrappers have real bodies over a `T[]` so a
  kernel runs on the host (P7). Rev 1, 2026-08-25: the index form is
  the authored form (EG11). `get(i)` and `set(i, v)` are the
  accessors that subscript's index signature needs, and no program
  calls them by name. Rev 2, 2026-08-25: `Uniform<T>` takes the read
  accessor `$` on subscript R37 (EG11 Rev 1). Its read records as the
  method `$` with no arguments.
  Rev 3, 2026-11-01: `res.values[i]` is a call of `get`, so its value
  class result is a copy. subscript §218.1 rule 12a rejects
  `res.values[i].field = v` with S100, because the host write has no
  reader. A kernel with one writer copies the element, changes the
  copy, and stores it with `res.values[i] = copy`. A kernel with
  several writers binds a `MutStorage` of the cell type, so that each
  invocation stores its own cell.
- **PI6 — Binding access emits the variable.** `res.params.$` →
  `params` (a copy into the local the author declared, `var` for a
  value class per K8). `res.particles[i]` → `particles[i]`.
  `res.particles[i] = v` → `particles[i] = v;`.
  `res.particles.length()` → `arrayLength(&particles)`. `res` itself
  never appears in WGSL. A layout class passed anywhere but the
  kernel's parameter is a diagnostic.
  Rev 1, 2026-11-28: a field name that two or more groups of one
  module share emits as `<field>_<group index>` in each of those
  groups, on the declaration and on every access. A field name that
  one group holds keeps its source name. A generated name that
  equals another module-scope name gets a `_` suffix, repeated until
  the name is free. The support module and the layout facts keep the
  source field names. A WGSL shell body (K29) names a shared field
  by its generated name. The rule
  covers every pipeline form with more than one group. Measured at
  `e758f5d`: `computePipeline2` over two layouts with a `pixels`
  field emitted two globals named `pixels`, and `naga` gave
  `redefinition of pixels`.
- **PI7 — Uniform schemas.** A schema behind `Uniform<T>` obeys
  LY11 (SC10). The generator runs the uniform check on every such
  schema.

## Generated artifacts

- **PI8 — The support module's exports.** Rev 2, 2026-08-23. For
  each declaration `<name>` the generator emits `<name>_WGSL:
  string`, `<name>_ENTRY: string`, three `u32` constants
  `<name>_WORKGROUP_X`, `_Y`, `_Z`, `<name>_HOST_RUNNABLE: boolean`
  (CL2), and, per layout class of the declaration,
  `<name>_LAYOUT<g>: BindGroupLayoutSpec` (a library `@Descriptor`
  with an entries array of `{ binding, visibility, kind,
  minBindingSize }`, every size from the layout engine, a type the
  engine cannot size is a diagnostic). Per layout class `L` it
  emits `@Descriptor class LResources` and the factories
  `createLResources(...)` and `create<Name>BindGroup<g>(device,
  pipeline, resources)` (EG1). Schema constants per SC11 continue.
  The discovery check (SC1a Rev 1) poisons every generated name. Rev
  0 and Rev 1 of this rule allowed constants only; the record of
  those revisions is `specs/tracking/p2-kernels.md` and
  `p6-ergonomics.md`. Rev 3, 2026-12-04: these exports go to the
  support module of the declaring module (`library.md` LB6 rule 3).
  A layout class that pipelines in two support modules use is a PI8
  diagnostic (LB6 rule 7).
- **PI9 — The runtime class.** `lib/typegpu.ts` exports
  `createComputePipeline(device, wgsl, entry, layouts:
  BindGroupLayoutSpec[], workgroup: FixedArray<u32, 3>):
  ComputePipeline` (a free function, because subscript has no static
  methods), `ComputePipeline.bindGroupLayout(g): GPUBindGroupLayout`,
  `dispatch(encoder, groups: GPUBindGroup[], x, y, z)`,
  `dispatchThreads(encoder, groups, x, y, z)` (rounds each axis up by
  its workgroup size), `dispose()`, and `createBindGroup(device,
  layout: GPUBindGroupLayout, spec: BindGroupLayoutSpec, resources:
  BindingResource[], guardBuffer): GPUBindGroup` (the resources are
  buffers, texture views, and samplers per TX4 Rev 1, the guard
  buffer per PI15; positional, binding order equals
  declaration order, a count mismatch traps with both counts). It
  builds on `lib/webgpu.ts` and `lib/typegpu-types.ts` only.
- **PI10 — The WGSL golden.** Per K16. The harness module
  `wgsl_goldens` compares every `<stem>.<name>.wgsl` and validates
  it with naga.

## Programs

- **PI11 — Gate programs print structure.** A `b` program creates
  the pipeline through the generated constants, creates buffers
  sized from schema constants, creates bind groups through the
  typed factory or the positional call, encodes a dispatch, submits,
  runs `simulateCompute` when the pipeline is host-runnable and
  prints its `host:` line (CL4), and prints markers,
  constants by name, and the WGSL line count. Noop executes no
  shader, so a `b` program never prints a result buffer.
- **PI12 — Live programs compute.** An `x` program writes input
  data through `Context.bytesOf` (BF7), dispatches on a real
  adapter, reads back through `Context.fromBytes`, compares with a
  host computation (`simulateCompute` where CL3 applies), and prints
  `PASS`.

## Guarded dispatch and indirect (P8 slice 2)

- **PI15 — A guarded declaration owns one hidden binding.** Rev 1,
  2026-08-23. `ComputePipelineSpec` gains `guarded?: boolean =
  false`, on the one-layout form `computePipeline<L>` only: `guarded`
  on `computePipeline2`, `3`, or `4` is a diagnostic. For a guarded
  declaration the generator emits the kernel body inside
  `if (gid.x < guard.x && gid.y < guard.y && gid.z < guard.z) {
  ... }` where `gid` is the global invocation id and `guard` is a
  hidden `var<uniform> <name>_guard: vec3<u32>` at the last layout's
  group and the highest binding index plus one. That `if` is
  non-uniform control flow, so a guarded kernel whose call graph
  reaches `workgroupBarrier` or `storageBarrier` is a diagnostic
  (PI15): the guard and a barrier do not combine. The hidden binding
  appears in `<name>_LAYOUT<g>` as an entry of `kind: "guard"` and
  in no resources class (EG1). `createComputePipeline` creates a
  16-byte `UNIFORM + COPY_DST` buffer for every `guard` entry it
  finds and disposes it in `dispose()`. `createBindGroup` and the
  typed factories append the guard buffer for a `guard` entry, so
  the author's resource list is unchanged. `dispatchThreads(encoder,
  groups, x, y, z)` writes `[x, y, z, 0]` to the guard buffer through
  the device's queue before it records the pass. `dispatch` and
  `dispatchTimed` write the workgroup count times the workgroup
  size. The write is a queue operation and the pass is a recorded
  command, so one command encoder carries at most one guarded
  dispatch of one pipeline: the pipeline remembers the encoder
  wrapper of its last guard write and traps with `PI15`, the method,
  and the counts when a second guarded dispatch passes the same
  wrapper. The comparison is wrapper reference identity, never the
  raw handle: the allocator reuses a disposed handle's address, so a
  handle comparison trapped a fresh per-frame encoder (measured
  2026-08-24, the boids example). A different wrapper clears the
  memory. An author's own guard stays: the
  generator never rewrites a statement. On the host,
  `simulateComputeThreads` skips every invocation whose global id
  is outside `[x, y, z]` for a guarded spec, and `simulateCompute`
  runs every invocation of every workgroup. A `guarded` value that
  is not a literal is a diagnostic.

  Rev 2, 2026-08-25: the guard queue's ownership is explicit. A
  `ComputePipeline` never releases a queue wrapper it did not
  create. `createComputePipeline` takes the owned device's cached
  queue, which the device owns and disposes, and marks it not owned.
  `createComputePipelineHost` takes a wrapper that
  `GPUHostOwnedDevice.queue()` created for it, and marks it owned
  (history: api-layer.md J18 removes that class and the `*Host`
  helpers are gone since P17).
  `dispose()` disposes the queue only when the pipeline owns it. The
  earlier text disposed it in both cases, so a guarded pipeline
  released the device's queue, and a later read of `device.queue`
  reached a released handle. Rev 3, 2026-10-30 (P17): both device
  classes cache their queue (api-layer.md Rev 1), so a
  `ComputePipeline` always borrows the queue, never disposes it, and
  holds no ownership flag. `createComputePipelineHost` is removed
  (ergonomics.md EG10 Rev 2).

  Rev 4, 2026-11-13: each guarded dispatch records its own guard
  upload. The Rev 1 queue write was not part of the encoder, so two
  encoders recorded before one submit both read the last bounds
  (review R1, 2026-11-13, static analysis at `3afd663`). The wrapper
  check rejected only the same encoder twice in a row and did not see
  the sequence A, B, A. Rule: a guarded `dispatch`, `dispatchThreads`,
  or `dispatchTimed` creates a 16-byte `COPY_SRC + COPY_DST` staging
  buffer, writes `[x, y, z, 0]` to it through the queue, and records
  `copyBufferToBuffer(staging, 0, guard, 0, 16)` for every guard
  buffer before it records the pass. Then it releases the staging
  wrapper. A release is not a destroy, so the recorded command keeps
  the staging buffer alive until execution *(docs: the WebGPU object
  model)*. Each staging buffer receives one write, so no later queue
  write overwrites the bounds of a recorded dispatch. The commands of
  one encoder execute in record order, so one encoder can carry any
  number of guarded dispatches. The `PI15` encoder trap and the
  remembered wrapper are removed. `ComputePipeline` borrows the device
  for the staging buffers and never disposes it.
  The pipeline holds the device through a stored function that
  captures it (subscript §274, language-request.md R41), so
  `ComputePipeline` has no type parameter.
- **PI16 — Indirect dispatch.** `ComputePipeline` gains
  `dispatchIndirect(encoder, groups, buffer: GPUBuffer, offset:
  u64)`, which records `dispatchWorkgroupsIndirect`. On a guarded
  pipeline `dispatchIndirect` traps with `PI16`, because the guard
  count is not known to the host. Render indirect draws stay with
  the API layer (RN11): `pass.drawIndirect` and
  `pass.drawIndexedIndirect` exist in `lib/webgpu.ts`.
- **PI17 — The indirect argument schemas.** `lib/typegpu-types.ts`
  exports `@ValueType class DispatchIndirectArgs { x: u32; y: u32; z:
  u32 }`, `DrawIndirectArgs { vertexCount; instanceCount;
  firstVertex; firstInstance: u32 }`, and `DrawIndexedIndirectArgs {
  indexCount; instanceCount; firstIndex: u32; baseVertex: i32;
  firstInstance: u32 }`, with the byte layouts WebGPU fixes (12, 16,
  and 20 bytes). A program writes them with `Context.bytesOf` into a
  buffer with `INDIRECT` usage. The layout engine sizes them like
  any schema, and `b16-indirect` prints the three sizes by value.
- **PI18 — The slice 2 rejections.** Rev 1. A non-literal
  `guarded`, a guarded kernel that reaches a barrier (PI15), `guarded`
  on a multi-layout form (PI15), a second guarded dispatch into one
  encoder (PI15 trap, `t`-style), a `dispatchIndirect` on a guarded
  pipeline (PI16 trap, `t`-style). A guarded declaration whose last
  layout has no free binding index below the device limit is not
  checked (the backend reports it through PI14). Each with a fixture
  and one diagnostic.

## Backend rejections

- **PI14 — A backend rejection is a visible failure.** Rev 1,
  2026-08-23. Every program that creates a shader module or a
  pipeline pushes a `validation` error scope before its first
  creation call and pops it after its last pipeline creation. A
  popped error ends the program: an `x` program prints
  `FAIL validation` and the error's first line, a `b` or `a`
  program prints `pipeline:invalid` and then `FAIL` (T2: the
  message text never enters a golden). The runtime helpers
  `createComputePipeline`, `createRenderPipeline`, and
  `createSubpassRenderPipeline` (`render.md` RN26) document that they
  run inside the caller's scope. A program with no shader
  module and no pipeline has no scope and does not cite PI14. A
  harness test asserts, through the HIR, that every program with a
  creation call contains one `pushErrorScope("validation")` before
  one `popErrorScope`, and that a program without a creation call
  contains neither. Rev 2, 2026-12-06 (api-layer.md J17 rule 6):
  `popErrorScopeSync` on a `GPUDevice` counts as the pop. The test
  examines only the body of `main`.

## Rejections

- **PI13 — Each rejection is a named diagnostic with a red fixture.**
  Rev 1, 2026-08-22. The generator's set: a layout field that is not
  a wrapper, a wrapper `T` outside PI5, a non-literal workgroup size,
  a declaration inside a function, a layout class used as a local, a
  uniform schema that violates LY11, a declaration type argument
  that differs from the kernel's parameter type (PI2). Two cases
  never reach the generator: an `async` kernel and a kernel with a
  non-`void` return fail subscript's checker first, because the
  declaration's function type does not match. Their fixtures assert
  the checker's diagnostic. The generator never relabels a checker
  diagnostic and never reads the program text. Rev 2, 2026-11-09:
  subscript §240 rule 2 accepts a function with a value result at a
  `void` function-type place, so a kernel with a non-`void` return
  now passes the checker. The generator rejects it with K1, and the
  text names the kernel and its result type. An `async` kernel stays
  a checker diagnostic.
