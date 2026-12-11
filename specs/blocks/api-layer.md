# Block: API layer (J-rules)

P0 contract. Rev 0, 2026-08-22. Rev 1 (the host-owned device caches its
queue, `GPUDeviceCreation`), 2026-10-30. Rev 2 (J15: the range form of
`writeBuffer`), 2026-12-05. Rev 3 (J15 Rev 1: optional parameters),
2026-12-05. Rev 4 (J16: the disposed state), 2026-12-05. Rev 5 (J17:
the borrowed `GPUDevice`), 2026-12-06. Rev 6 (J18: one device class),
2026-12-06. These rules come from the proof of
concept at <https://github.com/infosia/subscript-gpu>, restated as
first-party rules. The API generator, the `[api]` policy section, and
`lib/webgpu.ts` cite them by id.

## 1. Lifetime

- **J7 — Disposal replaces collection.** The API layer has no garbage
  collection. Every owned wrapper declares `dispose()` and
  `[Symbol.dispose]()`. An IDL `destroy()` method stays a separate
  method where the IDL has one. The facade C surface keeps its
  release names.

## 2. Coverage

- **J9 — The deviation catalogue.** Every IDL member of the covered
  subset is exactly one of three things: generated, deviation-rowed
  with a reason and the deviating shape, or excluded with a reason.
  The generator enforces the trichotomy. An unpoliced IDL member is a
  generation error. The check runs two-way per F18.

## 3. The host seam

- **J13 — The host handoff seam.** A generated API class takes its
  facade handles through a public constructor. The class holds those
  handles in public fields. A host wraps engine-owned handles through
  this seam. The seam is policy-required and fail-loud. (The proof
  of concept numbered this rule H15. H2, H3, and H5 are adapter rules
  in `facade-generator.md`, so the number moved.)

## 4. Attributes

- **J14 — An IDL attribute generates as a read accessor.** Rev 0,
  2026-08-25. subscript R37 gives a class a read accessor, so the
  API layer spells an IDL attribute the way the WebGPU JavaScript
  API spells it. A program writes `buffer.size`, `texture.format`,
  and `device.queue`. The generator emits `get name(): T { ... }`
  from the attribute plan, and the body is the body it emits today.

  The `attribute-method` pattern and its 14 deviation rows leave the
  policy. A faithful attribute is a generated member under J9, so it
  carries an `[[api.generate]]` row and no deviation row. The
  generator rejects the retired pattern name, so a stale row fails
  loudly.

  J18 removes `GPUHostOwnedDevice` and `GPUDeviceCreation`. The
  paragraph below is history. `GPUHostOwnedDevice` was a policy class, not an IDL class. Rev 1,
  2026-10-30 (P17, owner choice Q1): `GPUHostOwnedDevice.create`
  acquires one queue reference and caches it, so `queue` is a read
  accessor on both device classes, and a read never allocates.
  `GPUHostOwnedDevice.dispose()` (and `[Symbol.dispose]`) releases
  only that queue reference, never the device, which the host owns.
  Both device classes declare `implements GPUDeviceCreation`, a
  policy interface (subscript §208) with no IDL counterpart. Its
  members are the methods that both classes emit with the same
  signature (the creation methods and `hasFeature`) and the `queue`
  read accessor. `popErrorScope`,
  `destroy`, and `dispose` are not members, because their shapes
  differ. Its existing `host-owned-wrapper` row states the shape.

  A write accessor does not appear. Every covered IDL attribute
  except `label` is read-only, and `label` keeps its write-only
  method. The facade exposes no label getter, and subscript R37
  rejects a write accessor that has no read accessor beside it, so
  no accessor pair is possible. The `label-method` rows state that
  cause.

## 5. What is not a rule here

The proof of concept ran the API layer as slices named E1 through E8.
Those names are schedule labels. E1, E4, and E6 mean the encoder-area
rules of `facade-generator.md` in this repository. A test file that
carried a slice name carries an area name instead:
`api_encoders_red`, `api_device_events_red`,
`api_capability_queries_red`, `api_device_descriptor_red`.

Q32, Q33, R11, R16, R19, and every other Q- or R-id name a subscript
language feature or a subscript change request. They resolve in the
subscript repository.

## 5. Queue writes

- **J15 — `writeBuffer` takes an optional source range.** Rev 0,
  2026-12-05. Rev 1, 2026-12-05: subscript §406 accepts an optional
  parameter of a value type. Rev 1 removes the sentinel `<whole>` of
  Rev 0 and its named constant. The WebGPU method is
  `writeBuffer(buffer, bufferOffset, data, dataOffset?, size?)`. For a
  byte array, `dataOffset` and `size` count bytes.
  1. The API method is
     `writeBuffer(buffer: GPUBuffer, bufferOffset: u64, data: u8[], dataOffset?: u64, size?: u64): boolean`.
     The body tests presence with `== undefined` or `!= undefined`
     (§406 rule 3). `lib/webgpu.ts` declares no sentinel constant for
     this method. The method keeps no state between calls.
  2. If `dataOffset` and `size` are both absent, the method calls the
     whole-array export and returns `true`. The bytes that reach the
     backend do not change.
  3. Otherwise, an absent `dataOffset` is 0. A call cannot pass
     `size` without `dataOffset`, because §406 rejects an `undefined`
     argument. If `dataOffset` exceeds
     `data.length`, the method returns `false` and calls nothing. An
     absent `size` is `data.length - dataOffset`. Each passed value,
     the largest `u64` included, goes to the A6 export unchanged. The
     method returns whether the status is 1.
  4. The method makes no copy of `data`.
  5. The deviation row of `GPUQueue.writeBuffer` states the
     differences from JavaScript. JavaScript throws an
     `OperationError` for a range outside `data`, and this method
     returns `false` and writes nothing. JavaScript returns
     `undefined`, and this method returns a `boolean`.
  Tests: `programs/b36-write-buffer-range.ts` runs headless under dev
  and ship. A storage buffer holds three 16-byte records, each
  `(9, 9, 9, 9)`. A byte array holds `(1, 2, 3, 4)`, `(5, 6, 7, 8)`,
  and `(10, 11, 12, 13)`. After `writeBuffer(buffer, 16, bytes, 16, 32)`,
  a copy readback prints `(9, 9, 9, 9)`, `(5, 6, 7, 8)`,
  `(10, 11, 12, 13)`. The program also prints the result of a
  four-argument call, of a range outside the array (`false`, buffer
  unchanged), and of a range outside the buffer (the validation error
  of an error scope). Rev 1 adds two calls. A `size` of the largest
  `u64` with a `dataOffset` of 16 prints `false`, and the readback
  after it shows no change. A `size` of 0 prints `true`. Red at Rev 0:
  the first call prints `true` and writes the rest of the array.
  `programs/x33-live-write-buffer-range.ts` runs
  the first case on a device and reads the records back through a
  compute kernel.

## 6. Disposal

- **J16 — A disposed wrapper never reaches the backend.** Rev 0,
  2026-12-05. Source: a defect report of 2026-12-05 from a downstream
  renderer. Its program passed a disposed `GPUBuffer` to
  `setVertexBuffer`. The facade forwarded the released handle, and
  the process ended with `SIGABRT` and no message. webgpu.h does not
  define a call with a released handle, so the backend cannot report
  it. The guard is in the API layer, because only the API layer knows
  which wrapper a program disposed. Two wrappers can hold one handle,
  so a facade record of released handles is not correct.
  1. Each generated class with a `dispose()` method holds a disposed
     state. The read accessor `disposed: boolean` returns it. A new
     wrapper is not disposed, the J13 seam included.
  2. The first `dispose()` releases the handle, sets the handle field
     to the A7 null handle, and sets the disposed state. A later
     `dispose()` calls nothing and records nothing.
  3. A generated method or accessor that calls the facade examines,
     before the call, the receiver and each wrapper that the call
     passes to the facade. This includes a wrapper in a descriptor
     member and in an array element, at each depth. If one of them is
     disposed, the method calls no facade export. It records one usage
     error and returns the failure value of rule 5.
  4. A usage error is the text `<Class>.<member>: <DisposedClass> is
     disposed`. `<Class>.<member>` names the method that a program
     called, in the API spelling. `<DisposedClass>` names the class of
     the first disposed wrapper in the order of rule 3, receiver
     first. `gpu.nextUsageError(): string | null` removes and returns
     the oldest usage error, or returns `null` if none remains. Each
     instance of the API layer module holds one queue. The queue holds
     at most 64 usage errors. If the queue is full, a new usage error
     replaces the oldest one. Both tiers give the same text.
  5. The failure value depends on the result type. A `void` method
     returns. A `boolean` returns `false`, `GPUQueue.writeBuffer`
     included. A number returns 0, and a string returns `""`. An IDL
     enum returns its first IDL member, for example `"unmapped"` for
     `GPUBufferMapState`. The type of an enum alias does not change. A
     wrapper result is a new wrapper over the A7 null handle with its
     disposed state set. A `T | null` result is `null`. An `async`
     method returns its failure value with no suspension.
  6. A member that reads only script state and calls no facade export
     has no guard, for example the cached `GPUDevice.queue`.
  7. Outside this rule: the TypeGPU layer classes, which call the API
     layer and get its guard. A raw handle that a host passes to the
     facade with no wrapper. A wrapper whose parent a program
     disposed, because webgpu.h keeps the parent alive through the
     reference that the child holds *(docs)*. A wrapper used after
     `gpu.dispose()` is also outside this rule.
  Tests: `programs/b37-disposed-handle.ts` runs headless under dev and
  ship. Each item prints the result and the usage error. The items
  are a disposed buffer in `setVertexBuffer` and in `setIndexBuffer`,
  a disposed buffer as a receiver (`buffer.size`), a disposed texture
  view in a render pass descriptor, a disposed buffer in a bind group
  descriptor, a disposed render pipeline and a disposed bind group in
  a pass, a disposed command buffer in `submit`, and a second
  `dispose()`. A buffer disposed after `submit` and before
  `onSubmittedWorkDone` gives the bytes of a copy that the submit
  holds. After the items, `gpu.nextUsageError()` prints `null`. A
  generator test checks the guard text for a nested descriptor array,
  and two red fixtures check the A7 mirror checks. Red: the reproducer
  of the defect report, against the API layer without J16, ends with
  a signal. b37 reads `disposed`, so b37 does not type-check without
  J16.

- **J17 — A borrowed `GPUDevice`.** Rev 0, 2026-12-06. Source: a
  request of 2026-12-06 from a downstream renderer. Its library
  classes take `GPUDevice`. A window host owns its device, and
  `GPUHostOwnedDevice` is a different class, so the library cannot
  take that device. The policy interface `GPUDeviceCreation` is a
  constraint only, so it is not a field type (S100, measured by the
  requester at `9376447`).
  1. `GPUDevice.borrow(instance: SubscriptTypegpuInstance, device:
     SubscriptTypegpuDevice): GPUDevice` returns a borrowed wrapper.
     It acquires and caches one queue reference, as the constructor
     does. The constructor keeps its J13 shape and makes an owned
     wrapper.
  2. The first `dispose()` of a borrowed wrapper releases the queue
     reference and does not release the device. It sets the disposed
     state of J16. A later `dispose()` calls nothing.
  3. `destroy()` of a borrowed wrapper calls nothing. It records the
     usage error `GPUDevice.destroy: GPUDevice is borrowed`. After
     `dispose()`, the J16 text applies.
  4. Each other member of a borrowed wrapper is the member of an
     owned wrapper, the J16 guard included.
  5. Superseded by J18. A program that gives a host device to a
     library uses `GPUDevice.borrow`.
  6. `GPUDevice.popErrorScopeSync(): GPUError | null` pops the error
     scope and returns its result with no suspension. It pumps the
     instance event loop until the future completes, as
     `GPUHostOwnedDevice.popErrorScope` does, and gives the same
     result. It serves an owned wrapper and a borrowed wrapper, so a
     synchronous host export such as `init` pops its scope through a
     `GPUDevice`. The J16 guard applies with the failure value `null`.
     `popErrorScope` stays `async`. The pump has no limit. If the
     future never completes, the call does not return, as for
     `GPUHostOwnedDevice.popErrorScope`. Owner decision 2026-12-06.
  7. The policy row of `GPUDevice` states the borrowed form and
     `popErrorScopeSync`. Neither has an IDL counterpart.
  Tests: `programs/b38-borrowed-device.ts` runs headless under dev and
  ship. The program requests its own device. A class with a
  `GPUDevice` field takes `GPUDevice.borrow` of the device handle. The
  program writes and reads a buffer through the borrowed wrapper,
  disposes it two times, and calls `destroy()` on a second borrowed
  wrapper. Then it writes and reads a buffer through the owned
  wrapper. A use of the disposed borrowed wrapper prints its J16 usage
  error. The program prints each usage error, and a device error scope
  around the owned use prints no error. b38 also pops a
  validation scope with `popErrorScopeSync` on the borrowed wrapper
  around an invalid buffer creation and prints the error type, then
  around a valid one and prints `null`. `examples/window-triangle`
  uses `GPUDevice.borrow` and `popErrorScopeSync`.
  `tools/window.sh` runs it for 30 frames. Red: the borrowed form
  does not exist before J17, so b38 fails the checker. A borrowed
  `dispose()` that releases the device ends b38 with a signal on each
  tier.

- **J18 — One device class.** Rev 0, 2026-12-06. Owner decision
  2026-12-06. J17 gives `GPUDevice` a borrowed form and a synchronous
  pop, so `GPUHostOwnedDevice` has no member that `GPUDevice` lacks.
  1. `lib/webgpu.ts` has no `GPUHostOwnedDevice` and no
     `GPUDeviceCreation`. The generator emits neither, and their
     policy rows leave the policy. A stale row is a generation error,
     as for each unknown row.
  2. A host device is `GPUDevice.borrow(instance, device)`. A
     synchronous pop is `popErrorScopeSync()`.
  3. A library function that took `D extends GPUDeviceCreation` takes
     `device: GPUDevice` and has no type parameter for the device.
     This covers `lib/typegpu.ts`, `lib/typegpu-ui.ts`, and the bind
     group factory that `subscript-typegpu-gen` emits. A call site
     that wrote no type argument does not change.
  4. Each example uses `GPUDevice.borrow` and `popErrorScopeSync` in
     the place of the removed class and its `popErrorScope`.
  5. Each output golden and WGSL golden stays byte-identical.
  Tests: the harness test that compiles each example covers rule 4. A
  harness test and a generator test check that a program that names
  `GPUHostOwnedDevice` or `GPUDeviceCreation` fails the checker with
  the unknown-import diagnostic. The runtime test of two wrappers on
  one device handle uses an owned and a borrowed `GPUDevice`. Red: the
  new rejection tests against `lib/webgpu.ts` at P34 accept the
  program.

- **J19 — Tiled discovery.** Rev 1, 2026-12-07. Rev 0, 2026-12-06.
  Source: `facade.md` L16. The pinned `GPUFeatureName` has no value
  for `MultiSubpass`, so `hasFeature` cannot name it.
  1. `gpu.tiled: boolean` is a read accessor over
     `subscript_typegpu_tiled_available`.
  2. `GPUAdapter.hasMultiSubpass(): boolean` and
     `GPUDevice.hasMultiSubpass(): boolean` return the L16 rule 3
     result.
  3. `GPUAdapter.tiledCapabilities(): GPUTiledCapabilities | null`
     returns a `@ValueType` with the four L16 rule 4 values, or `null`
     if the export returns 2. With no table, it also records the usage
     error `GPUAdapter.tiledCapabilities: the backend has no tiled
     extension`.
  3a. *(Rev 1.)* `lib/webgpu.ts` declares `GPUTiledCapabilities` as a
     source `@ValueType` class with four `readonly` `u32` fields:
     `maxSubpasses`, `maxSubpassColorAttachments`,
     `maxInputAttachments`, and `estimatedTileMemoryBytes`. The member
     copies the four fields of the substrate record into a new value.
     No public name of the API layer resolves to
     `SubscriptTypegpuTiledCapabilities` (invariant 8). Rev 0 exported
     a type alias of the substrate class, because subscript before
     §409 rejected `V | null` for a source `@ValueType` class `V`
     (S011). subscript `a92010d2` (§409) accepts the form.
  4. Each member has the J16 guard. Each has a policy row with a
     reason, because none has an IDL counterpart.
  Tests: b40 and x35 (`facade.md` L16). Rev 1: a generator test
  checks that `lib/webgpu.ts` declares the class and has no type
  alias of a `SubscriptTypegpu` class. Red: the test fails against
  the P40 `lib/webgpu.ts`. b40 and x35 keep their goldens.

- **J20 — Subpasses.** Rev 0, 2026-12-06. Source: `facade.md` L17.
  The names come from the request and from yawgpu.
  1. `GPUDevice.createSubpassPassLayout(descriptor:
     GPUSubpassPassLayoutDescriptor): GPUSubpassPassLayout`. The
     descriptor is `{ label?, colorAttachments: GPUAttachmentLayout[],
     depthStencilAttachment?: GPUAttachmentLayout | null, subpasses:
     GPUSubpassLayout[], dependencies?: GPUSubpassDependency[] }`.
     `GPUAttachmentLayout` is `{ format, sampleCount?: u32 = 1 }`.
     `GPUSubpassLayout` is `{ colorAttachmentIndices: u32[],
     usesDepthStencil?: boolean = false, inputAttachments?:
     GPUSubpassInputAttachment[] }`, and an input attachment is
     `{ group, binding, sourceSubpass, sourceAttachment }`, each a
     `u32`. `GPUSubpassDependency` is `{ srcSubpass, dstSubpass,
     dependencyType: GPUSubpassDependencyType, byRegion?: boolean =
     true }`. `GPUSubpassDependencyType` is `"color-to-input" |
     "depth-to-input" | "color-depth-to-input"`.
  2. `GPUDevice.createSubpassRenderPipeline(descriptor:
     GPURenderPipelineDescriptor, passLayout: GPUSubpassPassLayout,
     subpassIndex: u32): GPURenderPipeline`.
  3. `GPUCommandEncoder.beginSubpassRenderPass(descriptor:
     GPUSubpassRenderPassDescriptor): GPUSubpassRenderPassEncoder`.
     The descriptor is `{ label?, passLayout, extent: GPUExtent3D,
     colorAttachments: GPUSubpassColorAttachment[],
     depthStencilAttachment?: GPUSubpassDepthStencilAttachment | null }`.
     A color attachment is `{ view, resolveTarget?: GPUTextureView |
     null, loadOp, storeOp, clearValue? }`. A depth-stencil attachment
     has the members of `GPURenderPassDepthStencilAttachment` that
     yawgpu declares.
  4. `GPUSubpassRenderPassEncoder` has `setPipeline`, `setBindGroup`,
     `setVertexBuffer`, `setIndexBuffer`, `draw`, `drawIndexed`,
     `setViewport`, `setScissorRect`, `nextSubpass`, and `end`, with
     the shapes of `GPURenderPassEncoder`.
  5. `GPUBindGroupLayoutEntry` gains `inputAttachment?:
     GPUInputAttachmentBindingLayout | null = null`, which is
     `{ sampleType?: GPUTextureSampleType = "float", multisampled?:
     boolean = false }`.
  6. `GPUSubpassPassLayout` and `GPUSubpassRenderPassEncoder` have
     `dispose()` and the J16 state and guard.
  7. With no L16 table, each J20 member calls nothing. It records the
     usage error `<Class>.<member>: the backend has no tiled
     extension` and returns the J16 failure value.
  8. Each J20 member and type has a policy row with a reason, because
     none has an IDL counterpart.
  Tests: `programs/a07-subpass-api.ts` runs headless under dev and
  ship with a WGSL text written in the program. It creates a pass
  layout of two color slots and a depth slot, and two subpass
  pipelines. A pass draws in subpass 0, calls `nextSubpass`, and draws
  in subpass 1. It prints `validation=null` for an error scope around
  the calls. A subpass pass after a copy command in the same encoder
  prints the error type of the device error. A call on a disposed
  pass layout and on a disposed encoder prints each J16 usage error.
  `programs/x36-live-subpass-api.ts` runs the same two subpasses on a
  device. Subpass 0 writes a constant color to slot 0, subpass 1
  reads it through an input attachment and writes it to slot 1, and a
  readback of slot 1 prints the color. Red: a07 fails the checker
  before J20. Rule 7 has no API-layer test, because the gate library
  has the L16 table. The facade half of rule 7 is L17 rule 4, and the
  L17 unit test covers it.

- **J21 — The backend type of an adapter.** Rev 0, 2026-12-10.
  Source: a request of 2026-12-10 from a downstream renderer. The
  renderer selects a render path by backend: on Vulkan, a pass with
  input attachments has a fixed driver cost. The facade record
  `SubscriptTypegpuAdapterInfo` has `backendType`, and the API layer
  dropped it. The IDL `GPUAdapterInfo` has no backend member.
  1. `GPUBackendType` is the string-literal alias `"undefined" |
     "null" | "webgpu" | "d3d11" | "d3d12" | "metal" | "vulkan" |
     "opengl" | "opengles"`. Each value is the name of a
     `WGPUBackendType` value in lower case.
  2. `GPUAdapterInfo` gains a fifth constructor field `readonly
     backendType: GPUBackendType`. The four string fields keep their
     order and values.
  3. `GPUAdapter.info()` and `GPUDevice.adapterInfo()` map the facade
     value. A value outside the nine gives `"undefined"`. The Noop
     backend of yawgpu gives `"null"`.
  4. The `GPUAdapterInfo` result-record row of the policy no longer
     excludes `backendType`. The member and the alias have a policy
     row with a reason, because neither has an IDL counterpart.
     `adapterType`, `vendorID`, and `deviceID` stay excluded.
     The generator rejects a policy that lists an extension member
     twice, names an unknown extension, or omits the row of an
     extension member. It also rejects a fallback value on a field that
     is not a mapped member of a non-nullable record.
  Tests: `programs/b43-backend-type.ts` prints `backendType` of
  `adapter.info()` and of `device.adapterInfo()` on Noop under dev
  and ship. The golden holds the Noop value of the gate library, and
  the tracking file records it. `programs/x40-live-backend-type.ts`
  prints whether the two values are equal and whether the value is
  `"metal"`, `"vulkan"`, or `"d3d12"`. A direct run on Apple M2 with
  the Metal library prints the value `"metal"`, and the tracking file
  records it. Red: b43 fails the checker before J21. Each generator
  rejection of rule 4 has a red case in
  `crates/webgpu-gen/tests/cases/api_capability_queries_red.rs`.

- **J22 — A borrowed `GPUAdapter`.** Rev 0, 2026-12-11. Source: a
  request of 2026-12-11 from a downstream renderer. A window host owns
  the instance, the adapter, and the device, and calls the synchronous
  exports of the program. `GPUDevice.borrow` (J17) gives the device.
  The tiled path needs `GPUAdapter.tiledCapabilities()` and
  `GPUAdapter.info()`. A synchronous export cannot call
  `gpu.requestAdapter()`, because subscript rejects an async call that
  no holder awaits (compiler.md §70, measured by the requester). The
  constructor makes an owned wrapper, and its `dispose()` releases the
  adapter of the host.
  1. `GPUAdapter.borrow(instance: SubscriptTypegpuInstance, adapter:
     SubscriptTypegpuAdapter): GPUAdapter` returns a borrowed wrapper.
     The constructor keeps its shape and makes an owned wrapper.
  2. The first `dispose()` of a borrowed wrapper does not release the
     adapter. It sets the disposed state of J16. A later `dispose()`
     calls nothing.
  3. Each other member of a borrowed wrapper is the member of an owned
     wrapper, the J16 guard included.
  4. The policy row of the `GPUAdapter` constructor states the
     borrowed form. It has no IDL counterpart.
  Tests: `programs/b44-borrowed-adapter.ts` runs headless under dev
  and ship. The program requests its own adapter and takes
  `GPUAdapter.borrow` of its handle. It prints whether `info()`,
  `hasMultiSubpass()`, and `tiledCapabilities()` of the borrowed
  wrapper equal those of the owned wrapper. It disposes the borrowed
  wrapper two times and prints the J16 usage error of a later member
  call. Then it reads `info()` and requests a device through the owned
  wrapper. The output does not depend on the adapter. A direct run on
  Apple M2 with a Metal library that has the tiled extension prints
  the golden, and the tracking file records it. Red: the borrowed form
  does not exist before J22, so b44 fails the checker. A borrowed
  `dispose()` that releases the adapter ends b44 with a signal on each
  tier.
