// GENERATED FILE — DO NOT EDIT.
// The API layer is emitted from pinned GPUWeb IDL, the subscript-typegpu.h mirror, and API policy.
// Boundary handles and future polling are implementation details.
//
// API policy deviations:
// - *.dispose: J7 replaces JavaScript garbage-collection lifetime with explicit dispose(). J16 exposes disposed and records rejected uses for gpu.nextUsageError().
// - gpu: the exported gpu constant replaces navigator.gpu because the DOM surface is excluded
// - GPUShaderModule.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUComputePipeline.getBindGroupLayout: the facade names the WebIDL index parameter groupIndex. The generated API keeps the IDL name and joins it explicitly
// - GPUComputePipeline.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPURenderPipeline.getBindGroupLayout: the facade names the WebIDL index parameter groupIndex. The generated API keeps the IDL name and joins it explicitly
// - GPURenderPipeline.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUProgrammableStage.entryPoint: JavaScript can omit entryPoint when exactly one matching shader entry can be inferred, while this API requires the entry-point name explicitly
// - GPUProgrammableStage.constants: WebIDL's map literal { constants: { gain: 2.0 } } is not expressible, so JavaScript users must supply an entry array { constants: [{ key: "gain", value: 2.0 }] }. Unlike a record, the array can contain duplicate keys, so duplicates become backend validation errors instead of an unrepresentable state
// - GPUComputePipelineDescriptor.layout: IDL requires a layout handle or the string "auto". This API makes layout optional and replaces "auto" with null, so omission/null selects automatic layout *(docs)* and an accidentally omitted layout produces a pipeline whose bind groups cannot be shared through an explicit GPUPipelineLayout
// - GPUVertexState.entryPoint: JavaScript can omit entryPoint when exactly one matching shader entry can be inferred, while this API requires the entry-point name explicitly
// - GPUVertexState.constants: WebIDL's pipeline-constant map is not expressible, so JavaScript users must supply key/value entry objects in an array. Unlike a record, the array can contain duplicate keys, so duplicates become backend validation errors instead of an unrepresentable state
// - GPUVertexState.buffers: the IDL sequence permits null holes for unused vertex-buffer slots, while the facade aggregate array cannot carry null elements, so JavaScript users can provide only concrete GPUVertexBufferLayout entries
// - GPUDepthStencilState.depthWriteEnabled: JavaScript distinguishes an absent depthWriteEnabled from false, but Q33 has no absence-capable boolean member. Callers must state true or false and the facade receives that explicit optional-bool value
// - GPUColorTargetState.blend: JavaScript expresses an absent blend member by omission. This API also accepts explicit null, and omission or null both disable blending
// - GPUFragmentState.entryPoint: JavaScript can omit entryPoint when exactly one matching shader entry can be inferred, while this API requires the entry-point name explicitly
// - GPUFragmentState.constants: WebIDL's pipeline-constant map is not expressible, so JavaScript users must supply key/value entry objects in an array. Unlike a record, the array can contain duplicate keys, so duplicates become backend validation errors instead of an unrepresentable state
// - GPUFragmentState.targets: the IDL sequence permits null holes for disabled color targets, while the facade aggregate array cannot carry null elements, so JavaScript users can provide only concrete GPUColorTargetState entries
// - GPURenderPipelineDescriptor.layout: IDL requires a layout handle or the string "auto". This API makes layout optional and replaces "auto" with null, so omission/null selects automatic layout *(docs)* and an accidentally omitted layout produces a pipeline whose bind groups cannot be shared through an explicit GPUPipelineLayout
// - GPURenderPipelineDescriptor.depthStencil: JavaScript omits depthStencil to disable depth/stencil state. This API also accepts explicit null, and omission or null both pass a null facade pointer
// - GPURenderPipelineDescriptor.fragment: JavaScript omits fragment for a no-color-output pipeline. This API also accepts explicit null, and omission or null both pass a null facade pointer
// - GPU.requestAdapter: the facade exports only subscript_typegpu_instance_request_adapter(instance) and no options-bearing entry point, so this API drops the IDL options argument and polls the facade future explicitly
// - GPUAdapter.requestDevice: GPUDeviceDescriptor is lowered through the facade's WithDescriptor route and requiredFeatures entries are passed without filtering, so an unsupported feature fails the request rather than being dropped. JavaScript rejects requestDevice with a DOMException on failure, while this API resolves null without an error reason or message
// - GPUDeviceDescriptor.requiredLimits: WebIDL accepts an open record<DOMString, GPUSize64>, while this API uses a fixed-key GPURequiredLimits descriptor for the 32 fields exposed by the facade (29 u32 and 3 u64), so arbitrary keys, the four compatibility-only limits, and values above u32 for narrowed fields are unavailable. Public zero is reserved for omission and cannot request a real zero-valued limit, lowering u32 omission to WGPU_LIMIT_U32_UNDEFINED and leaving the three u64 fields for the facade's F13 zero-to-undefined rule
// - GPUDevice.@constructor: JavaScript exposes no GPUDevice constructor. The constructor owns the device. GPUDevice.borrow has no IDL counterpart and returns a GPUDevice for a host-owned device. GPUHostOwnedDevice.create gives the same lifetime with a separate type. Each form acquires and caches one queue reference. Disposing either borrowed form releases only that reference. Calling destroy on a borrowed GPUDevice records a usage error. GPUDevice.popErrorScopeSync also has no IDL counterpart. It pumps the instance event loop and returns the scope result synchronously for owned and borrowed devices.
// - GPUDeviceCreation.@interface: The interface declares shared creation methods, hasFeature, and the borrowed queue accessor. An interface is a type parameter constraint and has no value form.
// - GPUBuffer.mapAsync: the facade accepts explicit offset and size values and exposes mapping completion as Promise<boolean> while encapsulating future polling
// - GPUBuffer.getMappedRange: ArrayBuffer and raw pointers are unavailable, so readMappedRange(offset, size) and writeMappedRange(offset, data) require explicit ranges. Failed reads return an empty u8[] indistinguishable from zero-size success
// - GPUBuffer.readMappedRangeF32: the IDL spells this element type as Float32Array inside BufferSource, and subscript has no typed-array view. Offset counts bytes and count counts elements
// - GPUQueue.writeBuffer: J15 accepts byte arrays with dataOffset?: u64 and size?: u64. JavaScript returns undefined and throws OperationError for a range outside data. This method returns a boolean and returns false without writing for an invalid source range.
// - GPUQueue.writeBufferF32: the IDL spells this element type as Float32Array inside BufferSource, and subscript has no typed-array view. BufferOffset counts bytes and data length counts elements
// - GPUQueue.onSubmittedWorkDone: the facade exposes completion status as Promise<boolean> while encapsulating future polling
// - GPUAdapter.features: the IDL GPUSupportedFeatures setlike attribute becomes hasFeature(name). Without a set type or facade enumeration, callers lose the stable set object, iteration, size, and features.has(name) spelling
// - GPUAdapter.limits: the readonly SameObject limits attribute becomes limits(), which returns a fresh GPUSupportedLimits record. A failed i32 facade fill returns null rather than a success-looking zero record
// - GPUAdapter.info: the readonly SameObject info attribute becomes info(), which returns a fresh GPUAdapterInfo record. A failed boolean facade fill returns null rather than a success-looking empty record
// - GPUDevice.features: the IDL GPUSupportedFeatures setlike attribute becomes hasFeature(name). Without a set type or facade enumeration, callers lose the stable set object, iteration, size, and features.has(name) spelling
// - GPUDevice.limits: the readonly SameObject limits attribute becomes limits(), which returns a fresh GPUSupportedLimits record. A failed i32 facade fill returns null rather than a success-looking zero record
// - GPUDevice.adapterInfo: the readonly SameObject adapterInfo attribute becomes adapterInfo(), which returns a fresh GPUAdapterInfo record. A failed boolean facade fill returns null rather than a success-looking empty record
// - GPUDevice.createComputePipelineAsync: JavaScript rejects with a GPUPipelineError carrying reason and message, while this API resolves null and carries neither directly. Callers must use a separate device error scope to obtain the backend error type and message
// - GPUDevice.createRenderPipelineAsync: JavaScript rejects with a GPUPipelineError carrying reason and message, while this API resolves null and carries neither directly. Callers must use a separate device error scope to obtain the backend error type and message
// - GPUDevice.createCommandEncoder: JavaScript omits the empty descriptor on createCommandEncoder(). This API keeps a typed createCommandEncoder(descriptor) and provides createCommandEncoderDefault() for omission
// - GPUDevice.lost: JavaScript exposes a once-resolving device.lost promise attribute that can be awaited at setup. Without promise attributes this API provides non-consuming deviceLostInfo(), so callers must poll at chosen points and can read the same record repeatedly. Each call pumps the instance event loop and can complete unrelated futures
// - GPUDevice.popErrorScope: JavaScript rejects a failed pop and resolves a GPUError subclass or null. This API polls the F6 delivery separately, then converts a captured fill to flattened GPUError, so delivery-status failure, fill-take failure, and a successful NoError fill all resolve null and carry no rejection detail
// - GPUDevice.onuncapturederror: JavaScript handler registration becomes consuming nextUncapturedError() over the F11 FIFO. Callers lose EventTarget delivery and preventDefault, errors are observed only when the program drains, and unlike deviceLostInfo() the drain does not pump the instance event loop
// - GPUDevice.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUBuffer.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUQueue.submit: the public method keeps IDL's commandBuffers name while explicitly joining the facade's R11-collapsed commands handle array. The array shape is unchanged
// - GPUQueue.writeTexture: the facade reorders the IDL byte source after its three lowered copy dictionaries and accepts u8[] instead of AllowSharedBufferSource
// - GPUQueue.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUTexture.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUTextureView.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUSampler.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUTextureViewDescriptor.mipLevelCount: WebIDL permits omission, while this API requires an explicit mipLevelCount instead of exposing the facade's undefined-count sentinel as a descriptor default, so callers lose backend-derived remaining-level selection
// - GPUTextureViewDescriptor.arrayLayerCount: WebIDL permits omission, while this API requires an explicit arrayLayerCount instead of exposing the facade's undefined-count sentinel as a descriptor default, so callers lose backend-derived remaining-layer selection
// - GPUTexelCopyBufferLayout.bytesPerRow: WebIDL permits omission, while this API requires an explicit bytesPerRow instead of exposing the facade's undefined-stride sentinel as a descriptor default, so callers lose the omission form where WebGPU permits inferred layout
// - GPUTexelCopyBufferLayout.rowsPerImage: WebIDL permits omission, while this API requires an explicit rowsPerImage instead of exposing the facade's undefined-stride sentinel as a descriptor default, so callers lose the omission form where WebGPU permits inferred layout
// - GPUBindGroupLayout.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUBindGroup.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUPipelineLayout.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUBindGroupLayoutEntry.binding: the facade's bindingArraySize field is fixed to zero because JavaScript bind-group-layout entries have no binding-array member in the selected IDL
// - GPUBindGroupLayoutEntry.buffer: the optional JavaScript buffer layout becomes GPUBufferBindingLayout | null. Null is lowered to the facade BindingNotUsed sentinel, while setting more than one layout kind remains a backend validation error rather than a type error
// - GPUBindGroupLayoutEntry.sampler: the optional JavaScript sampler layout becomes GPUSamplerBindingLayout | null. Null is lowered to the facade BindingNotUsed sentinel, while setting more than one layout kind remains a backend validation error rather than a type error
// - GPUBindGroupLayoutEntry.texture: the optional JavaScript texture layout becomes GPUTextureBindingLayout | null. Null is lowered to the facade BindingNotUsed sentinel, while setting more than one layout kind remains a backend validation error rather than a type error
// - GPUBindGroupLayoutEntry.storageTexture: the optional JavaScript storage-texture layout becomes GPUStorageTextureBindingLayout | null. Null is lowered to the facade BindingNotUsed sentinel, while setting more than one layout kind remains a backend validation error rather than a type error
// - GPUBindGroupEntry.resource: the JavaScript API's one resource union becomes nullable buffer, sampler, and textureView members plus buffer offset and size. GPUTexture shorthand and GPUExternalTexture are unavailable, and setting none or more than one handle is a backend validation error rather than a type error
// - GPUBufferBinding.size: WebIDL omission means the rest of the buffer. The public default 0 lowers through the facade's 0-to-WGPU_WHOLE_SIZE rule, and zero is never a valid binding size, so no valid JavaScript size is conflated and this is not an R16 case
// - GPUPipelineLayoutDescriptor.bindGroupLayouts: the IDL accepts null holes in the bind-group-layout sequence, but the facade handle-element array cannot carry null elements, so the public array accepts only concrete GPUBindGroupLayout wrappers
// - GPURenderBundleEncoderDescriptor.colorFormats: JavaScript permits null holes for unused color attachments, while the facade enum array cannot carry null elements, so callers can provide only concrete GPUTextureFormat values
// - GPUComputePassTimestampWrites.beginningOfPassWriteIndex: IDL omission is represented by the pinned WGPU_QUERY_SET_INDEX_UNDEFINED u32 sentinel. The public default preserves omission without exposing an additional value
// - GPUComputePassTimestampWrites.endOfPassWriteIndex: IDL omission is represented by the pinned WGPU_QUERY_SET_INDEX_UNDEFINED u32 sentinel. The public default preserves omission without exposing an additional value
// - GPURenderPassTimestampWrites.beginningOfPassWriteIndex: IDL omission is represented by the pinned WGPU_QUERY_SET_INDEX_UNDEFINED u32 sentinel. The shared pass-timestamp descriptor preserves omission
// - GPURenderPassTimestampWrites.endOfPassWriteIndex: IDL omission is represented by the pinned WGPU_QUERY_SET_INDEX_UNDEFINED u32 sentinel. The shared pass-timestamp descriptor preserves omission
// - GPUComputePassDescriptor.timestampWrites: IDL omission disables pass timestamp writes. This API also accepts explicit null, and omission or null both pass a null facade pointer
// - GPURenderPassColorAttachment.view: IDL accepts a GPUTexture or GPUTextureView, while the facade accepts only a texture-view handle. Callers lose the GPUTexture shorthand and must provide a GPUTextureView, which remains required
// - GPURenderPassColorAttachment.depthSlice: IDL omission is represented by the pinned WGPU_DEPTH_SLICE_UNDEFINED u32 sentinel, preserving the absence required by non-3d attachments
// - GPURenderPassColorAttachment.resolveTarget: IDL accepts a GPUTexture or GPUTextureView when present, while the facade accepts only a texture-view handle. Callers lose the GPUTexture shorthand, and omission or null disables resolve
// - GPURenderPassColorAttachment.clearValue: GPUColor is a dictionary-or-sequence union. Callers must use { r, g, b, a } and lose the [r, g, b, a] sequence spelling, while omission keeps the IDL zero-color default
// - GPURenderPassDepthStencilAttachment.view: IDL accepts a GPUTexture or GPUTextureView, while the facade accepts only a texture-view handle. Callers lose the GPUTexture shorthand and must provide a GPUTextureView
// - GPURenderPassDepthStencilAttachment.depthClearValue: IDL absence uses a NaN sentinel that cannot cross the public API, so callers must state depthClearValue even when the selected load operation ignores it
// - GPURenderPassDescriptor.colorAttachments: IDL permits null holes for unused color attachments, while the facade aggregate array cannot carry null elements, so callers can provide only concrete GPURenderPassColorAttachment entries
// - GPURenderPassDescriptor.depthStencilAttachment: IDL omission disables the depth/stencil attachment. This API also accepts explicit null, and omission or null both pass a null facade pointer
// - GPURenderPassDescriptor.occlusionQuerySet: IDL omission disables occlusion queries. This API also accepts explicit null, and omission or null both pass a null query-set handle
// - GPURenderPassDescriptor.timestampWrites: IDL omission disables render-pass timestamp writes. This API also accepts explicit null, and omission or null both pass a null facade pointer
// - GPUTexelCopyBufferInfo.bytesPerRow: WebIDL permits omission, while this API requires an explicit bytesPerRow instead of exposing the facade's undefined-stride sentinel as a descriptor default, so callers lose the omission form where WebGPU permits inferred layout
// - GPUTexelCopyBufferInfo.rowsPerImage: WebIDL permits omission, while this API requires an explicit rowsPerImage instead of exposing the facade's undefined-stride sentinel as a descriptor default, so callers lose the omission form where WebGPU permits inferred layout
// - GPUCommandEncoder.copyBufferToBuffer: this API keeps the explicit-offset overload and drops JavaScript's source/destination convenience overload. Size is required because the facade does not expose the whole-size sentinel
// - GPUCommandEncoder.beginComputePass: JavaScript omits the empty compute-pass descriptor. This API keeps a typed beginComputePass(descriptor) and provides beginComputePassDefault() for omission
// - GPUCommandEncoder.clearBuffer: JavaScript can omit offset and size to clear the rest of the buffer. The facade exposes no whole-size sentinel, so this API requires both an explicit offset and an explicit size
// - GPUCommandEncoder.finish: JavaScript omits the empty command-buffer descriptor. This API keeps finish(descriptor) and provides finishDefault() for omission
// - GPUCommandEncoder.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUComputePassEncoder.setBindGroup: this API keeps setBindGroup(index, bindGroup, dynamicOffsets = []) and drops the Uint32Array subrange overload with dynamicOffsetsDataStart/dynamicOffsetsDataLength. Callers lose zero-copy subrange selection
// - GPUComputePassEncoder.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPURenderPassEncoder.setBindGroup: this API keeps setBindGroup(index, bindGroup, dynamicOffsets = []) and drops the Uint32Array subrange overload with dynamicOffsetsDataStart/dynamicOffsetsDataLength. Callers lose zero-copy subrange selection
// - GPURenderPassEncoder.setIndexBuffer: JavaScript can omit offset and size to bind the rest of the index buffer. The facade exposes no whole-size sentinel, so this API requires both, while retaining the IDL indexFormat name
// - GPURenderPassEncoder.setVertexBuffer: JavaScript can omit offset and size to bind the rest of the vertex buffer. The facade exposes no whole-size sentinel, so this API requires both. A null buffer still unbinds the slot
// - GPURenderPassEncoder.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUCommandBuffer.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPURenderBundleEncoder.finish: JavaScript omits the empty render-bundle descriptor. This API keeps finish(descriptor) and provides finishDefault() for omission
// - GPURenderBundleEncoder.setBindGroup: this API keeps setBindGroup(index, bindGroup, dynamicOffsets = []) and drops the Uint32Array subrange overload with dynamicOffsetsDataStart/dynamicOffsetsDataLength. Callers lose zero-copy subrange selection
// - GPURenderBundleEncoder.setIndexBuffer: JavaScript can omit offset and size to bind the rest of the index buffer. The facade exposes no whole-size sentinel, so this API requires both, while retaining the IDL indexFormat name
// - GPURenderBundleEncoder.setVertexBuffer: JavaScript can omit offset and size to bind the rest of the vertex buffer. The facade exposes no whole-size sentinel, so this API requires both. A null buffer still unbinds the slot
// - GPURenderBundleEncoder.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPURenderBundle.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUQuerySet.label: the facade exposes no label getter, and subscript R37 rejects an isolated write accessor, so no accessor pair is possible and label(value) stays write-only
// - GPUError.message: GPUValidationError, GPUOutOfMemoryError, and GPUInternalError are flattened into GPUError(type, message). Callers retain a string type but lose subclass constructors and err instanceof GPUValidationError-style checks
// - GPUBufferUsage: subscript has no user-defined namespace, so each WebIDL namespace becomes a class of static readonly constants
// - GPUMapMode: subscript has no user-defined namespace, so each WebIDL namespace becomes a class of static readonly constants
// - GPUTextureUsage: subscript has no user-defined namespace, so each WebIDL namespace becomes a class of static readonly constants
// - GPUShaderStage: subscript has no user-defined namespace, so each WebIDL namespace becomes a class of static readonly constants
// - GPUColorWrite: subscript has no user-defined namespace, so each WebIDL namespace becomes a class of static readonly constants
// - GPUExtent3D: the WebIDL dictionary-or-sequence union is represented by its dictionary branch because subscript cannot express that union
// - GPUOrigin3D: the WebIDL dictionary-or-sequence union is represented by its dictionary branch because subscript cannot express that union
// - GPUColor: GPUColor is a dictionary-or-sequence union. This API keeps the dictionary branch, so JavaScript's [r, g, b, a] sequence spelling is unavailable
// - GPUComputePassTimestampWrites: the facade uses one pass-timestamp aggregate for the structurally identical compute and render IDL dictionaries
// - GPUProgrammableStage: the facade names the shared programmable-stage aggregate SubscriptTypegpuComputeState even though the same public dictionary shape seeds compute, vertex, and fragment state
// - GPURenderPassTimestampWrites: the structurally identical render timestamp dictionary shares GPUPassTimestampWrites with compute because the facade exposes one SubscriptTypegpuPassTimestampWrites aggregate
// - GPUBufferBinding: GPUBufferBinding remains a public IDL descriptor, but the flattened GPUBindingResource facade stores its fields directly in SubscriptTypegpuBindGroupEntry, so there is no standalone boundary aggregate
// - GPUTextureFormat."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUTextureDimension."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUTextureViewDimension."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUTextureAspect."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUAddressMode."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUFilterMode."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUMipmapFilterMode."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUCompareFunction."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUBufferBindingType."binding-not-used": the generated CEnum alias exposes boundary-only string member "binding-not-used" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUBufferBindingType."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 1; the pinned WebIDL enum does not declare it
// - GPUSamplerBindingType."binding-not-used": the generated CEnum alias exposes boundary-only string member "binding-not-used" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUSamplerBindingType."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 1; the pinned WebIDL enum does not declare it
// - GPUTextureSampleType."binding-not-used": the generated CEnum alias exposes boundary-only string member "binding-not-used" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUTextureSampleType."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 1; the pinned WebIDL enum does not declare it
// - GPUStorageTextureAccess."binding-not-used": the generated CEnum alias exposes boundary-only string member "binding-not-used" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUStorageTextureAccess."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 1; the pinned WebIDL enum does not declare it
// - GPUVertexStepMode."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUPrimitiveTopology."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUIndexFormat."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUFrontFace."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUCullMode."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUBlendFactor."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUBlendOperation."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUStencilOperation."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPULoadOp."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUStoreOp."undefined": the generated CEnum alias exposes boundary-only string member "undefined" for facade wire value 0; the pinned WebIDL enum does not declare it
// - GPUDeviceLostReason."callback-cancelled": the generated CEnum alias exposes boundary-only string member "callback-cancelled" for facade wire value 3; the pinned WebIDL enum does not declare it
// - GPUDeviceLostReason."failed-creation": the generated CEnum alias exposes boundary-only string member "failed-creation" for facade wire value 4; the pinned WebIDL enum does not declare it
// - GPUError: F11 materializes the facade-owned type and message fill as an immutable API result. GPUErrorType is a project-defined discriminator rather than a pinned-IDL enum, GPUError gains a public constructor the IDL does not declare, and NoError becomes null rather than a GPUError
// - GPUDeviceLostInfo: F11 materializes the facade-owned reason and message fill as an immutable API result
// - GPUSupportedLimits: the pinned IDL exposes 36 readonly limit attributes while the facade fill carries 32. This API returns those 32 as an immutable result class with a public constructor, preserves all three u64 fields, and excludes the four stage-specific storage-limit attributes the facade does not carry
// - GPUAdapterInfo: the pinned IDL exposes seven readonly adapter-info attributes while the facade fill carries only the four facade-public strings. This API returns those strings as an immutable result class with a public constructor, and does not invent public IDL surface for the facade-only backend type, adapter type, vendor ID, or device ID
// - GPUValidationError: the public GPUError type field preserves validation identity, but JavaScript subclass construction and err instanceof GPUValidationError are unavailable
// - GPUOutOfMemoryError: the public GPUError type field preserves out-of-memory identity, but JavaScript subclass construction and err instanceof GPUOutOfMemoryError are unavailable
// - GPUInternalError: the public GPUError type field preserves internal identity, but JavaScript subclass construction and err instanceof GPUInternalError are unavailable

export type GPUErrorType = "validation" | "out-of-memory" | "internal" | "unknown";

export class GPUError {
  constructor(readonly type: GPUErrorType, readonly message: string) {}
}

function fromSubscriptTypegpuErrorRecord(value: SubscriptTypegpuErrorRecord): GPUError | null {
  switch (value.type) {
    case SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_VALIDATION:
      return new GPUError(
        "validation",
        value.message,
      );
    case SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_OUT_OF_MEMORY:
      return new GPUError(
        "out-of-memory",
        value.message,
      );
    case SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_INTERNAL:
      return new GPUError(
        "internal",
        value.message,
      );
    case SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_UNKNOWN:
      return new GPUError(
        "unknown",
        value.message,
      );
    case SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_NO_ERROR:
      return null;
  }
  print("fromSubscriptTypegpuErrorRecord: unexpected result enum");
  unreachable();
}

export class GPUDeviceLostInfo {
  constructor(readonly reason: GPUDeviceLostReason, readonly message: string) {}
}

function fromSubscriptTypegpuLostRecord(value: SubscriptTypegpuLostRecord): GPUDeviceLostInfo {
  return new GPUDeviceLostInfo(
    value.reason,
    value.message,
  );
}

export class GPUSupportedLimits {
  constructor(readonly maxTextureDimension1D: u32, readonly maxTextureDimension2D: u32, readonly maxTextureDimension3D: u32, readonly maxTextureArrayLayers: u32, readonly maxBindGroups: u32, readonly maxBindGroupsPlusVertexBuffers: u32, readonly maxBindingsPerBindGroup: u32, readonly maxDynamicUniformBuffersPerPipelineLayout: u32, readonly maxDynamicStorageBuffersPerPipelineLayout: u32, readonly maxSampledTexturesPerShaderStage: u32, readonly maxSamplersPerShaderStage: u32, readonly maxStorageBuffersPerShaderStage: u32, readonly maxStorageTexturesPerShaderStage: u32, readonly maxUniformBuffersPerShaderStage: u32, readonly maxUniformBufferBindingSize: u64, readonly maxStorageBufferBindingSize: u64, readonly minUniformBufferOffsetAlignment: u32, readonly minStorageBufferOffsetAlignment: u32, readonly maxVertexBuffers: u32, readonly maxBufferSize: u64, readonly maxVertexAttributes: u32, readonly maxVertexBufferArrayStride: u32, readonly maxInterStageShaderVariables: u32, readonly maxColorAttachments: u32, readonly maxColorAttachmentBytesPerSample: u32, readonly maxComputeWorkgroupStorageSize: u32, readonly maxComputeInvocationsPerWorkgroup: u32, readonly maxComputeWorkgroupSizeX: u32, readonly maxComputeWorkgroupSizeY: u32, readonly maxComputeWorkgroupSizeZ: u32, readonly maxComputeWorkgroupsPerDimension: u32, readonly maxImmediateSize: u32) {}
}

function fromSubscriptTypegpuLimits(value: SubscriptTypegpuLimits): GPUSupportedLimits {
  return new GPUSupportedLimits(
    value.maxTextureDimension1D,
    value.maxTextureDimension2D,
    value.maxTextureDimension3D,
    value.maxTextureArrayLayers,
    value.maxBindGroups,
    value.maxBindGroupsPlusVertexBuffers,
    value.maxBindingsPerBindGroup,
    value.maxDynamicUniformBuffersPerPipelineLayout,
    value.maxDynamicStorageBuffersPerPipelineLayout,
    value.maxSampledTexturesPerShaderStage,
    value.maxSamplersPerShaderStage,
    value.maxStorageBuffersPerShaderStage,
    value.maxStorageTexturesPerShaderStage,
    value.maxUniformBuffersPerShaderStage,
    value.maxUniformBufferBindingSize,
    value.maxStorageBufferBindingSize,
    value.minUniformBufferOffsetAlignment,
    value.minStorageBufferOffsetAlignment,
    value.maxVertexBuffers,
    value.maxBufferSize,
    value.maxVertexAttributes,
    value.maxVertexBufferArrayStride,
    value.maxInterStageShaderVariables,
    value.maxColorAttachments,
    value.maxColorAttachmentBytesPerSample,
    value.maxComputeWorkgroupStorageSize,
    value.maxComputeInvocationsPerWorkgroup,
    value.maxComputeWorkgroupSizeX,
    value.maxComputeWorkgroupSizeY,
    value.maxComputeWorkgroupSizeZ,
    value.maxComputeWorkgroupsPerDimension,
    value.maxImmediateSize,
  );
}

export class GPUAdapterInfo {
  constructor(readonly vendor: string, readonly architecture: string, readonly device: string, readonly description: string) {}
}

function fromSubscriptTypegpuAdapterInfo(value: SubscriptTypegpuAdapterInfo): GPUAdapterInfo {
  return new GPUAdapterInfo(
    value.vendor,
    value.architecture,
    value.device,
    value.description,
  );
}

@Descriptor
export class GPUPipelineConstantEntry {
  key!: string;
  value!: f64;
}

function defaultRequiredLimitU32(value: u32 = 0): u32 {
  return value;
}

function defaultRequiredLimitU64(value: u64 = 0): u64 {
  return value;
}

function toRequiredLimitU32(value: u32): u32 {
  if (value == 0) {
    return 4294967295;
  }
  return value;
}

@Descriptor
export class GPURequiredLimits {
  maxTextureDimension1D?: u32 = 0;
  maxTextureDimension2D?: u32 = 0;
  maxTextureDimension3D?: u32 = 0;
  maxTextureArrayLayers?: u32 = 0;
  maxBindGroups?: u32 = 0;
  maxBindGroupsPlusVertexBuffers?: u32 = 0;
  maxBindingsPerBindGroup?: u32 = 0;
  maxDynamicUniformBuffersPerPipelineLayout?: u32 = 0;
  maxDynamicStorageBuffersPerPipelineLayout?: u32 = 0;
  maxSampledTexturesPerShaderStage?: u32 = 0;
  maxSamplersPerShaderStage?: u32 = 0;
  maxStorageBuffersPerShaderStage?: u32 = 0;
  maxStorageTexturesPerShaderStage?: u32 = 0;
  maxUniformBuffersPerShaderStage?: u32 = 0;
  maxUniformBufferBindingSize?: u64 = 0;
  maxStorageBufferBindingSize?: u64 = 0;
  minUniformBufferOffsetAlignment?: u32 = 0;
  minStorageBufferOffsetAlignment?: u32 = 0;
  maxVertexBuffers?: u32 = 0;
  maxBufferSize?: u64 = 0;
  maxVertexAttributes?: u32 = 0;
  maxVertexBufferArrayStride?: u32 = 0;
  maxInterStageShaderVariables?: u32 = 0;
  maxColorAttachments?: u32 = 0;
  maxColorAttachmentBytesPerSample?: u32 = 0;
  maxComputeWorkgroupStorageSize?: u32 = 0;
  maxComputeInvocationsPerWorkgroup?: u32 = 0;
  maxComputeWorkgroupSizeX?: u32 = 0;
  maxComputeWorkgroupSizeY?: u32 = 0;
  maxComputeWorkgroupSizeZ?: u32 = 0;
  maxComputeWorkgroupsPerDimension?: u32 = 0;
  maxImmediateSize?: u32 = 0;
}

function toSubscriptTypegpuLimits(value: GPURequiredLimits): SubscriptTypegpuLimits {
  return new SubscriptTypegpuLimits(
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxTextureDimension1D)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxTextureDimension2D)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxTextureDimension3D)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxTextureArrayLayers)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxBindGroups)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxBindGroupsPlusVertexBuffers)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxBindingsPerBindGroup)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxDynamicUniformBuffersPerPipelineLayout)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxDynamicStorageBuffersPerPipelineLayout)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxSampledTexturesPerShaderStage)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxSamplersPerShaderStage)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxStorageBuffersPerShaderStage)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxStorageTexturesPerShaderStage)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxUniformBuffersPerShaderStage)),
    defaultRequiredLimitU64(value.maxUniformBufferBindingSize),
    defaultRequiredLimitU64(value.maxStorageBufferBindingSize),
    toRequiredLimitU32(defaultRequiredLimitU32(value.minUniformBufferOffsetAlignment)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.minStorageBufferOffsetAlignment)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxVertexBuffers)),
    defaultRequiredLimitU64(value.maxBufferSize),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxVertexAttributes)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxVertexBufferArrayStride)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxInterStageShaderVariables)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxColorAttachments)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxColorAttachmentBytesPerSample)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxComputeWorkgroupStorageSize)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxComputeInvocationsPerWorkgroup)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxComputeWorkgroupSizeX)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxComputeWorkgroupSizeY)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxComputeWorkgroupSizeZ)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxComputeWorkgroupsPerDimension)),
    toRequiredLimitU32(defaultRequiredLimitU32(value.maxImmediateSize)),
  );
}

function isGPURequiredLimitsEmpty(value: GPURequiredLimits): boolean {
  return defaultRequiredLimitU32(value.maxTextureDimension1D) == 0
    && defaultRequiredLimitU32(value.maxTextureDimension2D) == 0
    && defaultRequiredLimitU32(value.maxTextureDimension3D) == 0
    && defaultRequiredLimitU32(value.maxTextureArrayLayers) == 0
    && defaultRequiredLimitU32(value.maxBindGroups) == 0
    && defaultRequiredLimitU32(value.maxBindGroupsPlusVertexBuffers) == 0
    && defaultRequiredLimitU32(value.maxBindingsPerBindGroup) == 0
    && defaultRequiredLimitU32(value.maxDynamicUniformBuffersPerPipelineLayout) == 0
    && defaultRequiredLimitU32(value.maxDynamicStorageBuffersPerPipelineLayout) == 0
    && defaultRequiredLimitU32(value.maxSampledTexturesPerShaderStage) == 0
    && defaultRequiredLimitU32(value.maxSamplersPerShaderStage) == 0
    && defaultRequiredLimitU32(value.maxStorageBuffersPerShaderStage) == 0
    && defaultRequiredLimitU32(value.maxStorageTexturesPerShaderStage) == 0
    && defaultRequiredLimitU32(value.maxUniformBuffersPerShaderStage) == 0
    && defaultRequiredLimitU64(value.maxUniformBufferBindingSize) == 0
    && defaultRequiredLimitU64(value.maxStorageBufferBindingSize) == 0
    && defaultRequiredLimitU32(value.minUniformBufferOffsetAlignment) == 0
    && defaultRequiredLimitU32(value.minStorageBufferOffsetAlignment) == 0
    && defaultRequiredLimitU32(value.maxVertexBuffers) == 0
    && defaultRequiredLimitU64(value.maxBufferSize) == 0
    && defaultRequiredLimitU32(value.maxVertexAttributes) == 0
    && defaultRequiredLimitU32(value.maxVertexBufferArrayStride) == 0
    && defaultRequiredLimitU32(value.maxInterStageShaderVariables) == 0
    && defaultRequiredLimitU32(value.maxColorAttachments) == 0
    && defaultRequiredLimitU32(value.maxColorAttachmentBytesPerSample) == 0
    && defaultRequiredLimitU32(value.maxComputeWorkgroupStorageSize) == 0
    && defaultRequiredLimitU32(value.maxComputeInvocationsPerWorkgroup) == 0
    && defaultRequiredLimitU32(value.maxComputeWorkgroupSizeX) == 0
    && defaultRequiredLimitU32(value.maxComputeWorkgroupSizeY) == 0
    && defaultRequiredLimitU32(value.maxComputeWorkgroupSizeZ) == 0
    && defaultRequiredLimitU32(value.maxComputeWorkgroupsPerDimension) == 0
    && defaultRequiredLimitU32(value.maxImmediateSize) == 0;
}

@Descriptor
export class GPUBufferDescriptor {
  label?: string = "";
  size!: u64;
  usage!: u64;
  mappedAtCreation?: boolean = false;
}

@Descriptor
export class GPUTextureDescriptor {
  label?: string = "";
  size!: GPUExtent3D;
  mipLevelCount?: u32 = 1;
  sampleCount?: u32 = 1;
  dimension?: GPUTextureDimension = "2d";
  format!: GPUTextureFormat;
  usage!: u64;
  viewFormats?: GPUTextureFormat[] = [];
}

@Descriptor
export class GPUTextureViewDescriptor {
  label?: string = "";
  format?: GPUTextureFormat;
  dimension?: GPUTextureViewDimension;
  usage?: u64 = 0;
  aspect?: GPUTextureAspect = "all";
  baseMipLevel?: u32 = 0;
  mipLevelCount!: u32;
  baseArrayLayer?: u32 = 0;
  arrayLayerCount!: u32;
}

@Descriptor
export class GPUSamplerDescriptor {
  label?: string = "";
  addressModeU?: GPUAddressMode = "clamp-to-edge";
  addressModeV?: GPUAddressMode = "clamp-to-edge";
  addressModeW?: GPUAddressMode = "clamp-to-edge";
  magFilter?: GPUFilterMode = "nearest";
  minFilter?: GPUFilterMode = "nearest";
  mipmapFilter?: GPUMipmapFilterMode = "nearest";
  lodMinClamp?: f32 = 0;
  lodMaxClamp?: f32 = 32;
  compare?: GPUCompareFunction;
  maxAnisotropy?: u16 = 1;
}

@Descriptor
export class GPUExtent3D {
  width!: u32;
  height?: u32 = 1;
  depthOrArrayLayers?: u32 = 1;
}

@Descriptor
export class GPUOrigin3D {
  x?: u32 = 0;
  y?: u32 = 0;
  z?: u32 = 0;
}

@Descriptor
export class GPUTexelCopyTextureInfo {
  texture!: GPUTexture;
  mipLevel?: u32 = 0;
  origin?: GPUOrigin3D = {};
  aspect?: GPUTextureAspect = "all";
}

@Descriptor
export class GPUTexelCopyBufferLayout {
  offset?: u64 = 0;
  bytesPerRow!: u32;
  rowsPerImage!: u32;
}

@Descriptor
export class GPUBufferBindingLayout {
  type?: GPUBufferBindingType = "uniform";
  hasDynamicOffset?: boolean = false;
  minBindingSize?: u64 = 0;
}

@Descriptor
export class GPUSamplerBindingLayout {
  type?: GPUSamplerBindingType = "filtering";
}

@Descriptor
export class GPUTextureBindingLayout {
  sampleType?: GPUTextureSampleType = "float";
  viewDimension?: GPUTextureViewDimension = "2d";
  multisampled?: boolean = false;
}

@Descriptor
export class GPUStorageTextureBindingLayout {
  access?: GPUStorageTextureAccess = "write-only";
  format!: GPUTextureFormat;
  viewDimension?: GPUTextureViewDimension = "2d";
}

@Descriptor
export class GPUBindGroupLayoutEntry {
  binding!: u32;
  visibility!: u64;
  buffer?: GPUBufferBindingLayout | null = null;
  sampler?: GPUSamplerBindingLayout | null = null;
  texture?: GPUTextureBindingLayout | null = null;
  storageTexture?: GPUStorageTextureBindingLayout | null = null;
}

@Descriptor
export class GPUBindGroupLayoutDescriptor {
  label?: string = "";
  entries!: GPUBindGroupLayoutEntry[];
}

@Descriptor
export class GPUBindGroupEntry {
  binding!: u32;
  buffer?: GPUBuffer | null = null;
  offset?: u64 = 0;
  size?: u64 = 0;
  sampler?: GPUSampler | null = null;
  textureView?: GPUTextureView | null = null;
}

@Descriptor
export class GPUBindGroupDescriptor {
  label?: string = "";
  layout!: GPUBindGroupLayout;
  entries!: GPUBindGroupEntry[];
}

@Descriptor
export class GPUBufferBinding {
  buffer!: GPUBuffer;
  offset?: u64 = 0;
  size?: u64 = 0;
}

@Descriptor
export class GPUPipelineLayoutDescriptor {
  label?: string = "";
  bindGroupLayouts!: GPUBindGroupLayout[];
  immediateSize?: u32 = 0;
}

@Descriptor
export class GPUShaderModuleDescriptor {
  label?: string = "";
  code!: string;
}

@Descriptor
export class GPUProgrammableStage {
  module!: GPUShaderModule;
  entryPoint!: string;
  constants?: GPUPipelineConstantEntry[] = [];
}

@Descriptor
export class GPUComputePipelineDescriptor {
  label?: string = "";
  layout?: GPUPipelineLayout | null = null;
  compute!: GPUProgrammableStage;
}

@Descriptor
export class GPUVertexAttribute {
  format!: GPUVertexFormat;
  offset!: u64;
  shaderLocation!: u32;
}

@Descriptor
export class GPUVertexBufferLayout {
  arrayStride!: u64;
  stepMode?: GPUVertexStepMode = "vertex";
  attributes!: GPUVertexAttribute[];
}

@Descriptor
export class GPUVertexState {
  module!: GPUShaderModule;
  entryPoint!: string;
  constants?: GPUPipelineConstantEntry[] = [];
  buffers?: GPUVertexBufferLayout[] = [];
}

@Descriptor
export class GPUPrimitiveState {
  topology?: GPUPrimitiveTopology = "triangle-list";
  stripIndexFormat?: GPUIndexFormat;
  frontFace?: GPUFrontFace = "ccw";
  cullMode?: GPUCullMode = "none";
  unclippedDepth?: boolean = false;
}

@Descriptor
export class GPUStencilFaceState {
  compare?: GPUCompareFunction = "always";
  failOp?: GPUStencilOperation = "keep";
  depthFailOp?: GPUStencilOperation = "keep";
  passOp?: GPUStencilOperation = "keep";
}

@Descriptor
export class GPUDepthStencilState {
  format!: GPUTextureFormat;
  depthWriteEnabled!: boolean;
  depthCompare?: GPUCompareFunction;
  stencilFront?: GPUStencilFaceState = {};
  stencilBack?: GPUStencilFaceState = {};
  stencilReadMask?: u32 = 0xFFFFFFFF;
  stencilWriteMask?: u32 = 0xFFFFFFFF;
  depthBias?: i32 = 0;
  depthBiasSlopeScale?: f32 = 0;
  depthBiasClamp?: f32 = 0;
}

@Descriptor
export class GPUMultisampleState {
  count?: u32 = 1;
  mask?: u32 = 0xFFFFFFFF;
  alphaToCoverageEnabled?: boolean = false;
}

@Descriptor
export class GPUBlendComponent {
  operation?: GPUBlendOperation = "add";
  srcFactor?: GPUBlendFactor = "one";
  dstFactor?: GPUBlendFactor = "zero";
}

@Descriptor
export class GPUBlendState {
  color!: GPUBlendComponent;
  alpha!: GPUBlendComponent;
}

@Descriptor
export class GPUColorTargetState {
  format!: GPUTextureFormat;
  blend?: GPUBlendState | null = null;
  writeMask?: u64 = 0xF;
}

@Descriptor
export class GPUFragmentState {
  module!: GPUShaderModule;
  entryPoint!: string;
  constants?: GPUPipelineConstantEntry[] = [];
  targets!: GPUColorTargetState[];
}

@Descriptor
export class GPURenderPipelineDescriptor {
  label?: string = "";
  layout?: GPUPipelineLayout | null = null;
  vertex!: GPUVertexState;
  primitive?: GPUPrimitiveState = {};
  depthStencil?: GPUDepthStencilState | null = null;
  multisample?: GPUMultisampleState = {};
  fragment?: GPUFragmentState | null = null;
}

@Descriptor
export class GPUCommandEncoderDescriptor {
  label?: string = "";
}

@Descriptor
export class GPURenderBundleEncoderDescriptor {
  label?: string = "";
  colorFormats!: GPUTextureFormat[];
  depthStencilFormat?: GPUTextureFormat;
  sampleCount?: u32 = 1;
  depthReadOnly?: boolean = false;
  stencilReadOnly?: boolean = false;
}

@Descriptor
export class GPUQuerySetDescriptor {
  label?: string = "";
  type!: GPUQueryType;
  count!: u32;
}

@Descriptor
export class GPUCommandBufferDescriptor {
  label?: string = "";
}

@Descriptor
export class GPUPassTimestampWrites {
  querySet!: GPUQuerySet;
  beginningOfPassWriteIndex?: u32 = 4294967295;
  endOfPassWriteIndex?: u32 = 4294967295;
}

@Descriptor
export class GPUComputePassDescriptor {
  label?: string = "";
  timestampWrites?: GPUPassTimestampWrites | null = null;
}

@Descriptor
export class GPUColor {
  r!: f64;
  g!: f64;
  b!: f64;
  a!: f64;
}

@Descriptor
export class GPURenderPassColorAttachment {
  view!: GPUTextureView;
  depthSlice?: u32 = 4294967295;
  resolveTarget?: GPUTextureView | null = null;
  clearValue?: GPUColor = { r: 0, g: 0, b: 0, a: 0 };
  loadOp!: GPULoadOp;
  storeOp!: GPUStoreOp;
}

@Descriptor
export class GPURenderPassDepthStencilAttachment {
  view!: GPUTextureView;
  depthClearValue!: f32;
  depthLoadOp?: GPULoadOp;
  depthStoreOp?: GPUStoreOp;
  depthReadOnly?: boolean = false;
  stencilClearValue?: u32 = 0;
  stencilLoadOp?: GPULoadOp;
  stencilStoreOp?: GPUStoreOp;
  stencilReadOnly?: boolean = false;
}

@Descriptor
export class GPURenderPassDescriptor {
  label?: string = "";
  colorAttachments!: GPURenderPassColorAttachment[];
  depthStencilAttachment?: GPURenderPassDepthStencilAttachment | null = null;
  occlusionQuerySet?: GPUQuerySet | null = null;
  timestampWrites?: GPUPassTimestampWrites | null = null;
}

@Descriptor
export class GPUTexelCopyBufferInfo {
  offset?: u64 = 0;
  bytesPerRow!: u32;
  rowsPerImage!: u32;
  buffer!: GPUBuffer;
}

@Descriptor
export class GPURenderBundleDescriptor {
  label?: string = "";
}

@Descriptor
export class GPUQueueDescriptor {
  label?: string = "";
}

@Descriptor
export class GPUDeviceDescriptor {
  label?: string = "";
  requiredFeatures?: GPUFeatureName[] = [];
  requiredLimits?: GPURequiredLimits = {};
  defaultQueue?: GPUQueueDescriptor = {};
}

function toOptionalSubscriptTypegpuBufferBindingLayout(value: GPUBufferBindingLayout | null): SubscriptTypegpuBufferBindingLayout {
  if (value == null) {
    return new SubscriptTypegpuBufferBindingLayout("binding-not-used", false, 0);
  }
  return toSubscriptTypegpuBufferBindingLayout(value);
}

function toOptionalSubscriptTypegpuSamplerBindingLayout(value: GPUSamplerBindingLayout | null): SubscriptTypegpuSamplerBindingLayout {
  if (value == null) {
    return new SubscriptTypegpuSamplerBindingLayout("binding-not-used");
  }
  return toSubscriptTypegpuSamplerBindingLayout(value);
}

function toOptionalSubscriptTypegpuTextureBindingLayout(value: GPUTextureBindingLayout | null): SubscriptTypegpuTextureBindingLayout {
  if (value == null) {
    return new SubscriptTypegpuTextureBindingLayout("binding-not-used", "undefined", false);
  }
  return toSubscriptTypegpuTextureBindingLayout(value);
}

function toOptionalSubscriptTypegpuStorageTextureBindingLayout(value: GPUStorageTextureBindingLayout | null): SubscriptTypegpuStorageTextureBindingLayout {
  if (value == null) {
    return new SubscriptTypegpuStorageTextureBindingLayout("binding-not-used", "undefined", "undefined");
  }
  return toSubscriptTypegpuStorageTextureBindingLayout(value);
}

function toSubscriptTypegpuBindGroupLayoutEntryArray(values: GPUBindGroupLayoutEntry[]): SubscriptTypegpuBindGroupLayoutEntry[] {
  const lowered: SubscriptTypegpuBindGroupLayoutEntry[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(toSubscriptTypegpuBindGroupLayoutEntry(values[index]));
    index += 1;
  }
  return lowered;
}

function toNullableSubscriptTypegpuBuffer(value: GPUBuffer | null): SubscriptTypegpuBuffer | null {
  if (value == null) {
    return null;
  }
  return value.buffer;
}

function toNullableSubscriptTypegpuSampler(value: GPUSampler | null): SubscriptTypegpuSampler | null {
  if (value == null) {
    return null;
  }
  return value.sampler;
}

function toNullableSubscriptTypegpuTextureView(value: GPUTextureView | null): SubscriptTypegpuTextureView | null {
  if (value == null) {
    return null;
  }
  return value.textureView;
}

function toSubscriptTypegpuBindGroupEntryArray(values: GPUBindGroupEntry[]): SubscriptTypegpuBindGroupEntry[] {
  const lowered: SubscriptTypegpuBindGroupEntry[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(toSubscriptTypegpuBindGroupEntry(values[index]));
    index += 1;
  }
  return lowered;
}

function toSubscriptTypegpuBindGroupLayoutArray(values: GPUBindGroupLayout[]): SubscriptTypegpuBindGroupLayout[] {
  const lowered: SubscriptTypegpuBindGroupLayout[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(values[index].bindGroupLayout);
    index += 1;
  }
  return lowered;
}

function toSubscriptTypegpuConstantEntry(value: GPUPipelineConstantEntry): SubscriptTypegpuConstantEntry {
  return new SubscriptTypegpuConstantEntry(value.key, value.value);
}

function toSubscriptTypegpuConstantEntryArray(values: GPUPipelineConstantEntry[]): SubscriptTypegpuConstantEntry[] {
  const lowered: SubscriptTypegpuConstantEntry[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(toSubscriptTypegpuConstantEntry(values[index]));
    index += 1;
  }
  return lowered;
}

function toNullableSubscriptTypegpuPipelineLayout(value: GPUPipelineLayout | null): SubscriptTypegpuPipelineLayout | null {
  if (value == null) {
    return null;
  }
  return value.pipelineLayout;
}

function toSubscriptTypegpuVertexAttributeArray(values: GPUVertexAttribute[]): SubscriptTypegpuVertexAttribute[] {
  const lowered: SubscriptTypegpuVertexAttribute[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(toSubscriptTypegpuVertexAttribute(values[index]));
    index += 1;
  }
  return lowered;
}

function toSubscriptTypegpuVertexBufferLayoutArray(values: GPUVertexBufferLayout[]): SubscriptTypegpuVertexBufferLayout[] {
  const lowered: SubscriptTypegpuVertexBufferLayout[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(toSubscriptTypegpuVertexBufferLayout(values[index]));
    index += 1;
  }
  return lowered;
}

function toSubscriptTypegpuOptionalBool(value: boolean): SubscriptTypegpuOptionalBool {
  if (value) {
    return SubscriptTypegpuOptionalBool.SUBSCRIPT_TYPEGPU_OPTIONAL_BOOL_TRUE;
  }
  return SubscriptTypegpuOptionalBool.SUBSCRIPT_TYPEGPU_OPTIONAL_BOOL_FALSE;
}

function toSubscriptTypegpuColorTargetStateArray(values: GPUColorTargetState[]): SubscriptTypegpuColorTargetState[] {
  const lowered: SubscriptTypegpuColorTargetState[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(toSubscriptTypegpuColorTargetState(values[index]));
    index += 1;
  }
  return lowered;
}

function toSubscriptTypegpuRenderPassColorAttachmentArray(values: GPURenderPassColorAttachment[]): SubscriptTypegpuRenderPassColorAttachment[] {
  const lowered: SubscriptTypegpuRenderPassColorAttachment[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(toSubscriptTypegpuRenderPassColorAttachment(values[index]));
    index += 1;
  }
  return lowered;
}

function toNullableSubscriptTypegpuQuerySet(value: GPUQuerySet | null): SubscriptTypegpuQuerySet | null {
  if (value == null) {
    return null;
  }
  return value.querySet;
}

function toSubscriptTypegpuCommandBufferArray(values: GPUCommandBuffer[]): SubscriptTypegpuCommandBuffer[] {
  const lowered: SubscriptTypegpuCommandBuffer[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(values[index].commandBuffer);
    index += 1;
  }
  return lowered;
}

function toNullableSubscriptTypegpuBindGroup(value: GPUBindGroup | null): SubscriptTypegpuBindGroup | null {
  if (value == null) {
    return null;
  }
  return value.bindGroup;
}

function toSubscriptTypegpuRenderBundleArray(values: GPURenderBundle[]): SubscriptTypegpuRenderBundle[] {
  const lowered: SubscriptTypegpuRenderBundle[] = [];
  let index: i32 = 0;
  while (index < values.length) {
    lowered.push(values[index].renderBundle);
    index += 1;
  }
  return lowered;
}

function toSubscriptTypegpuBufferDescriptor(value: GPUBufferDescriptor): SubscriptTypegpuBufferDescriptor {
  return new SubscriptTypegpuBufferDescriptor(
    defaultLabel(value.label),
    value.usage,
    value.size,
    defaultMappedAtCreation(value.mappedAtCreation),
  );
}

function toSubscriptTypegpuTextureDescriptor(value: GPUTextureDescriptor): SubscriptTypegpuTextureDescriptor {
  return new SubscriptTypegpuTextureDescriptor(
    defaultLabel(value.label),
    value.usage,
    defaultDimension(value.dimension),
    toSubscriptTypegpuExtent3D(value.size),
    value.format,
    defaultMipLevelCount(value.mipLevelCount),
    defaultSampleCount(value.sampleCount),
    defaultViewFormats(value.viewFormats),
  );
}

function resolveGPUTextureFormatForGPUTextureViewDescriptorFormat(value: GPUTextureViewDescriptor): GPUTextureFormat {
  if (value.format != undefined) {
    return value.format;
  }
  return "undefined";
}

function resolveGPUTextureViewDimensionForGPUTextureViewDescriptorDimension(value: GPUTextureViewDescriptor): GPUTextureViewDimension {
  if (value.dimension != undefined) {
    return value.dimension;
  }
  return "undefined";
}

function toSubscriptTypegpuTextureViewDescriptor(value: GPUTextureViewDescriptor): SubscriptTypegpuTextureViewDescriptor {
  return new SubscriptTypegpuTextureViewDescriptor(
    defaultLabel(value.label),
    resolveGPUTextureFormatForGPUTextureViewDescriptorFormat(value),
    resolveGPUTextureViewDimensionForGPUTextureViewDescriptorDimension(value),
    defaultBaseMipLevel(value.baseMipLevel),
    value.mipLevelCount,
    defaultBaseArrayLayer(value.baseArrayLayer),
    value.arrayLayerCount,
    defaultAspect(value.aspect),
    defaultUsage(value.usage),
  );
}

function resolveGPUCompareFunctionForGPUSamplerDescriptorCompare(value: GPUSamplerDescriptor): GPUCompareFunction {
  if (value.compare != undefined) {
    return value.compare;
  }
  return "undefined";
}

function toSubscriptTypegpuSamplerDescriptor(value: GPUSamplerDescriptor): SubscriptTypegpuSamplerDescriptor {
  return new SubscriptTypegpuSamplerDescriptor(
    defaultLabel(value.label),
    defaultAddressModeU(value.addressModeU),
    defaultAddressModeV(value.addressModeV),
    defaultAddressModeW(value.addressModeW),
    defaultMagFilter(value.magFilter),
    defaultMinFilter(value.minFilter),
    defaultMipmapFilter(value.mipmapFilter),
    defaultLodMinClamp(value.lodMinClamp),
    defaultLodMaxClamp(value.lodMaxClamp),
    resolveGPUCompareFunctionForGPUSamplerDescriptorCompare(value),
    defaultMaxAnisotropy(value.maxAnisotropy),
  );
}

function toSubscriptTypegpuExtent3D(value: GPUExtent3D): SubscriptTypegpuExtent3D {
  return new SubscriptTypegpuExtent3D(
    value.width,
    defaultHeight(value.height),
    defaultDepthOrArrayLayers(value.depthOrArrayLayers),
  );
}

function toSubscriptTypegpuOrigin3D(value: GPUOrigin3D): SubscriptTypegpuOrigin3D {
  return new SubscriptTypegpuOrigin3D(
    defaultX(value.x),
    defaultY(value.y),
    defaultZ(value.z),
  );
}

function toSubscriptTypegpuTexelCopyTextureInfo(value: GPUTexelCopyTextureInfo): SubscriptTypegpuTexelCopyTextureInfo {
  return new SubscriptTypegpuTexelCopyTextureInfo(
    value.texture.texture,
    defaultMipLevel(value.mipLevel),
    toSubscriptTypegpuOrigin3D(defaultOrigin(value.origin)),
    defaultAspect(value.aspect),
  );
}

function toSubscriptTypegpuTexelCopyBufferLayout(value: GPUTexelCopyBufferLayout): SubscriptTypegpuTexelCopyBufferLayout {
  return new SubscriptTypegpuTexelCopyBufferLayout(
    defaultOffset(value.offset),
    value.bytesPerRow,
    value.rowsPerImage,
  );
}

function toSubscriptTypegpuBufferBindingLayout(value: GPUBufferBindingLayout): SubscriptTypegpuBufferBindingLayout {
  return new SubscriptTypegpuBufferBindingLayout(
    defaultType(value.type),
    defaultHasDynamicOffset(value.hasDynamicOffset),
    defaultMinBindingSize(value.minBindingSize),
  );
}

function toSubscriptTypegpuSamplerBindingLayout(value: GPUSamplerBindingLayout): SubscriptTypegpuSamplerBindingLayout {
  return new SubscriptTypegpuSamplerBindingLayout(
    defaultSamplerBindingType(value.type),
  );
}

function toSubscriptTypegpuTextureBindingLayout(value: GPUTextureBindingLayout): SubscriptTypegpuTextureBindingLayout {
  return new SubscriptTypegpuTextureBindingLayout(
    defaultSampleType(value.sampleType),
    defaultViewDimension(value.viewDimension),
    defaultMultisampled(value.multisampled),
  );
}

function toSubscriptTypegpuStorageTextureBindingLayout(value: GPUStorageTextureBindingLayout): SubscriptTypegpuStorageTextureBindingLayout {
  return new SubscriptTypegpuStorageTextureBindingLayout(
    defaultAccess(value.access),
    value.format,
    defaultViewDimension(value.viewDimension),
  );
}

function toSubscriptTypegpuBindGroupLayoutEntry(value: GPUBindGroupLayoutEntry): SubscriptTypegpuBindGroupLayoutEntry {
  return new SubscriptTypegpuBindGroupLayoutEntry(
    value.binding,
    value.visibility,
    0,
    toOptionalSubscriptTypegpuBufferBindingLayout(defaultBuffer(value.buffer)),
    toOptionalSubscriptTypegpuSamplerBindingLayout(defaultSampler(value.sampler)),
    toOptionalSubscriptTypegpuTextureBindingLayout(defaultTexture(value.texture)),
    toOptionalSubscriptTypegpuStorageTextureBindingLayout(defaultStorageTexture(value.storageTexture)),
  );
}

function toSubscriptTypegpuBindGroupLayoutDescriptor(value: GPUBindGroupLayoutDescriptor): SubscriptTypegpuBindGroupLayoutDescriptor {
  return new SubscriptTypegpuBindGroupLayoutDescriptor(
    defaultLabel(value.label),
    toSubscriptTypegpuBindGroupLayoutEntryArray(value.entries),
  );
}

function toSubscriptTypegpuBindGroupEntry(value: GPUBindGroupEntry): SubscriptTypegpuBindGroupEntry {
  return new SubscriptTypegpuBindGroupEntry(
    value.binding,
    toNullableSubscriptTypegpuBuffer(defaultBindGroupResourceBuffer(value.buffer)),
    defaultOffset(value.offset),
    defaultSize(value.size),
    toNullableSubscriptTypegpuSampler(defaultBindGroupResourceSampler(value.sampler)),
    toNullableSubscriptTypegpuTextureView(defaultTextureView(value.textureView)),
  );
}

function toSubscriptTypegpuBindGroupDescriptor(value: GPUBindGroupDescriptor): SubscriptTypegpuBindGroupDescriptor {
  return new SubscriptTypegpuBindGroupDescriptor(
    defaultLabel(value.label),
    value.layout.bindGroupLayout,
    toSubscriptTypegpuBindGroupEntryArray(value.entries),
  );
}

function toSubscriptTypegpuPipelineLayoutDescriptor(value: GPUPipelineLayoutDescriptor): SubscriptTypegpuPipelineLayoutDescriptor {
  return new SubscriptTypegpuPipelineLayoutDescriptor(
    defaultLabel(value.label),
    toSubscriptTypegpuBindGroupLayoutArray(value.bindGroupLayouts),
    defaultImmediateSize(value.immediateSize),
  );
}

function toSubscriptTypegpuShaderModuleDescriptor(value: GPUShaderModuleDescriptor): SubscriptTypegpuShaderModuleDescriptor {
  return new SubscriptTypegpuShaderModuleDescriptor(
    defaultLabel(value.label),
    value.code,
  );
}

function toSubscriptTypegpuComputeState(value: GPUProgrammableStage): SubscriptTypegpuComputeState {
  return new SubscriptTypegpuComputeState(
    value.module.shaderModule,
    value.entryPoint,
    toSubscriptTypegpuConstantEntryArray(defaultConstants(value.constants)),
  );
}

function toSubscriptTypegpuComputePipelineDescriptor(value: GPUComputePipelineDescriptor): SubscriptTypegpuComputePipelineDescriptor {
  return new SubscriptTypegpuComputePipelineDescriptor(
    defaultLabel(value.label),
    toNullableSubscriptTypegpuPipelineLayout(defaultLayout(value.layout)),
    toSubscriptTypegpuComputeState(value.compute),
  );
}

function toSubscriptTypegpuVertexAttribute(value: GPUVertexAttribute): SubscriptTypegpuVertexAttribute {
  return new SubscriptTypegpuVertexAttribute(
    value.format,
    value.offset,
    value.shaderLocation,
  );
}

function toSubscriptTypegpuVertexBufferLayout(value: GPUVertexBufferLayout): SubscriptTypegpuVertexBufferLayout {
  return new SubscriptTypegpuVertexBufferLayout(
    defaultStepMode(value.stepMode),
    value.arrayStride,
    toSubscriptTypegpuVertexAttributeArray(value.attributes),
  );
}

function toSubscriptTypegpuVertexState(value: GPUVertexState): SubscriptTypegpuVertexState {
  return new SubscriptTypegpuVertexState(
    value.module.shaderModule,
    value.entryPoint,
    toSubscriptTypegpuConstantEntryArray(defaultConstants(value.constants)),
    toSubscriptTypegpuVertexBufferLayoutArray(defaultBuffers(value.buffers)),
  );
}

function resolveGPUIndexFormatForGPUPrimitiveStateStripIndexFormat(value: GPUPrimitiveState): GPUIndexFormat {
  if (value.stripIndexFormat != undefined) {
    return value.stripIndexFormat;
  }
  return "undefined";
}

function toSubscriptTypegpuPrimitiveState(value: GPUPrimitiveState): SubscriptTypegpuPrimitiveState {
  return new SubscriptTypegpuPrimitiveState(
    defaultTopology(value.topology),
    resolveGPUIndexFormatForGPUPrimitiveStateStripIndexFormat(value),
    defaultFrontFace(value.frontFace),
    defaultCullMode(value.cullMode),
    defaultUnclippedDepth(value.unclippedDepth),
  );
}

function toSubscriptTypegpuStencilFaceState(value: GPUStencilFaceState): SubscriptTypegpuStencilFaceState {
  return new SubscriptTypegpuStencilFaceState(
    defaultCompare(value.compare),
    defaultFailOp(value.failOp),
    defaultDepthFailOp(value.depthFailOp),
    defaultPassOp(value.passOp),
  );
}

function resolveGPUCompareFunctionForGPUDepthStencilStateDepthCompare(value: GPUDepthStencilState): GPUCompareFunction {
  if (value.depthCompare != undefined) {
    return value.depthCompare;
  }
  return "undefined";
}

function toSubscriptTypegpuDepthStencilState(value: GPUDepthStencilState): SubscriptTypegpuDepthStencilState {
  return new SubscriptTypegpuDepthStencilState(
    value.format,
    toSubscriptTypegpuOptionalBool(value.depthWriteEnabled),
    resolveGPUCompareFunctionForGPUDepthStencilStateDepthCompare(value),
    toSubscriptTypegpuStencilFaceState(defaultStencilFront(value.stencilFront)),
    toSubscriptTypegpuStencilFaceState(defaultStencilBack(value.stencilBack)),
    defaultStencilReadMask(value.stencilReadMask),
    defaultStencilWriteMask(value.stencilWriteMask),
    defaultDepthBias(value.depthBias),
    defaultDepthBiasSlopeScale(value.depthBiasSlopeScale),
    defaultDepthBiasClamp(value.depthBiasClamp),
  );
}

function toSubscriptTypegpuMultisampleState(value: GPUMultisampleState): SubscriptTypegpuMultisampleState {
  return new SubscriptTypegpuMultisampleState(
    defaultCount(value.count),
    defaultMask(value.mask),
    defaultAlphaToCoverageEnabled(value.alphaToCoverageEnabled),
  );
}

function toSubscriptTypegpuBlendComponent(value: GPUBlendComponent): SubscriptTypegpuBlendComponent {
  return new SubscriptTypegpuBlendComponent(
    defaultOperation(value.operation),
    defaultSrcFactor(value.srcFactor),
    defaultDstFactor(value.dstFactor),
  );
}

function toSubscriptTypegpuBlendState(value: GPUBlendState): SubscriptTypegpuBlendState {
  return new SubscriptTypegpuBlendState(
    toSubscriptTypegpuBlendComponent(value.color),
    toSubscriptTypegpuBlendComponent(value.alpha),
  );
}

function toSubscriptTypegpuColorTargetState(value: GPUColorTargetState): SubscriptTypegpuColorTargetState {
  const nullableBlend: GPUBlendState | null = defaultBlend(value.blend);
  return new SubscriptTypegpuColorTargetState(
    value.format,
    nullableBlend != null ? toSubscriptTypegpuBlendState(nullableBlend) : null,
    defaultWriteMask(value.writeMask),
  );
}

function toSubscriptTypegpuFragmentState(value: GPUFragmentState): SubscriptTypegpuFragmentState {
  return new SubscriptTypegpuFragmentState(
    value.module.shaderModule,
    value.entryPoint,
    toSubscriptTypegpuConstantEntryArray(defaultConstants(value.constants)),
    toSubscriptTypegpuColorTargetStateArray(value.targets),
  );
}

function toSubscriptTypegpuRenderPipelineDescriptor(value: GPURenderPipelineDescriptor): SubscriptTypegpuRenderPipelineDescriptor {
  const nullableDepthStencil: GPUDepthStencilState | null = defaultDepthStencil(value.depthStencil);
  const nullableFragment: GPUFragmentState | null = defaultFragment(value.fragment);
  return new SubscriptTypegpuRenderPipelineDescriptor(
    defaultLabel(value.label),
    toNullableSubscriptTypegpuPipelineLayout(defaultLayout(value.layout)),
    toSubscriptTypegpuVertexState(value.vertex),
    toSubscriptTypegpuPrimitiveState(defaultPrimitive(value.primitive)),
    nullableDepthStencil != null ? toSubscriptTypegpuDepthStencilState(nullableDepthStencil) : null,
    toSubscriptTypegpuMultisampleState(defaultMultisample(value.multisample)),
    nullableFragment != null ? toSubscriptTypegpuFragmentState(nullableFragment) : null,
  );
}

function toSubscriptTypegpuCommandEncoderDescriptor(value: GPUCommandEncoderDescriptor): SubscriptTypegpuCommandEncoderDescriptor {
  return new SubscriptTypegpuCommandEncoderDescriptor(
    defaultLabel(value.label),
  );
}

function resolveGPUTextureFormatForGPURenderBundleEncoderDescriptorDepthStencilFormat(value: GPURenderBundleEncoderDescriptor): GPUTextureFormat {
  if (value.depthStencilFormat != undefined) {
    return value.depthStencilFormat;
  }
  return "undefined";
}

function toSubscriptTypegpuRenderBundleEncoderDescriptor(value: GPURenderBundleEncoderDescriptor): SubscriptTypegpuRenderBundleEncoderDescriptor {
  return new SubscriptTypegpuRenderBundleEncoderDescriptor(
    defaultLabel(value.label),
    value.colorFormats,
    resolveGPUTextureFormatForGPURenderBundleEncoderDescriptorDepthStencilFormat(value),
    defaultSampleCount(value.sampleCount),
    defaultDepthReadOnly(value.depthReadOnly),
    defaultStencilReadOnly(value.stencilReadOnly),
  );
}

function toSubscriptTypegpuQuerySetDescriptor(value: GPUQuerySetDescriptor): SubscriptTypegpuQuerySetDescriptor {
  return new SubscriptTypegpuQuerySetDescriptor(
    defaultLabel(value.label),
    value.type,
    value.count,
  );
}

function toSubscriptTypegpuCommandBufferDescriptor(value: GPUCommandBufferDescriptor): SubscriptTypegpuCommandBufferDescriptor {
  return new SubscriptTypegpuCommandBufferDescriptor(
    defaultLabel(value.label),
  );
}

function toSubscriptTypegpuPassTimestampWrites(value: GPUPassTimestampWrites): SubscriptTypegpuPassTimestampWrites {
  return new SubscriptTypegpuPassTimestampWrites(
    value.querySet.querySet,
    defaultBeginningOfPassWriteIndex(value.beginningOfPassWriteIndex),
    defaultEndOfPassWriteIndex(value.endOfPassWriteIndex),
  );
}

function toSubscriptTypegpuComputePassDescriptor(value: GPUComputePassDescriptor): SubscriptTypegpuComputePassDescriptor {
  const nullableTimestampWrites: GPUPassTimestampWrites | null = defaultTimestampWrites(value.timestampWrites);
  return new SubscriptTypegpuComputePassDescriptor(
    defaultLabel(value.label),
    nullableTimestampWrites != null ? toSubscriptTypegpuPassTimestampWrites(nullableTimestampWrites) : null,
  );
}

function toSubscriptTypegpuColor(value: GPUColor): SubscriptTypegpuColor {
  return new SubscriptTypegpuColor(
    value.r,
    value.g,
    value.b,
    value.a,
  );
}

function toSubscriptTypegpuRenderPassColorAttachment(value: GPURenderPassColorAttachment): SubscriptTypegpuRenderPassColorAttachment {
  return new SubscriptTypegpuRenderPassColorAttachment(
    value.view.textureView,
    defaultDepthSlice(value.depthSlice),
    toNullableSubscriptTypegpuTextureView(defaultResolveTarget(value.resolveTarget)),
    value.loadOp,
    value.storeOp,
    toSubscriptTypegpuColor(defaultClearValue(value.clearValue)),
  );
}

function resolveGPULoadOpForGPURenderPassDepthStencilAttachmentDepthLoadOp(value: GPURenderPassDepthStencilAttachment): GPULoadOp {
  if (value.depthLoadOp != undefined) {
    return value.depthLoadOp;
  }
  return "undefined";
}

function resolveGPUStoreOpForGPURenderPassDepthStencilAttachmentDepthStoreOp(value: GPURenderPassDepthStencilAttachment): GPUStoreOp {
  if (value.depthStoreOp != undefined) {
    return value.depthStoreOp;
  }
  return "undefined";
}

function resolveGPULoadOpForGPURenderPassDepthStencilAttachmentStencilLoadOp(value: GPURenderPassDepthStencilAttachment): GPULoadOp {
  if (value.stencilLoadOp != undefined) {
    return value.stencilLoadOp;
  }
  return "undefined";
}

function resolveGPUStoreOpForGPURenderPassDepthStencilAttachmentStencilStoreOp(value: GPURenderPassDepthStencilAttachment): GPUStoreOp {
  if (value.stencilStoreOp != undefined) {
    return value.stencilStoreOp;
  }
  return "undefined";
}

function toSubscriptTypegpuRenderPassDepthStencilAttachment(value: GPURenderPassDepthStencilAttachment): SubscriptTypegpuRenderPassDepthStencilAttachment {
  return new SubscriptTypegpuRenderPassDepthStencilAttachment(
    value.view.textureView,
    resolveGPULoadOpForGPURenderPassDepthStencilAttachmentDepthLoadOp(value),
    resolveGPUStoreOpForGPURenderPassDepthStencilAttachmentDepthStoreOp(value),
    value.depthClearValue,
    defaultDepthReadOnly(value.depthReadOnly),
    resolveGPULoadOpForGPURenderPassDepthStencilAttachmentStencilLoadOp(value),
    resolveGPUStoreOpForGPURenderPassDepthStencilAttachmentStencilStoreOp(value),
    defaultStencilClearValue(value.stencilClearValue),
    defaultStencilReadOnly(value.stencilReadOnly),
  );
}

function toSubscriptTypegpuRenderPassDescriptor(value: GPURenderPassDescriptor): SubscriptTypegpuRenderPassDescriptor {
  const nullableDepthStencilAttachment: GPURenderPassDepthStencilAttachment | null = defaultDepthStencilAttachment(value.depthStencilAttachment);
  const nullableTimestampWrites: GPUPassTimestampWrites | null = defaultTimestampWrites(value.timestampWrites);
  return new SubscriptTypegpuRenderPassDescriptor(
    defaultLabel(value.label),
    toSubscriptTypegpuRenderPassColorAttachmentArray(value.colorAttachments),
    nullableDepthStencilAttachment != null ? toSubscriptTypegpuRenderPassDepthStencilAttachment(nullableDepthStencilAttachment) : null,
    toNullableSubscriptTypegpuQuerySet(defaultOcclusionQuerySet(value.occlusionQuerySet)),
    nullableTimestampWrites != null ? toSubscriptTypegpuPassTimestampWrites(nullableTimestampWrites) : null,
  );
}

function toSubscriptTypegpuTexelCopyBufferInfo(value: GPUTexelCopyBufferInfo): SubscriptTypegpuTexelCopyBufferInfo {
  return new SubscriptTypegpuTexelCopyBufferInfo(
    new SubscriptTypegpuTexelCopyBufferLayout(
      defaultOffset(value.offset),
      value.bytesPerRow,
      value.rowsPerImage,
    ),
    value.buffer.buffer,
  );
}

function toSubscriptTypegpuRenderBundleDescriptor(value: GPURenderBundleDescriptor): SubscriptTypegpuRenderBundleDescriptor {
  return new SubscriptTypegpuRenderBundleDescriptor(
    defaultLabel(value.label),
  );
}

function toSubscriptTypegpuQueueDescriptor(value: GPUQueueDescriptor): SubscriptTypegpuQueueDescriptor {
  return new SubscriptTypegpuQueueDescriptor(
    defaultLabel(value.label),
  );
}

function toSubscriptTypegpuDeviceDescriptor(value: GPUDeviceDescriptor): SubscriptTypegpuDeviceDescriptor {
  const nullableRequiredLimits: GPURequiredLimits = defaultRequiredLimits(value.requiredLimits);
  return new SubscriptTypegpuDeviceDescriptor(
    defaultLabel(value.label),
    defaultRequiredFeatures(value.requiredFeatures),
    isGPURequiredLimitsEmpty(nullableRequiredLimits) ? null : toSubscriptTypegpuLimits(nullableRequiredLimits),
    toSubscriptTypegpuQueueDescriptor(defaultDefaultQueue(value.defaultQueue)),
  );
}

export class GPUBufferUsage {
  static readonly MAP_READ: u64 = 0x0001;
  static readonly MAP_WRITE: u64 = 0x0002;
  static readonly COPY_SRC: u64 = 0x0004;
  static readonly COPY_DST: u64 = 0x0008;
  static readonly INDEX: u64 = 0x0010;
  static readonly VERTEX: u64 = 0x0020;
  static readonly UNIFORM: u64 = 0x0040;
  static readonly STORAGE: u64 = 0x0080;
  static readonly INDIRECT: u64 = 0x0100;
  static readonly QUERY_RESOLVE: u64 = 0x0200;
}

export class GPUMapMode {
  static readonly READ: u64 = 0x0001;
  static readonly WRITE: u64 = 0x0002;
}

export class GPUTextureUsage {
  static readonly COPY_SRC: u64 = 0x0001;
  static readonly COPY_DST: u64 = 0x0002;
  static readonly TEXTURE_BINDING: u64 = 0x0004;
  static readonly STORAGE_BINDING: u64 = 0x0008;
  static readonly RENDER_ATTACHMENT: u64 = 0x0010;
  static readonly TRANSIENT_ATTACHMENT: u64 = 0x0020;
}

export class GPUShaderStage {
  static readonly VERTEX: u64 = 0x0001;
  static readonly FRAGMENT: u64 = 0x0002;
  static readonly COMPUTE: u64 = 0x0004;
}

export class GPUColorWrite {
  static readonly RED: u64 = 0x0001;
  static readonly GREEN: u64 = 0x0002;
  static readonly BLUE: u64 = 0x0004;
  static readonly ALPHA: u64 = 0x0008;
  static readonly ALL: u64 = 0x000F;
}

// TypeScript reads Q33 optional fields as `T | undefined`, while subscript
// applies descriptor defaults before reads; default parameters bridge both.
function defaultLabel(value: string = ""): string {
  return value;
}

function defaultMappedAtCreation(value: boolean = false): boolean {
  return value;
}

function defaultMipLevelCount(value: u32 = 1): u32 {
  return value;
}

function defaultSampleCount(value: u32 = 1): u32 {
  return value;
}

function defaultDimension(value: GPUTextureDimension = "2d"): GPUTextureDimension {
  return value;
}

function defaultViewFormats(value: GPUTextureFormat[] = []): GPUTextureFormat[] {
  return value;
}

function defaultUsage(value: u64 = 0): u64 {
  return value;
}

function defaultAspect(value: GPUTextureAspect = "all"): GPUTextureAspect {
  return value;
}

function defaultBaseMipLevel(value: u32 = 0): u32 {
  return value;
}

function defaultBaseArrayLayer(value: u32 = 0): u32 {
  return value;
}

function defaultAddressModeU(value: GPUAddressMode = "clamp-to-edge"): GPUAddressMode {
  return value;
}

function defaultAddressModeV(value: GPUAddressMode = "clamp-to-edge"): GPUAddressMode {
  return value;
}

function defaultAddressModeW(value: GPUAddressMode = "clamp-to-edge"): GPUAddressMode {
  return value;
}

function defaultMagFilter(value: GPUFilterMode = "nearest"): GPUFilterMode {
  return value;
}

function defaultMinFilter(value: GPUFilterMode = "nearest"): GPUFilterMode {
  return value;
}

function defaultMipmapFilter(value: GPUMipmapFilterMode = "nearest"): GPUMipmapFilterMode {
  return value;
}

function defaultLodMinClamp(value: f32 = 0): f32 {
  return value;
}

function defaultLodMaxClamp(value: f32 = 32): f32 {
  return value;
}

function defaultMaxAnisotropy(value: u16 = 1): u16 {
  return value;
}

function defaultHeight(value: u32 = 1): u32 {
  return value;
}

function defaultDepthOrArrayLayers(value: u32 = 1): u32 {
  return value;
}

function defaultX(value: u32 = 0): u32 {
  return value;
}

function defaultY(value: u32 = 0): u32 {
  return value;
}

function defaultZ(value: u32 = 0): u32 {
  return value;
}

function defaultMipLevel(value: u32 = 0): u32 {
  return value;
}

function defaultOrigin(value: GPUOrigin3D = {}): GPUOrigin3D {
  return value;
}

function defaultOffset(value: u64 = 0): u64 {
  return value;
}

function defaultType(value: GPUBufferBindingType = "uniform"): GPUBufferBindingType {
  return value;
}

function defaultHasDynamicOffset(value: boolean = false): boolean {
  return value;
}

function defaultMinBindingSize(value: u64 = 0): u64 {
  return value;
}

function defaultSamplerBindingType(value: GPUSamplerBindingType = "filtering"): GPUSamplerBindingType {
  return value;
}

function defaultSampleType(value: GPUTextureSampleType = "float"): GPUTextureSampleType {
  return value;
}

function defaultViewDimension(value: GPUTextureViewDimension = "2d"): GPUTextureViewDimension {
  return value;
}

function defaultMultisampled(value: boolean = false): boolean {
  return value;
}

function defaultAccess(value: GPUStorageTextureAccess = "write-only"): GPUStorageTextureAccess {
  return value;
}

function defaultBuffer(value: GPUBufferBindingLayout | null = null): GPUBufferBindingLayout | null {
  return value;
}

function defaultSampler(value: GPUSamplerBindingLayout | null = null): GPUSamplerBindingLayout | null {
  return value;
}

function defaultTexture(value: GPUTextureBindingLayout | null = null): GPUTextureBindingLayout | null {
  return value;
}

function defaultStorageTexture(value: GPUStorageTextureBindingLayout | null = null): GPUStorageTextureBindingLayout | null {
  return value;
}

function defaultBindGroupResourceBuffer(value: GPUBuffer | null = null): GPUBuffer | null {
  return value;
}

function defaultSize(value: u64 = 0): u64 {
  return value;
}

function defaultBindGroupResourceSampler(value: GPUSampler | null = null): GPUSampler | null {
  return value;
}

function defaultTextureView(value: GPUTextureView | null = null): GPUTextureView | null {
  return value;
}

function defaultImmediateSize(value: u32 = 0): u32 {
  return value;
}

function defaultConstants(value: GPUPipelineConstantEntry[] = []): GPUPipelineConstantEntry[] {
  return value;
}

function defaultLayout(value: GPUPipelineLayout | null = null): GPUPipelineLayout | null {
  return value;
}

function defaultStepMode(value: GPUVertexStepMode = "vertex"): GPUVertexStepMode {
  return value;
}

function defaultBuffers(value: GPUVertexBufferLayout[] = []): GPUVertexBufferLayout[] {
  return value;
}

function defaultTopology(value: GPUPrimitiveTopology = "triangle-list"): GPUPrimitiveTopology {
  return value;
}

function defaultFrontFace(value: GPUFrontFace = "ccw"): GPUFrontFace {
  return value;
}

function defaultCullMode(value: GPUCullMode = "none"): GPUCullMode {
  return value;
}

function defaultUnclippedDepth(value: boolean = false): boolean {
  return value;
}

function defaultCompare(value: GPUCompareFunction = "always"): GPUCompareFunction {
  return value;
}

function defaultFailOp(value: GPUStencilOperation = "keep"): GPUStencilOperation {
  return value;
}

function defaultDepthFailOp(value: GPUStencilOperation = "keep"): GPUStencilOperation {
  return value;
}

function defaultPassOp(value: GPUStencilOperation = "keep"): GPUStencilOperation {
  return value;
}

function defaultStencilFront(value: GPUStencilFaceState = {}): GPUStencilFaceState {
  return value;
}

function defaultStencilBack(value: GPUStencilFaceState = {}): GPUStencilFaceState {
  return value;
}

function defaultStencilReadMask(value: u32 = 0xFFFFFFFF): u32 {
  return value;
}

function defaultStencilWriteMask(value: u32 = 0xFFFFFFFF): u32 {
  return value;
}

function defaultDepthBias(value: i32 = 0): i32 {
  return value;
}

function defaultDepthBiasSlopeScale(value: f32 = 0): f32 {
  return value;
}

function defaultDepthBiasClamp(value: f32 = 0): f32 {
  return value;
}

function defaultCount(value: u32 = 1): u32 {
  return value;
}

function defaultMask(value: u32 = 0xFFFFFFFF): u32 {
  return value;
}

function defaultAlphaToCoverageEnabled(value: boolean = false): boolean {
  return value;
}

function defaultOperation(value: GPUBlendOperation = "add"): GPUBlendOperation {
  return value;
}

function defaultSrcFactor(value: GPUBlendFactor = "one"): GPUBlendFactor {
  return value;
}

function defaultDstFactor(value: GPUBlendFactor = "zero"): GPUBlendFactor {
  return value;
}

function defaultBlend(value: GPUBlendState | null = null): GPUBlendState | null {
  return value;
}

function defaultWriteMask(value: u64 = 0xF): u64 {
  return value;
}

function defaultPrimitive(value: GPUPrimitiveState = {}): GPUPrimitiveState {
  return value;
}

function defaultDepthStencil(value: GPUDepthStencilState | null = null): GPUDepthStencilState | null {
  return value;
}

function defaultMultisample(value: GPUMultisampleState = {}): GPUMultisampleState {
  return value;
}

function defaultFragment(value: GPUFragmentState | null = null): GPUFragmentState | null {
  return value;
}

function defaultDepthReadOnly(value: boolean = false): boolean {
  return value;
}

function defaultStencilReadOnly(value: boolean = false): boolean {
  return value;
}

function defaultBeginningOfPassWriteIndex(value: u32 = 4294967295): u32 {
  return value;
}

function defaultEndOfPassWriteIndex(value: u32 = 4294967295): u32 {
  return value;
}

function defaultTimestampWrites(value: GPUPassTimestampWrites | null = null): GPUPassTimestampWrites | null {
  return value;
}

function defaultDepthSlice(value: u32 = 4294967295): u32 {
  return value;
}

function defaultResolveTarget(value: GPUTextureView | null = null): GPUTextureView | null {
  return value;
}

function defaultClearValue(value: GPUColor = { r: 0, g: 0, b: 0, a: 0 }): GPUColor {
  return value;
}

function defaultStencilClearValue(value: u32 = 0): u32 {
  return value;
}

function defaultDepthStencilAttachment(value: GPURenderPassDepthStencilAttachment | null = null): GPURenderPassDepthStencilAttachment | null {
  return value;
}

function defaultOcclusionQuerySet(value: GPUQuerySet | null = null): GPUQuerySet | null {
  return value;
}

function defaultRequiredFeatures(value: GPUFeatureName[] = []): GPUFeatureName[] {
  return value;
}

function defaultRequiredLimits(value: GPURequiredLimits = {}): GPURequiredLimits {
  return value;
}

function defaultDefaultQueue(value: GPUQueueDescriptor = {}): GPUQueueDescriptor {
  return value;
}

const usageErrors: string[] = [];

function recordUsageError(message: string): void {
  if (usageErrors.length == 64) usageErrors.shift();
  usageErrors.push(message);
}

const nullInstance: SubscriptTypegpuInstance = subscript_typegpu_instance_null();
const nullAdapter: SubscriptTypegpuAdapter = subscript_typegpu_adapter_null();
const nullDevice: SubscriptTypegpuDevice = subscript_typegpu_device_null();
const nullBuffer: SubscriptTypegpuBuffer = subscript_typegpu_buffer_null();
const nullQueue: SubscriptTypegpuQueue = subscript_typegpu_queue_null();
const nullTexture: SubscriptTypegpuTexture = subscript_typegpu_texture_null();
const nullTextureView: SubscriptTypegpuTextureView = subscript_typegpu_texture_view_null();
const nullSampler: SubscriptTypegpuSampler = subscript_typegpu_sampler_null();
const nullBindGroupLayout: SubscriptTypegpuBindGroupLayout = subscript_typegpu_bind_group_layout_null();
const nullBindGroup: SubscriptTypegpuBindGroup = subscript_typegpu_bind_group_null();
const nullPipelineLayout: SubscriptTypegpuPipelineLayout = subscript_typegpu_pipeline_layout_null();
const nullShaderModule: SubscriptTypegpuShaderModule = subscript_typegpu_shader_module_null();
const nullComputePipeline: SubscriptTypegpuComputePipeline = subscript_typegpu_compute_pipeline_null();
const nullRenderPipeline: SubscriptTypegpuRenderPipeline = subscript_typegpu_render_pipeline_null();
const nullCommandEncoder: SubscriptTypegpuCommandEncoder = subscript_typegpu_command_encoder_null();
const nullComputePassEncoder: SubscriptTypegpuComputePassEncoder = subscript_typegpu_compute_pass_encoder_null();
const nullRenderPassEncoder: SubscriptTypegpuRenderPassEncoder = subscript_typegpu_render_pass_encoder_null();
const nullCommandBuffer: SubscriptTypegpuCommandBuffer = subscript_typegpu_command_buffer_null();
const nullRenderBundleEncoder: SubscriptTypegpuRenderBundleEncoder = subscript_typegpu_render_bundle_encoder_null();
const nullRenderBundle: SubscriptTypegpuRenderBundle = subscript_typegpu_render_bundle_null();
const nullQuerySet: SubscriptTypegpuQuerySet = subscript_typegpu_query_set_null();

function checkGPUTexelCopyTextureInfo(value: GPUTexelCopyTextureInfo, member: string): boolean {
  const texture: GPUTexture = value.texture;
  if (texture.disposed) {
    recordUsageError(member + ": GPUTexture is disposed");
    return false;
  }
  return true;
}

function checkGPUBindGroupEntry(value: GPUBindGroupEntry, member: string): boolean {
  const buffer: GPUBuffer | null = defaultBindGroupResourceBuffer(value.buffer);
  if (buffer != null) {
    if (buffer.disposed) {
      recordUsageError(member + ": GPUBuffer is disposed");
      return false;
    }
  }
  const sampler: GPUSampler | null = defaultBindGroupResourceSampler(value.sampler);
  if (sampler != null) {
    if (sampler.disposed) {
      recordUsageError(member + ": GPUSampler is disposed");
      return false;
    }
  }
  const textureView: GPUTextureView | null = defaultTextureView(value.textureView);
  if (textureView != null) {
    if (textureView.disposed) {
      recordUsageError(member + ": GPUTextureView is disposed");
      return false;
    }
  }
  return true;
}

function checkGPUBindGroupDescriptor(value: GPUBindGroupDescriptor, member: string): boolean {
  const layout: GPUBindGroupLayout = value.layout;
  if (layout.disposed) {
    recordUsageError(member + ": GPUBindGroupLayout is disposed");
    return false;
  }
  const entries: GPUBindGroupEntry[] = value.entries;
  for (const entriesItem of entries) {
    if (!checkGPUBindGroupEntry(entriesItem, member)) {
      return false;
    }
  }
  return true;
}

function checkGPUPipelineLayoutDescriptor(value: GPUPipelineLayoutDescriptor, member: string): boolean {
  const bindGroupLayouts: GPUBindGroupLayout[] = value.bindGroupLayouts;
  for (const bindGroupLayoutsItem of bindGroupLayouts) {
    if (bindGroupLayoutsItem.disposed) {
      recordUsageError(member + ": GPUBindGroupLayout is disposed");
      return false;
    }
  }
  return true;
}

function checkGPUProgrammableStage(value: GPUProgrammableStage, member: string): boolean {
  const module: GPUShaderModule = value.module;
  if (module.disposed) {
    recordUsageError(member + ": GPUShaderModule is disposed");
    return false;
  }
  return true;
}

function checkGPUComputePipelineDescriptor(value: GPUComputePipelineDescriptor, member: string): boolean {
  const layout: GPUPipelineLayout | null = defaultLayout(value.layout);
  if (layout != null) {
    if (layout.disposed) {
      recordUsageError(member + ": GPUPipelineLayout is disposed");
      return false;
    }
  }
  const compute: GPUProgrammableStage = value.compute;
  if (!checkGPUProgrammableStage(compute, member)) {
    return false;
  }
  return true;
}

function checkGPUVertexState(value: GPUVertexState, member: string): boolean {
  const module: GPUShaderModule = value.module;
  if (module.disposed) {
    recordUsageError(member + ": GPUShaderModule is disposed");
    return false;
  }
  return true;
}

function checkGPUFragmentState(value: GPUFragmentState, member: string): boolean {
  const module: GPUShaderModule = value.module;
  if (module.disposed) {
    recordUsageError(member + ": GPUShaderModule is disposed");
    return false;
  }
  return true;
}

function checkGPURenderPipelineDescriptor(value: GPURenderPipelineDescriptor, member: string): boolean {
  const layout: GPUPipelineLayout | null = defaultLayout(value.layout);
  if (layout != null) {
    if (layout.disposed) {
      recordUsageError(member + ": GPUPipelineLayout is disposed");
      return false;
    }
  }
  const vertex: GPUVertexState = value.vertex;
  if (!checkGPUVertexState(vertex, member)) {
    return false;
  }
  const fragment: GPUFragmentState | null = defaultFragment(value.fragment);
  if (fragment != null) {
    if (!checkGPUFragmentState(fragment, member)) {
      return false;
    }
  }
  return true;
}

function checkGPUPassTimestampWrites(value: GPUPassTimestampWrites, member: string): boolean {
  const querySet: GPUQuerySet = value.querySet;
  if (querySet.disposed) {
    recordUsageError(member + ": GPUQuerySet is disposed");
    return false;
  }
  return true;
}

function checkGPUComputePassDescriptor(value: GPUComputePassDescriptor, member: string): boolean {
  const timestampWrites: GPUPassTimestampWrites | null = defaultTimestampWrites(value.timestampWrites);
  if (timestampWrites != null) {
    if (!checkGPUPassTimestampWrites(timestampWrites, member)) {
      return false;
    }
  }
  return true;
}

function checkGPURenderPassColorAttachment(value: GPURenderPassColorAttachment, member: string): boolean {
  const view: GPUTextureView = value.view;
  if (view.disposed) {
    recordUsageError(member + ": GPUTextureView is disposed");
    return false;
  }
  const resolveTarget: GPUTextureView | null = defaultResolveTarget(value.resolveTarget);
  if (resolveTarget != null) {
    if (resolveTarget.disposed) {
      recordUsageError(member + ": GPUTextureView is disposed");
      return false;
    }
  }
  return true;
}

function checkGPURenderPassDepthStencilAttachment(value: GPURenderPassDepthStencilAttachment, member: string): boolean {
  const view: GPUTextureView = value.view;
  if (view.disposed) {
    recordUsageError(member + ": GPUTextureView is disposed");
    return false;
  }
  return true;
}

function checkGPURenderPassDescriptor(value: GPURenderPassDescriptor, member: string): boolean {
  const colorAttachments: GPURenderPassColorAttachment[] = value.colorAttachments;
  for (const colorAttachmentsItem of colorAttachments) {
    if (!checkGPURenderPassColorAttachment(colorAttachmentsItem, member)) {
      return false;
    }
  }
  const depthStencilAttachment: GPURenderPassDepthStencilAttachment | null = defaultDepthStencilAttachment(value.depthStencilAttachment);
  if (depthStencilAttachment != null) {
    if (!checkGPURenderPassDepthStencilAttachment(depthStencilAttachment, member)) {
      return false;
    }
  }
  const occlusionQuerySet: GPUQuerySet | null = defaultOcclusionQuerySet(value.occlusionQuerySet);
  if (occlusionQuerySet != null) {
    if (occlusionQuerySet.disposed) {
      recordUsageError(member + ": GPUQuerySet is disposed");
      return false;
    }
  }
  const timestampWrites: GPUPassTimestampWrites | null = defaultTimestampWrites(value.timestampWrites);
  if (timestampWrites != null) {
    if (!checkGPUPassTimestampWrites(timestampWrites, member)) {
      return false;
    }
  }
  return true;
}

function checkGPUTexelCopyBufferInfo(value: GPUTexelCopyBufferInfo, member: string): boolean {
  const buffer: GPUBuffer = value.buffer;
  if (buffer.disposed) {
    recordUsageError(member + ": GPUBuffer is disposed");
    return false;
  }
  return true;
}

export class GPU {
  private disposedValue: boolean = false;

  constructor(public instance: SubscriptTypegpuInstance) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  nextUsageError(): string | null {
    const error = usageErrors.shift();
    if (error == undefined) return null;
    return error;
  }

  async requestAdapter(): Promise<GPUAdapter | null> {
    if (this.disposedValue) {
      recordUsageError("GPU.requestAdapter: GPU is disposed");
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_instance_request_adapter(this.instance);
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
      if (status == 0) {
        await Context.suspend();
      }
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return new GPUAdapter(this.instance, subscript_typegpu_request_adapter_take(this.instance, future));
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_instance_release(this.instance);
    this.instance = nullInstance;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUAdapter {
  private disposedValue: boolean = false;

  constructor(public instance: SubscriptTypegpuInstance, public adapter: SubscriptTypegpuAdapter) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  hasFeature(name: GPUFeatureName): boolean {
    if (this.disposedValue) {
      recordUsageError("GPUAdapter.hasFeature: GPUAdapter is disposed");
      return false;
    }
    return subscript_typegpu_adapter_has_feature(this.adapter, name);
  }

  limits(): GPUSupportedLimits | null {
    if (this.disposedValue) {
      recordUsageError("GPUAdapter.limits: GPUAdapter is disposed");
      return null;
    }
    const record: SubscriptTypegpuLimits = new SubscriptTypegpuLimits(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    if (subscript_typegpu_adapter_get_limits(this.adapter, record) != 1) {
      return null;
    }
    return fromSubscriptTypegpuLimits(record);
  }

  info(): GPUAdapterInfo | null {
    if (this.disposedValue) {
      recordUsageError("GPUAdapter.info: GPUAdapter is disposed");
      return null;
    }
    const record: SubscriptTypegpuAdapterInfo = new SubscriptTypegpuAdapterInfo("", "", "", "", SubscriptTypegpuBackendType.SUBSCRIPT_TYPEGPU_BACKEND_TYPE_UNDEFINED, SubscriptTypegpuAdapterType.SUBSCRIPT_TYPEGPU_ADAPTER_TYPE_DISCRETE_GPU, 0, 0);
    if (!subscript_typegpu_adapter_get_info(this.adapter, record)) {
      return null;
    }
    return fromSubscriptTypegpuAdapterInfo(record);
  }

  async requestDevice(descriptor: GPUDeviceDescriptor = {}): Promise<GPUDevice | null> {
    if (this.disposedValue) {
      recordUsageError("GPUAdapter.requestDevice: GPUAdapter is disposed");
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_adapter_request_device_with_descriptor(this.instance, this.adapter, toSubscriptTypegpuDeviceDescriptor(descriptor));
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
      if (status == 0) {
        await Context.suspend();
      }
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return new GPUDevice(this.instance, subscript_typegpu_request_device_take(this.instance, future));
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_adapter_release(this.adapter);
    this.adapter = nullAdapter;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

/** Creates GPU resources and lends the device's cached queue. */
export interface GPUDeviceCreation {
  /** Returns the borrowed queue. */
  get queue(): GPUQueue;
  /** Returns whether the device enables the named feature. */
  hasFeature(name: GPUFeatureName): boolean;
  /** Creates a resource from the descriptor. */
  createBuffer(descriptor: GPUBufferDescriptor): GPUBuffer;
  /** Creates a resource from the descriptor. */
  createTexture(descriptor: GPUTextureDescriptor): GPUTexture;
  /** Creates a resource from the descriptor. */
  createSampler(descriptor: GPUSamplerDescriptor | null): GPUSampler;
  /** Creates a resource from the descriptor. */
  createBindGroupLayout(descriptor: GPUBindGroupLayoutDescriptor): GPUBindGroupLayout;
  /** Creates a resource from the descriptor. */
  createPipelineLayout(descriptor: GPUPipelineLayoutDescriptor): GPUPipelineLayout;
  /** Creates a resource from the descriptor. */
  createBindGroup(descriptor: GPUBindGroupDescriptor): GPUBindGroup;
  /** Creates a resource from the descriptor. */
  createShaderModule(descriptor: GPUShaderModuleDescriptor): GPUShaderModule;
  /** Creates a resource from the descriptor. */
  createComputePipeline(descriptor: GPUComputePipelineDescriptor): GPUComputePipeline;
  /** Creates a resource from the descriptor. */
  createRenderPipeline(descriptor: GPURenderPipelineDescriptor): GPURenderPipeline;
  /** Creates a resource from the descriptor. */
  createComputePipelineAsync(descriptor: GPUComputePipelineDescriptor): Promise<GPUComputePipeline | null>;
  /** Creates a resource from the descriptor. */
  createRenderPipelineAsync(descriptor: GPURenderPipelineDescriptor): Promise<GPURenderPipeline | null>;
  /** Creates a resource from the descriptor. */
  createCommandEncoder(descriptor: GPUCommandEncoderDescriptor | null): GPUCommandEncoder;
  /** Creates a resource with the default descriptor. */
  createCommandEncoderDefault(): GPUCommandEncoder;
  /** Creates a resource from the descriptor. */
  createRenderBundleEncoder(descriptor: GPURenderBundleEncoderDescriptor): GPURenderBundleEncoder;
  /** Creates a resource from the descriptor. */
  createQuerySet(descriptor: GPUQuerySetDescriptor): GPUQuerySet;
}

export class GPUDevice implements GPUDeviceCreation {
  private instance: SubscriptTypegpuInstance;
  private device: SubscriptTypegpuDevice;
  private disposedValue: boolean = false;
  private borrowed: boolean = false;
  queueValue: GPUQueue;

  constructor(instance: SubscriptTypegpuInstance, device: SubscriptTypegpuDevice) {
    this.instance = instance;
    this.device = device;
    this.queueValue = new GPUQueue(this.instance, subscript_typegpu_device_get_queue(this.device));
  }

  /** Borrows a host device and acquires one queue reference. */
  static borrow(instance: SubscriptTypegpuInstance, device: SubscriptTypegpuDevice): GPUDevice {
    const wrapper = new GPUDevice(instance, device);
    wrapper.borrowed = true;
    return wrapper;
  }

  get disposed(): boolean {
    return this.disposedValue;
  }

  hasFeature(name: GPUFeatureName): boolean {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.hasFeature: GPUDevice is disposed");
      return false;
    }
    return subscript_typegpu_device_has_feature(this.device, name);
  }

  limits(): GPUSupportedLimits | null {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.limits: GPUDevice is disposed");
      return null;
    }
    const record: SubscriptTypegpuLimits = new SubscriptTypegpuLimits(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    if (subscript_typegpu_device_get_limits(this.device, record) != 1) {
      return null;
    }
    return fromSubscriptTypegpuLimits(record);
  }

  adapterInfo(): GPUAdapterInfo | null {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.adapterInfo: GPUDevice is disposed");
      return null;
    }
    const record: SubscriptTypegpuAdapterInfo = new SubscriptTypegpuAdapterInfo("", "", "", "", SubscriptTypegpuBackendType.SUBSCRIPT_TYPEGPU_BACKEND_TYPE_UNDEFINED, SubscriptTypegpuAdapterType.SUBSCRIPT_TYPEGPU_ADAPTER_TYPE_DISCRETE_GPU, 0, 0);
    if (!subscript_typegpu_device_get_adapter_info(this.device, record)) {
      return null;
    }
    return fromSubscriptTypegpuAdapterInfo(record);
  }

  get queue(): GPUQueue {
    return this.queueValue;
  }

  destroy(): void {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.destroy: GPUDevice is disposed");
      return;
    }
    if (this.borrowed) {
      recordUsageError("GPUDevice.destroy: GPUDevice is borrowed");
      return;
    }
    subscript_typegpu_device_destroy(this.device);
  }

  createBuffer(descriptor: GPUBufferDescriptor): GPUBuffer {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createBuffer: GPUDevice is disposed");
      return GPUBuffer.disposedResult(this.instance);
    }
    return new GPUBuffer(this.instance, subscript_typegpu_device_create_buffer(this.device, toSubscriptTypegpuBufferDescriptor(descriptor)));
  }

  createTexture(descriptor: GPUTextureDescriptor): GPUTexture {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createTexture: GPUDevice is disposed");
      return GPUTexture.disposedResult();
    }
    return new GPUTexture(subscript_typegpu_device_create_texture(this.device, toSubscriptTypegpuTextureDescriptor(descriptor)));
  }

  createSampler(descriptor: GPUSamplerDescriptor | null = null): GPUSampler {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createSampler: GPUDevice is disposed");
      return GPUSampler.disposedResult();
    }
    if (descriptor == null) {
      return new GPUSampler(subscript_typegpu_device_create_sampler(this.device, null));
    }
    return new GPUSampler(subscript_typegpu_device_create_sampler(this.device, toSubscriptTypegpuSamplerDescriptor(descriptor)));
  }

  createBindGroupLayout(descriptor: GPUBindGroupLayoutDescriptor): GPUBindGroupLayout {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createBindGroupLayout: GPUDevice is disposed");
      return GPUBindGroupLayout.disposedResult();
    }
    return new GPUBindGroupLayout(subscript_typegpu_device_create_bind_group_layout(this.device, toSubscriptTypegpuBindGroupLayoutDescriptor(descriptor)));
  }

  createPipelineLayout(descriptor: GPUPipelineLayoutDescriptor): GPUPipelineLayout {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createPipelineLayout: GPUDevice is disposed");
      return GPUPipelineLayout.disposedResult();
    }
    if (!checkGPUPipelineLayoutDescriptor(descriptor, "GPUDevice.createPipelineLayout")) {
      return GPUPipelineLayout.disposedResult();
    }
    return new GPUPipelineLayout(subscript_typegpu_device_create_pipeline_layout(this.device, toSubscriptTypegpuPipelineLayoutDescriptor(descriptor)));
  }

  createBindGroup(descriptor: GPUBindGroupDescriptor): GPUBindGroup {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createBindGroup: GPUDevice is disposed");
      return GPUBindGroup.disposedResult();
    }
    if (!checkGPUBindGroupDescriptor(descriptor, "GPUDevice.createBindGroup")) {
      return GPUBindGroup.disposedResult();
    }
    return new GPUBindGroup(subscript_typegpu_device_create_bind_group(this.device, toSubscriptTypegpuBindGroupDescriptor(descriptor)));
  }

  createShaderModule(descriptor: GPUShaderModuleDescriptor): GPUShaderModule {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createShaderModule: GPUDevice is disposed");
      return GPUShaderModule.disposedResult();
    }
    return new GPUShaderModule(subscript_typegpu_device_create_shader_module(this.device, toSubscriptTypegpuShaderModuleDescriptor(descriptor)));
  }

  createComputePipeline(descriptor: GPUComputePipelineDescriptor): GPUComputePipeline {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createComputePipeline: GPUDevice is disposed");
      return GPUComputePipeline.disposedResult();
    }
    if (!checkGPUComputePipelineDescriptor(descriptor, "GPUDevice.createComputePipeline")) {
      return GPUComputePipeline.disposedResult();
    }
    return new GPUComputePipeline(subscript_typegpu_device_create_compute_pipeline(this.device, toSubscriptTypegpuComputePipelineDescriptor(descriptor)));
  }

  createRenderPipeline(descriptor: GPURenderPipelineDescriptor): GPURenderPipeline {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createRenderPipeline: GPUDevice is disposed");
      return GPURenderPipeline.disposedResult();
    }
    if (!checkGPURenderPipelineDescriptor(descriptor, "GPUDevice.createRenderPipeline")) {
      return GPURenderPipeline.disposedResult();
    }
    return new GPURenderPipeline(subscript_typegpu_device_create_render_pipeline(this.device, toSubscriptTypegpuRenderPipelineDescriptor(descriptor)));
  }

  async createComputePipelineAsync(descriptor: GPUComputePipelineDescriptor): Promise<GPUComputePipeline | null> {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createComputePipelineAsync: GPUDevice is disposed");
      return null;
    }
    if (!checkGPUComputePipelineDescriptor(descriptor, "GPUDevice.createComputePipelineAsync")) {
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_device_create_compute_pipeline_async_begin(this.instance, this.device, toSubscriptTypegpuComputePipelineDescriptor(descriptor));
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
      if (status == 0) {
        await Context.suspend();
      }
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return new GPUComputePipeline(subscript_typegpu_create_compute_pipeline_async_take(this.instance, future));
  }

  async createRenderPipelineAsync(descriptor: GPURenderPipelineDescriptor): Promise<GPURenderPipeline | null> {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createRenderPipelineAsync: GPUDevice is disposed");
      return null;
    }
    if (!checkGPURenderPipelineDescriptor(descriptor, "GPUDevice.createRenderPipelineAsync")) {
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_device_create_render_pipeline_async_begin(this.instance, this.device, toSubscriptTypegpuRenderPipelineDescriptor(descriptor));
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
      if (status == 0) {
        await Context.suspend();
      }
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return new GPURenderPipeline(subscript_typegpu_create_render_pipeline_async_take(this.instance, future));
  }

  createCommandEncoder(descriptor: GPUCommandEncoderDescriptor | null = null): GPUCommandEncoder {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createCommandEncoder: GPUDevice is disposed");
      return GPUCommandEncoder.disposedResult();
    }
    if (descriptor == null) {
      return new GPUCommandEncoder(subscript_typegpu_device_create_command_encoder(this.device, null));
    }
    return new GPUCommandEncoder(subscript_typegpu_device_create_command_encoder(this.device, toSubscriptTypegpuCommandEncoderDescriptor(descriptor)));
  }

  createCommandEncoderDefault(): GPUCommandEncoder {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createCommandEncoderDefault: GPUDevice is disposed");
      return GPUCommandEncoder.disposedResult();
    }
    return new GPUCommandEncoder(subscript_typegpu_device_create_command_encoder(this.device, null));
  }

  createRenderBundleEncoder(descriptor: GPURenderBundleEncoderDescriptor): GPURenderBundleEncoder {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createRenderBundleEncoder: GPUDevice is disposed");
      return GPURenderBundleEncoder.disposedResult();
    }
    return new GPURenderBundleEncoder(subscript_typegpu_device_create_render_bundle_encoder(this.device, toSubscriptTypegpuRenderBundleEncoderDescriptor(descriptor)));
  }

  createQuerySet(descriptor: GPUQuerySetDescriptor): GPUQuerySet {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.createQuerySet: GPUDevice is disposed");
      return GPUQuerySet.disposedResult();
    }
    return new GPUQuerySet(subscript_typegpu_device_create_query_set(this.device, toSubscriptTypegpuQuerySetDescriptor(descriptor)));
  }

  deviceLostInfo(): GPUDeviceLostInfo | null {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.deviceLostInfo: GPUDevice is disposed");
      return null;
    }
    subscript_typegpu_instance_process_events(this.instance);
    const record: SubscriptTypegpuLostRecord = new SubscriptTypegpuLostRecord("unknown", "");
    if (!subscript_typegpu_device_lost_info(this.device, record)) {
      return null;
    }
    return fromSubscriptTypegpuLostRecord(record);
  }

  pushErrorScope(filter: GPUErrorFilter): void {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.pushErrorScope: GPUDevice is disposed");
      return;
    }
    subscript_typegpu_device_push_error_scope(this.device, filter);
  }

  async popErrorScope(): Promise<GPUError | null> {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.popErrorScope: GPUDevice is disposed");
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_device_pop_error_scope(this.device);
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
      if (status == 0) {
        await Context.suspend();
      }
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    const record: SubscriptTypegpuErrorRecord = new SubscriptTypegpuErrorRecord(SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_NO_ERROR, "");
    if (!subscript_typegpu_pop_error_scope_take(this.instance, future, record)) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return fromSubscriptTypegpuErrorRecord(record);
  }

  popErrorScopeSync(): GPUError | null {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.popErrorScopeSync: GPUDevice is disposed");
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_device_pop_error_scope(this.device);
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    const record: SubscriptTypegpuErrorRecord = new SubscriptTypegpuErrorRecord(SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_NO_ERROR, "");
    if (!subscript_typegpu_pop_error_scope_take(this.instance, future, record)) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return fromSubscriptTypegpuErrorRecord(record);
  }

  nextUncapturedError(): GPUError | null {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.nextUncapturedError: GPUDevice is disposed");
      return null;
    }
    const record: SubscriptTypegpuErrorRecord = new SubscriptTypegpuErrorRecord(SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_NO_ERROR, "");
    if (!subscript_typegpu_device_next_uncaptured_error(this.device, record)) {
      return null;
    }
    return fromSubscriptTypegpuErrorRecord(record);
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUDevice.label: GPUDevice is disposed");
      return;
    }
    subscript_typegpu_device_set_label(this.device, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    this.queueValue.dispose();
    if (!this.borrowed) subscript_typegpu_device_release(this.device);
    this.device = nullDevice;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUHostOwnedDevice implements GPUDeviceCreation {
  private instance: SubscriptTypegpuInstance;
  private device: SubscriptTypegpuDevice;
  private disposedValue: boolean = false;
  private queueValue: GPUQueue;

  private constructor(instance: SubscriptTypegpuInstance, device: SubscriptTypegpuDevice) {
    this.instance = instance;
    this.device = device;
    this.queueValue = new GPUQueue(this.instance, subscript_typegpu_device_get_queue(this.device));
  }

  /** Creates a wrapper for a host-owned device. */
  static create(instance: SubscriptTypegpuInstance, device: SubscriptTypegpuDevice): GPUHostOwnedDevice {
    return new GPUHostOwnedDevice(instance, device);
  }

  get disposed(): boolean {
    return this.disposedValue;
  }

  hasFeature(name: GPUFeatureName): boolean {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.hasFeature: GPUHostOwnedDevice is disposed");
      return false;
    }
    return subscript_typegpu_device_has_feature(this.device, name);
  }

  limits(): GPUSupportedLimits | null {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.limits: GPUHostOwnedDevice is disposed");
      return null;
    }
    const record: SubscriptTypegpuLimits = new SubscriptTypegpuLimits(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    if (subscript_typegpu_device_get_limits(this.device, record) != 1) {
      return null;
    }
    return fromSubscriptTypegpuLimits(record);
  }

  adapterInfo(): GPUAdapterInfo | null {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.adapterInfo: GPUHostOwnedDevice is disposed");
      return null;
    }
    const record: SubscriptTypegpuAdapterInfo = new SubscriptTypegpuAdapterInfo("", "", "", "", SubscriptTypegpuBackendType.SUBSCRIPT_TYPEGPU_BACKEND_TYPE_UNDEFINED, SubscriptTypegpuAdapterType.SUBSCRIPT_TYPEGPU_ADAPTER_TYPE_DISCRETE_GPU, 0, 0);
    if (!subscript_typegpu_device_get_adapter_info(this.device, record)) {
      return null;
    }
    return fromSubscriptTypegpuAdapterInfo(record);
  }

  get queue(): GPUQueue {
    return this.queueValue;
  }

  createBuffer(descriptor: GPUBufferDescriptor): GPUBuffer {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createBuffer: GPUHostOwnedDevice is disposed");
      return GPUBuffer.disposedResult(this.instance);
    }
    return new GPUBuffer(this.instance, subscript_typegpu_device_create_buffer(this.device, toSubscriptTypegpuBufferDescriptor(descriptor)));
  }

  createTexture(descriptor: GPUTextureDescriptor): GPUTexture {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createTexture: GPUHostOwnedDevice is disposed");
      return GPUTexture.disposedResult();
    }
    return new GPUTexture(subscript_typegpu_device_create_texture(this.device, toSubscriptTypegpuTextureDescriptor(descriptor)));
  }

  createSampler(descriptor: GPUSamplerDescriptor | null = null): GPUSampler {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createSampler: GPUHostOwnedDevice is disposed");
      return GPUSampler.disposedResult();
    }
    if (descriptor == null) {
      return new GPUSampler(subscript_typegpu_device_create_sampler(this.device, null));
    }
    return new GPUSampler(subscript_typegpu_device_create_sampler(this.device, toSubscriptTypegpuSamplerDescriptor(descriptor)));
  }

  createBindGroupLayout(descriptor: GPUBindGroupLayoutDescriptor): GPUBindGroupLayout {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createBindGroupLayout: GPUHostOwnedDevice is disposed");
      return GPUBindGroupLayout.disposedResult();
    }
    return new GPUBindGroupLayout(subscript_typegpu_device_create_bind_group_layout(this.device, toSubscriptTypegpuBindGroupLayoutDescriptor(descriptor)));
  }

  createPipelineLayout(descriptor: GPUPipelineLayoutDescriptor): GPUPipelineLayout {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createPipelineLayout: GPUHostOwnedDevice is disposed");
      return GPUPipelineLayout.disposedResult();
    }
    if (!checkGPUPipelineLayoutDescriptor(descriptor, "GPUHostOwnedDevice.createPipelineLayout")) {
      return GPUPipelineLayout.disposedResult();
    }
    return new GPUPipelineLayout(subscript_typegpu_device_create_pipeline_layout(this.device, toSubscriptTypegpuPipelineLayoutDescriptor(descriptor)));
  }

  createBindGroup(descriptor: GPUBindGroupDescriptor): GPUBindGroup {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createBindGroup: GPUHostOwnedDevice is disposed");
      return GPUBindGroup.disposedResult();
    }
    if (!checkGPUBindGroupDescriptor(descriptor, "GPUHostOwnedDevice.createBindGroup")) {
      return GPUBindGroup.disposedResult();
    }
    return new GPUBindGroup(subscript_typegpu_device_create_bind_group(this.device, toSubscriptTypegpuBindGroupDescriptor(descriptor)));
  }

  createShaderModule(descriptor: GPUShaderModuleDescriptor): GPUShaderModule {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createShaderModule: GPUHostOwnedDevice is disposed");
      return GPUShaderModule.disposedResult();
    }
    return new GPUShaderModule(subscript_typegpu_device_create_shader_module(this.device, toSubscriptTypegpuShaderModuleDescriptor(descriptor)));
  }

  createComputePipeline(descriptor: GPUComputePipelineDescriptor): GPUComputePipeline {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createComputePipeline: GPUHostOwnedDevice is disposed");
      return GPUComputePipeline.disposedResult();
    }
    if (!checkGPUComputePipelineDescriptor(descriptor, "GPUHostOwnedDevice.createComputePipeline")) {
      return GPUComputePipeline.disposedResult();
    }
    return new GPUComputePipeline(subscript_typegpu_device_create_compute_pipeline(this.device, toSubscriptTypegpuComputePipelineDescriptor(descriptor)));
  }

  createRenderPipeline(descriptor: GPURenderPipelineDescriptor): GPURenderPipeline {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createRenderPipeline: GPUHostOwnedDevice is disposed");
      return GPURenderPipeline.disposedResult();
    }
    if (!checkGPURenderPipelineDescriptor(descriptor, "GPUHostOwnedDevice.createRenderPipeline")) {
      return GPURenderPipeline.disposedResult();
    }
    return new GPURenderPipeline(subscript_typegpu_device_create_render_pipeline(this.device, toSubscriptTypegpuRenderPipelineDescriptor(descriptor)));
  }

  async createComputePipelineAsync(descriptor: GPUComputePipelineDescriptor): Promise<GPUComputePipeline | null> {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createComputePipelineAsync: GPUHostOwnedDevice is disposed");
      return null;
    }
    if (!checkGPUComputePipelineDescriptor(descriptor, "GPUHostOwnedDevice.createComputePipelineAsync")) {
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_device_create_compute_pipeline_async_begin(this.instance, this.device, toSubscriptTypegpuComputePipelineDescriptor(descriptor));
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
      if (status == 0) {
        await Context.suspend();
      }
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return new GPUComputePipeline(subscript_typegpu_create_compute_pipeline_async_take(this.instance, future));
  }

  async createRenderPipelineAsync(descriptor: GPURenderPipelineDescriptor): Promise<GPURenderPipeline | null> {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createRenderPipelineAsync: GPUHostOwnedDevice is disposed");
      return null;
    }
    if (!checkGPURenderPipelineDescriptor(descriptor, "GPUHostOwnedDevice.createRenderPipelineAsync")) {
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_device_create_render_pipeline_async_begin(this.instance, this.device, toSubscriptTypegpuRenderPipelineDescriptor(descriptor));
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
      if (status == 0) {
        await Context.suspend();
      }
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return new GPURenderPipeline(subscript_typegpu_create_render_pipeline_async_take(this.instance, future));
  }

  createCommandEncoder(descriptor: GPUCommandEncoderDescriptor | null = null): GPUCommandEncoder {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createCommandEncoder: GPUHostOwnedDevice is disposed");
      return GPUCommandEncoder.disposedResult();
    }
    if (descriptor == null) {
      return new GPUCommandEncoder(subscript_typegpu_device_create_command_encoder(this.device, null));
    }
    return new GPUCommandEncoder(subscript_typegpu_device_create_command_encoder(this.device, toSubscriptTypegpuCommandEncoderDescriptor(descriptor)));
  }

  createCommandEncoderDefault(): GPUCommandEncoder {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createCommandEncoderDefault: GPUHostOwnedDevice is disposed");
      return GPUCommandEncoder.disposedResult();
    }
    return new GPUCommandEncoder(subscript_typegpu_device_create_command_encoder(this.device, null));
  }

  createRenderBundleEncoder(descriptor: GPURenderBundleEncoderDescriptor): GPURenderBundleEncoder {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createRenderBundleEncoder: GPUHostOwnedDevice is disposed");
      return GPURenderBundleEncoder.disposedResult();
    }
    return new GPURenderBundleEncoder(subscript_typegpu_device_create_render_bundle_encoder(this.device, toSubscriptTypegpuRenderBundleEncoderDescriptor(descriptor)));
  }

  createQuerySet(descriptor: GPUQuerySetDescriptor): GPUQuerySet {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.createQuerySet: GPUHostOwnedDevice is disposed");
      return GPUQuerySet.disposedResult();
    }
    return new GPUQuerySet(subscript_typegpu_device_create_query_set(this.device, toSubscriptTypegpuQuerySetDescriptor(descriptor)));
  }

  deviceLostInfo(): GPUDeviceLostInfo | null {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.deviceLostInfo: GPUHostOwnedDevice is disposed");
      return null;
    }
    subscript_typegpu_instance_process_events(this.instance);
    const record: SubscriptTypegpuLostRecord = new SubscriptTypegpuLostRecord("unknown", "");
    if (!subscript_typegpu_device_lost_info(this.device, record)) {
      return null;
    }
    return fromSubscriptTypegpuLostRecord(record);
  }

  pushErrorScope(filter: GPUErrorFilter): void {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.pushErrorScope: GPUHostOwnedDevice is disposed");
      return;
    }
    subscript_typegpu_device_push_error_scope(this.device, filter);
  }

  popErrorScope(): GPUError | null {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.popErrorScope: GPUHostOwnedDevice is disposed");
      return null;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_device_pop_error_scope(this.device);
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
    }
    if (status != 1) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    const record: SubscriptTypegpuErrorRecord = new SubscriptTypegpuErrorRecord(SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_NO_ERROR, "");
    if (!subscript_typegpu_pop_error_scope_take(this.instance, future, record)) {
      subscript_typegpu_future_drop(this.instance, future);
      return null;
    }
    return fromSubscriptTypegpuErrorRecord(record);
  }

  nextUncapturedError(): GPUError | null {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.nextUncapturedError: GPUHostOwnedDevice is disposed");
      return null;
    }
    const record: SubscriptTypegpuErrorRecord = new SubscriptTypegpuErrorRecord(SubscriptTypegpuErrorType.SUBSCRIPT_TYPEGPU_ERROR_TYPE_NO_ERROR, "");
    if (!subscript_typegpu_device_next_uncaptured_error(this.device, record)) {
      return null;
    }
    return fromSubscriptTypegpuErrorRecord(record);
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUHostOwnedDevice.label: GPUHostOwnedDevice is disposed");
      return;
    }
    subscript_typegpu_device_set_label(this.device, value);
  }

  /** Releases the cached queue reference and leaves the host device alive. */
  dispose(): void {
    if (this.disposedValue) return;
    this.queueValue.dispose();
    this.device = nullDevice;
    this.disposedValue = true;
  }

  /** Releases the cached queue reference at the end of a using scope. */
  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUBuffer {
  private disposedValue: boolean = false;

  constructor(public instance: SubscriptTypegpuInstance, public buffer: SubscriptTypegpuBuffer) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(instance: SubscriptTypegpuInstance): GPUBuffer {
    const result = new GPUBuffer(instance, nullBuffer);
    result.disposedValue = true;
    return result;
  }

  get size(): u64 {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.size: GPUBuffer is disposed");
      return 0;
    }
    return subscript_typegpu_buffer_get_size(this.buffer);
  }

  get usage(): u64 {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.usage: GPUBuffer is disposed");
      return 0;
    }
    return subscript_typegpu_buffer_get_usage(this.buffer);
  }

  get mapState(): GPUBufferMapState {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.mapState: GPUBuffer is disposed");
      return "unmapped";
    }
    return subscript_typegpu_buffer_get_map_state(this.buffer);
  }

  async mapAsync(mode: u64, offset: u64 = 0, size: u64): Promise<boolean> {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.mapAsync: GPUBuffer is disposed");
      return false;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_buffer_map_async(this.buffer, mode, offset, size);
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
      if (status == 0) {
        await Context.suspend();
      }
    }
    subscript_typegpu_future_drop(this.instance, future);
    return status == 1;
  }

  readMappedRange(offset: u64, size: u64): u8[] {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.readMappedRange: GPUBuffer is disposed");
      return [];
    }
    const bytes: u8[] = [];
    let index: u64 = 0;
    while (index < size) {
      bytes.push(0);
      index += 1;
    }
    if (subscript_typegpu_buffer_read_mapped_range(this.buffer, offset, bytes) != 1) {
      return [];
    }
    return bytes;
  }

  writeMappedRange(offset: u64, data: u8[]): boolean {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.writeMappedRange: GPUBuffer is disposed");
      return false;
    }
    return subscript_typegpu_buffer_write_mapped_range(this.buffer, offset, data) == 1;
  }

  // offset counts bytes; count counts f32 elements.
  readMappedRangeF32(offset: u64, count: u64): f32[] {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.readMappedRangeF32: GPUBuffer is disposed");
      return [];
    }
    const values: f32[] = [];
    let index: u64 = 0;
    while (index < count) {
      values.push(0);
      index += 1;
    }
    if (subscript_typegpu_buffer_read_mapped_range_f32(this.buffer, offset, values) != 1) {
      return [];
    }
    return values;
  }

  unmap(): void {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.unmap: GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_buffer_unmap(this.buffer);
  }

  destroy(): void {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.destroy: GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_buffer_destroy(this.buffer);
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUBuffer.label: GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_buffer_set_label(this.buffer, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_buffer_release(this.buffer);
    this.buffer = nullBuffer;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUQueue {
  private disposedValue: boolean = false;

  constructor(public instance: SubscriptTypegpuInstance, public queue: SubscriptTypegpuQueue) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  submit(commandBuffers: GPUCommandBuffer[]): void {
    if (this.disposedValue) {
      recordUsageError("GPUQueue.submit: GPUQueue is disposed");
      return;
    }
    for (const commandBuffersItem of commandBuffers) {
      if (commandBuffersItem.disposed) {
        recordUsageError("GPUQueue.submit" + ": GPUCommandBuffer is disposed");
        return;
      }
    }
    subscript_typegpu_queue_submit(this.queue, toSubscriptTypegpuCommandBufferArray(commandBuffers));
  }

  async onSubmittedWorkDone(): Promise<boolean> {
    if (this.disposedValue) {
      recordUsageError("GPUQueue.onSubmittedWorkDone: GPUQueue is disposed");
      return false;
    }
    const future: SubscriptTypegpuFutureId = subscript_typegpu_queue_on_submitted_work_done(this.instance, this.queue);
    let status: i32 = subscript_typegpu_future_status(this.instance, future);
    while (status == 0) {
      subscript_typegpu_instance_process_events(this.instance);
      status = subscript_typegpu_future_status(this.instance, future);
      if (status == 0) {
        await Context.suspend();
      }
    }
    subscript_typegpu_future_drop(this.instance, future);
    return status == 1;
  }

  writeBuffer(buffer: GPUBuffer, bufferOffset: u64, data: u8[], dataOffset?: u64, size?: u64): boolean {
    if (this.disposedValue) {
      recordUsageError("GPUQueue.writeBuffer: GPUQueue is disposed");
      return false;
    }
    if (buffer.disposed) {
      recordUsageError("GPUQueue.writeBuffer" + ": GPUBuffer is disposed");
      return false;
    }
    if (dataOffset == undefined && size == undefined) {
      subscript_typegpu_queue_write_buffer(this.queue, buffer.buffer, bufferOffset, data);
      return true;
    }
    const length: u64 = data.length as u64;
    const offset: u64 = dataOffset != undefined ? dataOffset : 0;
    if (offset > length) return false;
    const count: u64 = size != undefined ? size : length - offset;
    return subscript_typegpu_queue_write_buffer_range(this.queue, buffer.buffer, bufferOffset, offset, count, data) == 1;
  }

  // bufferOffset counts bytes; data length counts f32 elements.
  writeBufferF32(buffer: GPUBuffer, bufferOffset: u64, data: f32[]): void {
    if (this.disposedValue) {
      recordUsageError("GPUQueue.writeBufferF32: GPUQueue is disposed");
      return;
    }
    if (buffer.disposed) {
      recordUsageError("GPUQueue.writeBufferF32" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_queue_write_buffer_f32(this.queue, buffer.buffer, bufferOffset, data);
  }

  writeTexture(destination: GPUTexelCopyTextureInfo, data: u8[], dataLayout: GPUTexelCopyBufferLayout, size: GPUExtent3D): void {
    if (this.disposedValue) {
      recordUsageError("GPUQueue.writeTexture: GPUQueue is disposed");
      return;
    }
    if (!checkGPUTexelCopyTextureInfo(destination, "GPUQueue.writeTexture")) {
      return;
    }
    subscript_typegpu_queue_write_texture(this.queue, toSubscriptTypegpuTexelCopyTextureInfo(destination), toSubscriptTypegpuTexelCopyBufferLayout(dataLayout), toSubscriptTypegpuExtent3D(size), data);
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUQueue.label: GPUQueue is disposed");
      return;
    }
    subscript_typegpu_queue_set_label(this.queue, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_queue_release(this.queue);
    this.queue = nullQueue;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUTexture {
  private disposedValue: boolean = false;

  constructor(public texture: SubscriptTypegpuTexture) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUTexture {
    const result = new GPUTexture(nullTexture);
    result.disposedValue = true;
    return result;
  }

  createView(descriptor: GPUTextureViewDescriptor | null = null): GPUTextureView {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.createView: GPUTexture is disposed");
      return GPUTextureView.disposedResult();
    }
    if (descriptor == null) {
      return new GPUTextureView(subscript_typegpu_texture_create_view(this.texture, null));
    }
    return new GPUTextureView(subscript_typegpu_texture_create_view(this.texture, toSubscriptTypegpuTextureViewDescriptor(descriptor)));
  }

  destroy(): void {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.destroy: GPUTexture is disposed");
      return;
    }
    subscript_typegpu_texture_destroy(this.texture);
  }

  get width(): u32 {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.width: GPUTexture is disposed");
      return 0;
    }
    return subscript_typegpu_texture_get_width(this.texture);
  }

  get height(): u32 {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.height: GPUTexture is disposed");
      return 0;
    }
    return subscript_typegpu_texture_get_height(this.texture);
  }

  get depthOrArrayLayers(): u32 {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.depthOrArrayLayers: GPUTexture is disposed");
      return 0;
    }
    return subscript_typegpu_texture_get_depth_or_array_layers(this.texture);
  }

  get mipLevelCount(): u32 {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.mipLevelCount: GPUTexture is disposed");
      return 0;
    }
    return subscript_typegpu_texture_get_mip_level_count(this.texture);
  }

  get sampleCount(): u32 {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.sampleCount: GPUTexture is disposed");
      return 0;
    }
    return subscript_typegpu_texture_get_sample_count(this.texture);
  }

  get dimension(): GPUTextureDimension {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.dimension: GPUTexture is disposed");
      return "1d";
    }
    return subscript_typegpu_texture_get_dimension(this.texture);
  }

  get format(): GPUTextureFormat {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.format: GPUTexture is disposed");
      return "r8unorm";
    }
    return subscript_typegpu_texture_get_format(this.texture);
  }

  get usage(): u64 {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.usage: GPUTexture is disposed");
      return 0;
    }
    return subscript_typegpu_texture_get_usage(this.texture);
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUTexture.label: GPUTexture is disposed");
      return;
    }
    subscript_typegpu_texture_set_label(this.texture, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_texture_release(this.texture);
    this.texture = nullTexture;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUTextureView {
  private disposedValue: boolean = false;

  constructor(public textureView: SubscriptTypegpuTextureView) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUTextureView {
    const result = new GPUTextureView(nullTextureView);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUTextureView.label: GPUTextureView is disposed");
      return;
    }
    subscript_typegpu_texture_view_set_label(this.textureView, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_texture_view_release(this.textureView);
    this.textureView = nullTextureView;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUSampler {
  private disposedValue: boolean = false;

  constructor(public sampler: SubscriptTypegpuSampler) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUSampler {
    const result = new GPUSampler(nullSampler);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUSampler.label: GPUSampler is disposed");
      return;
    }
    subscript_typegpu_sampler_set_label(this.sampler, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_sampler_release(this.sampler);
    this.sampler = nullSampler;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUBindGroupLayout {
  private disposedValue: boolean = false;

  constructor(public bindGroupLayout: SubscriptTypegpuBindGroupLayout) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUBindGroupLayout {
    const result = new GPUBindGroupLayout(nullBindGroupLayout);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUBindGroupLayout.label: GPUBindGroupLayout is disposed");
      return;
    }
    subscript_typegpu_bind_group_layout_set_label(this.bindGroupLayout, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_bind_group_layout_release(this.bindGroupLayout);
    this.bindGroupLayout = nullBindGroupLayout;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUBindGroup {
  private disposedValue: boolean = false;

  constructor(public bindGroup: SubscriptTypegpuBindGroup) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUBindGroup {
    const result = new GPUBindGroup(nullBindGroup);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUBindGroup.label: GPUBindGroup is disposed");
      return;
    }
    subscript_typegpu_bind_group_set_label(this.bindGroup, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_bind_group_release(this.bindGroup);
    this.bindGroup = nullBindGroup;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUPipelineLayout {
  private disposedValue: boolean = false;

  constructor(public pipelineLayout: SubscriptTypegpuPipelineLayout) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUPipelineLayout {
    const result = new GPUPipelineLayout(nullPipelineLayout);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUPipelineLayout.label: GPUPipelineLayout is disposed");
      return;
    }
    subscript_typegpu_pipeline_layout_set_label(this.pipelineLayout, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_pipeline_layout_release(this.pipelineLayout);
    this.pipelineLayout = nullPipelineLayout;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUShaderModule {
  private disposedValue: boolean = false;

  constructor(public shaderModule: SubscriptTypegpuShaderModule) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUShaderModule {
    const result = new GPUShaderModule(nullShaderModule);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUShaderModule.label: GPUShaderModule is disposed");
      return;
    }
    subscript_typegpu_shader_module_set_label(this.shaderModule, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_shader_module_release(this.shaderModule);
    this.shaderModule = nullShaderModule;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUComputePipeline {
  private disposedValue: boolean = false;

  constructor(public computePipeline: SubscriptTypegpuComputePipeline) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUComputePipeline {
    const result = new GPUComputePipeline(nullComputePipeline);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePipeline.label: GPUComputePipeline is disposed");
      return;
    }
    subscript_typegpu_compute_pipeline_set_label(this.computePipeline, value);
  }

  getBindGroupLayout(index: u32): GPUBindGroupLayout {
    if (this.disposedValue) {
      recordUsageError("GPUComputePipeline.getBindGroupLayout: GPUComputePipeline is disposed");
      return GPUBindGroupLayout.disposedResult();
    }
    return new GPUBindGroupLayout(subscript_typegpu_compute_pipeline_get_bind_group_layout(this.computePipeline, index));
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_compute_pipeline_release(this.computePipeline);
    this.computePipeline = nullComputePipeline;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPURenderPipeline {
  private disposedValue: boolean = false;

  constructor(public renderPipeline: SubscriptTypegpuRenderPipeline) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPURenderPipeline {
    const result = new GPURenderPipeline(nullRenderPipeline);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPipeline.label: GPURenderPipeline is disposed");
      return;
    }
    subscript_typegpu_render_pipeline_set_label(this.renderPipeline, value);
  }

  getBindGroupLayout(index: u32): GPUBindGroupLayout {
    if (this.disposedValue) {
      recordUsageError("GPURenderPipeline.getBindGroupLayout: GPURenderPipeline is disposed");
      return GPUBindGroupLayout.disposedResult();
    }
    return new GPUBindGroupLayout(subscript_typegpu_render_pipeline_get_bind_group_layout(this.renderPipeline, index));
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_render_pipeline_release(this.renderPipeline);
    this.renderPipeline = nullRenderPipeline;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUCommandEncoder {
  private disposedValue: boolean = false;

  constructor(public commandEncoder: SubscriptTypegpuCommandEncoder) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUCommandEncoder {
    const result = new GPUCommandEncoder(nullCommandEncoder);
    result.disposedValue = true;
    return result;
  }

  beginRenderPass(descriptor: GPURenderPassDescriptor): GPURenderPassEncoder {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.beginRenderPass: GPUCommandEncoder is disposed");
      return GPURenderPassEncoder.disposedResult();
    }
    if (!checkGPURenderPassDescriptor(descriptor, "GPUCommandEncoder.beginRenderPass")) {
      return GPURenderPassEncoder.disposedResult();
    }
    return new GPURenderPassEncoder(subscript_typegpu_command_encoder_begin_render_pass(this.commandEncoder, toSubscriptTypegpuRenderPassDescriptor(descriptor)));
  }

  beginComputePass(descriptor: GPUComputePassDescriptor | null = null): GPUComputePassEncoder {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.beginComputePass: GPUCommandEncoder is disposed");
      return GPUComputePassEncoder.disposedResult();
    }
    if (descriptor != null) {
      if (!checkGPUComputePassDescriptor(descriptor, "GPUCommandEncoder.beginComputePass")) {
        return GPUComputePassEncoder.disposedResult();
      }
    }
    if (descriptor == null) {
      return new GPUComputePassEncoder(subscript_typegpu_command_encoder_begin_compute_pass(this.commandEncoder, null));
    }
    return new GPUComputePassEncoder(subscript_typegpu_command_encoder_begin_compute_pass(this.commandEncoder, toSubscriptTypegpuComputePassDescriptor(descriptor)));
  }

  beginComputePassDefault(): GPUComputePassEncoder {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.beginComputePassDefault: GPUCommandEncoder is disposed");
      return GPUComputePassEncoder.disposedResult();
    }
    return new GPUComputePassEncoder(subscript_typegpu_command_encoder_begin_compute_pass(this.commandEncoder, null));
  }

  copyBufferToBuffer(source: GPUBuffer, sourceOffset: u64, destination: GPUBuffer, destinationOffset: u64, size: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.copyBufferToBuffer: GPUCommandEncoder is disposed");
      return;
    }
    if (source.disposed) {
      recordUsageError("GPUCommandEncoder.copyBufferToBuffer" + ": GPUBuffer is disposed");
      return;
    }
    if (destination.disposed) {
      recordUsageError("GPUCommandEncoder.copyBufferToBuffer" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_command_encoder_copy_buffer_to_buffer(this.commandEncoder, source.buffer, sourceOffset, destination.buffer, destinationOffset, size);
  }

  copyBufferToTexture(source: GPUTexelCopyBufferInfo, destination: GPUTexelCopyTextureInfo, copySize: GPUExtent3D): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.copyBufferToTexture: GPUCommandEncoder is disposed");
      return;
    }
    if (!checkGPUTexelCopyBufferInfo(source, "GPUCommandEncoder.copyBufferToTexture")) {
      return;
    }
    if (!checkGPUTexelCopyTextureInfo(destination, "GPUCommandEncoder.copyBufferToTexture")) {
      return;
    }
    subscript_typegpu_command_encoder_copy_buffer_to_texture(this.commandEncoder, toSubscriptTypegpuTexelCopyBufferInfo(source), toSubscriptTypegpuTexelCopyTextureInfo(destination), toSubscriptTypegpuExtent3D(copySize));
  }

  copyTextureToBuffer(source: GPUTexelCopyTextureInfo, destination: GPUTexelCopyBufferInfo, copySize: GPUExtent3D): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.copyTextureToBuffer: GPUCommandEncoder is disposed");
      return;
    }
    if (!checkGPUTexelCopyTextureInfo(source, "GPUCommandEncoder.copyTextureToBuffer")) {
      return;
    }
    if (!checkGPUTexelCopyBufferInfo(destination, "GPUCommandEncoder.copyTextureToBuffer")) {
      return;
    }
    subscript_typegpu_command_encoder_copy_texture_to_buffer(this.commandEncoder, toSubscriptTypegpuTexelCopyTextureInfo(source), toSubscriptTypegpuTexelCopyBufferInfo(destination), toSubscriptTypegpuExtent3D(copySize));
  }

  copyTextureToTexture(source: GPUTexelCopyTextureInfo, destination: GPUTexelCopyTextureInfo, copySize: GPUExtent3D): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.copyTextureToTexture: GPUCommandEncoder is disposed");
      return;
    }
    if (!checkGPUTexelCopyTextureInfo(source, "GPUCommandEncoder.copyTextureToTexture")) {
      return;
    }
    if (!checkGPUTexelCopyTextureInfo(destination, "GPUCommandEncoder.copyTextureToTexture")) {
      return;
    }
    subscript_typegpu_command_encoder_copy_texture_to_texture(this.commandEncoder, toSubscriptTypegpuTexelCopyTextureInfo(source), toSubscriptTypegpuTexelCopyTextureInfo(destination), toSubscriptTypegpuExtent3D(copySize));
  }

  clearBuffer(buffer: GPUBuffer, offset: u64, size: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.clearBuffer: GPUCommandEncoder is disposed");
      return;
    }
    if (buffer.disposed) {
      recordUsageError("GPUCommandEncoder.clearBuffer" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_command_encoder_clear_buffer(this.commandEncoder, buffer.buffer, offset, size);
  }

  resolveQuerySet(querySet: GPUQuerySet, firstQuery: u32, queryCount: u32, destination: GPUBuffer, destinationOffset: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.resolveQuerySet: GPUCommandEncoder is disposed");
      return;
    }
    if (querySet.disposed) {
      recordUsageError("GPUCommandEncoder.resolveQuerySet" + ": GPUQuerySet is disposed");
      return;
    }
    if (destination.disposed) {
      recordUsageError("GPUCommandEncoder.resolveQuerySet" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_command_encoder_resolve_query_set(this.commandEncoder, querySet.querySet, firstQuery, queryCount, destination.buffer, destinationOffset);
  }

  finish(descriptor: GPUCommandBufferDescriptor | null = null): GPUCommandBuffer {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.finish: GPUCommandEncoder is disposed");
      return GPUCommandBuffer.disposedResult();
    }
    if (descriptor == null) {
      return new GPUCommandBuffer(subscript_typegpu_command_encoder_finish(this.commandEncoder, null));
    }
    return new GPUCommandBuffer(subscript_typegpu_command_encoder_finish(this.commandEncoder, toSubscriptTypegpuCommandBufferDescriptor(descriptor)));
  }

  finishDefault(): GPUCommandBuffer {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.finishDefault: GPUCommandEncoder is disposed");
      return GPUCommandBuffer.disposedResult();
    }
    return new GPUCommandBuffer(subscript_typegpu_command_encoder_finish(this.commandEncoder, null));
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.label: GPUCommandEncoder is disposed");
      return;
    }
    subscript_typegpu_command_encoder_set_label(this.commandEncoder, value);
  }

  pushDebugGroup(groupLabel: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.pushDebugGroup: GPUCommandEncoder is disposed");
      return;
    }
    subscript_typegpu_command_encoder_push_debug_group(this.commandEncoder, groupLabel);
  }

  popDebugGroup(): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.popDebugGroup: GPUCommandEncoder is disposed");
      return;
    }
    subscript_typegpu_command_encoder_pop_debug_group(this.commandEncoder);
  }

  insertDebugMarker(markerLabel: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandEncoder.insertDebugMarker: GPUCommandEncoder is disposed");
      return;
    }
    subscript_typegpu_command_encoder_insert_debug_marker(this.commandEncoder, markerLabel);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_command_encoder_release(this.commandEncoder);
    this.commandEncoder = nullCommandEncoder;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUComputePassEncoder {
  private disposedValue: boolean = false;

  constructor(public computePassEncoder: SubscriptTypegpuComputePassEncoder) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUComputePassEncoder {
    const result = new GPUComputePassEncoder(nullComputePassEncoder);
    result.disposedValue = true;
    return result;
  }

  setPipeline(pipeline: GPUComputePipeline): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePassEncoder.setPipeline: GPUComputePassEncoder is disposed");
      return;
    }
    if (pipeline.disposed) {
      recordUsageError("GPUComputePassEncoder.setPipeline" + ": GPUComputePipeline is disposed");
      return;
    }
    subscript_typegpu_compute_pass_encoder_set_pipeline(this.computePassEncoder, pipeline.computePipeline);
  }

  dispatchWorkgroups(workgroupCountX: u32, workgroupCountY: u32 = 1, workgroupCountZ: u32 = 1): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePassEncoder.dispatchWorkgroups: GPUComputePassEncoder is disposed");
      return;
    }
    subscript_typegpu_compute_pass_encoder_dispatch_workgroups(this.computePassEncoder, workgroupCountX, workgroupCountY, workgroupCountZ);
  }

  dispatchWorkgroupsIndirect(indirectBuffer: GPUBuffer, indirectOffset: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePassEncoder.dispatchWorkgroupsIndirect: GPUComputePassEncoder is disposed");
      return;
    }
    if (indirectBuffer.disposed) {
      recordUsageError("GPUComputePassEncoder.dispatchWorkgroupsIndirect" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_compute_pass_encoder_dispatch_workgroups_indirect(this.computePassEncoder, indirectBuffer.buffer, indirectOffset);
  }

  end(): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePassEncoder.end: GPUComputePassEncoder is disposed");
      return;
    }
    subscript_typegpu_compute_pass_encoder_end(this.computePassEncoder);
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePassEncoder.label: GPUComputePassEncoder is disposed");
      return;
    }
    subscript_typegpu_compute_pass_encoder_set_label(this.computePassEncoder, value);
  }

  pushDebugGroup(groupLabel: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePassEncoder.pushDebugGroup: GPUComputePassEncoder is disposed");
      return;
    }
    subscript_typegpu_compute_pass_encoder_push_debug_group(this.computePassEncoder, groupLabel);
  }

  popDebugGroup(): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePassEncoder.popDebugGroup: GPUComputePassEncoder is disposed");
      return;
    }
    subscript_typegpu_compute_pass_encoder_pop_debug_group(this.computePassEncoder);
  }

  insertDebugMarker(markerLabel: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePassEncoder.insertDebugMarker: GPUComputePassEncoder is disposed");
      return;
    }
    subscript_typegpu_compute_pass_encoder_insert_debug_marker(this.computePassEncoder, markerLabel);
  }

  setBindGroup(index: u32, bindGroup: GPUBindGroup | null, dynamicOffsets: u32[] = []): void {
    if (this.disposedValue) {
      recordUsageError("GPUComputePassEncoder.setBindGroup: GPUComputePassEncoder is disposed");
      return;
    }
    if (bindGroup != null) {
      if (bindGroup.disposed) {
        recordUsageError("GPUComputePassEncoder.setBindGroup" + ": GPUBindGroup is disposed");
        return;
      }
    }
    subscript_typegpu_compute_pass_encoder_set_bind_group(this.computePassEncoder, index, toNullableSubscriptTypegpuBindGroup(bindGroup), dynamicOffsets);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_compute_pass_encoder_release(this.computePassEncoder);
    this.computePassEncoder = nullComputePassEncoder;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPURenderPassEncoder {
  private disposedValue: boolean = false;

  constructor(public renderPassEncoder: SubscriptTypegpuRenderPassEncoder) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPURenderPassEncoder {
    const result = new GPURenderPassEncoder(nullRenderPassEncoder);
    result.disposedValue = true;
    return result;
  }

  setViewport(x: f32, y: f32, width: f32, height: f32, minDepth: f32, maxDepth: f32): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.setViewport: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_set_viewport(this.renderPassEncoder, x, y, width, height, minDepth, maxDepth);
  }

  setScissorRect(x: u32, y: u32, width: u32, height: u32): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.setScissorRect: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_set_scissor_rect(this.renderPassEncoder, x, y, width, height);
  }

  setBlendConstant(color: GPUColor): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.setBlendConstant: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_set_blend_constant(this.renderPassEncoder, toSubscriptTypegpuColor(color));
  }

  setStencilReference(reference: u32): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.setStencilReference: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_set_stencil_reference(this.renderPassEncoder, reference);
  }

  beginOcclusionQuery(queryIndex: u32): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.beginOcclusionQuery: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_begin_occlusion_query(this.renderPassEncoder, queryIndex);
  }

  endOcclusionQuery(): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.endOcclusionQuery: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_end_occlusion_query(this.renderPassEncoder);
  }

  executeBundles(bundles: GPURenderBundle[]): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.executeBundles: GPURenderPassEncoder is disposed");
      return;
    }
    for (const bundlesItem of bundles) {
      if (bundlesItem.disposed) {
        recordUsageError("GPURenderPassEncoder.executeBundles" + ": GPURenderBundle is disposed");
        return;
      }
    }
    subscript_typegpu_render_pass_encoder_execute_bundles(this.renderPassEncoder, toSubscriptTypegpuRenderBundleArray(bundles));
  }

  end(): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.end: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_end(this.renderPassEncoder);
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.label: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_set_label(this.renderPassEncoder, value);
  }

  pushDebugGroup(groupLabel: string): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.pushDebugGroup: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_push_debug_group(this.renderPassEncoder, groupLabel);
  }

  popDebugGroup(): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.popDebugGroup: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_pop_debug_group(this.renderPassEncoder);
  }

  insertDebugMarker(markerLabel: string): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.insertDebugMarker: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_insert_debug_marker(this.renderPassEncoder, markerLabel);
  }

  setBindGroup(index: u32, bindGroup: GPUBindGroup | null, dynamicOffsets: u32[] = []): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.setBindGroup: GPURenderPassEncoder is disposed");
      return;
    }
    if (bindGroup != null) {
      if (bindGroup.disposed) {
        recordUsageError("GPURenderPassEncoder.setBindGroup" + ": GPUBindGroup is disposed");
        return;
      }
    }
    subscript_typegpu_render_pass_encoder_set_bind_group(this.renderPassEncoder, index, toNullableSubscriptTypegpuBindGroup(bindGroup), dynamicOffsets);
  }

  setPipeline(pipeline: GPURenderPipeline): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.setPipeline: GPURenderPassEncoder is disposed");
      return;
    }
    if (pipeline.disposed) {
      recordUsageError("GPURenderPassEncoder.setPipeline" + ": GPURenderPipeline is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_set_pipeline(this.renderPassEncoder, pipeline.renderPipeline);
  }

  setIndexBuffer(buffer: GPUBuffer, indexFormat: GPUIndexFormat, offset: u64, size: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.setIndexBuffer: GPURenderPassEncoder is disposed");
      return;
    }
    if (buffer.disposed) {
      recordUsageError("GPURenderPassEncoder.setIndexBuffer" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_set_index_buffer(this.renderPassEncoder, buffer.buffer, indexFormat, offset, size);
  }

  setVertexBuffer(slot: u32, buffer: GPUBuffer | null, offset: u64, size: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.setVertexBuffer: GPURenderPassEncoder is disposed");
      return;
    }
    if (buffer != null) {
      if (buffer.disposed) {
        recordUsageError("GPURenderPassEncoder.setVertexBuffer" + ": GPUBuffer is disposed");
        return;
      }
    }
    subscript_typegpu_render_pass_encoder_set_vertex_buffer(this.renderPassEncoder, slot, toNullableSubscriptTypegpuBuffer(buffer), offset, size);
  }

  draw(vertexCount: u32, instanceCount: u32 = 1, firstVertex: u32 = 0, firstInstance: u32 = 0): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.draw: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_draw(this.renderPassEncoder, vertexCount, instanceCount, firstVertex, firstInstance);
  }

  drawIndexed(indexCount: u32, instanceCount: u32 = 1, firstIndex: u32 = 0, baseVertex: i32 = 0, firstInstance: u32 = 0): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.drawIndexed: GPURenderPassEncoder is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_draw_indexed(this.renderPassEncoder, indexCount, instanceCount, firstIndex, baseVertex, firstInstance);
  }

  drawIndirect(indirectBuffer: GPUBuffer, indirectOffset: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.drawIndirect: GPURenderPassEncoder is disposed");
      return;
    }
    if (indirectBuffer.disposed) {
      recordUsageError("GPURenderPassEncoder.drawIndirect" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_draw_indirect(this.renderPassEncoder, indirectBuffer.buffer, indirectOffset);
  }

  drawIndexedIndirect(indirectBuffer: GPUBuffer, indirectOffset: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderPassEncoder.drawIndexedIndirect: GPURenderPassEncoder is disposed");
      return;
    }
    if (indirectBuffer.disposed) {
      recordUsageError("GPURenderPassEncoder.drawIndexedIndirect" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_render_pass_encoder_draw_indexed_indirect(this.renderPassEncoder, indirectBuffer.buffer, indirectOffset);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_render_pass_encoder_release(this.renderPassEncoder);
    this.renderPassEncoder = nullRenderPassEncoder;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUCommandBuffer {
  private disposedValue: boolean = false;

  constructor(public commandBuffer: SubscriptTypegpuCommandBuffer) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUCommandBuffer {
    const result = new GPUCommandBuffer(nullCommandBuffer);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUCommandBuffer.label: GPUCommandBuffer is disposed");
      return;
    }
    subscript_typegpu_command_buffer_set_label(this.commandBuffer, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_command_buffer_release(this.commandBuffer);
    this.commandBuffer = nullCommandBuffer;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPURenderBundleEncoder {
  private disposedValue: boolean = false;

  constructor(public renderBundleEncoder: SubscriptTypegpuRenderBundleEncoder) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPURenderBundleEncoder {
    const result = new GPURenderBundleEncoder(nullRenderBundleEncoder);
    result.disposedValue = true;
    return result;
  }

  finish(descriptor: GPURenderBundleDescriptor | null = null): GPURenderBundle {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.finish: GPURenderBundleEncoder is disposed");
      return GPURenderBundle.disposedResult();
    }
    if (descriptor == null) {
      return new GPURenderBundle(subscript_typegpu_render_bundle_encoder_finish(this.renderBundleEncoder, null));
    }
    return new GPURenderBundle(subscript_typegpu_render_bundle_encoder_finish(this.renderBundleEncoder, toSubscriptTypegpuRenderBundleDescriptor(descriptor)));
  }

  finishDefault(): GPURenderBundle {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.finishDefault: GPURenderBundleEncoder is disposed");
      return GPURenderBundle.disposedResult();
    }
    return new GPURenderBundle(subscript_typegpu_render_bundle_encoder_finish(this.renderBundleEncoder, null));
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.label: GPURenderBundleEncoder is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_set_label(this.renderBundleEncoder, value);
  }

  pushDebugGroup(groupLabel: string): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.pushDebugGroup: GPURenderBundleEncoder is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_push_debug_group(this.renderBundleEncoder, groupLabel);
  }

  popDebugGroup(): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.popDebugGroup: GPURenderBundleEncoder is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_pop_debug_group(this.renderBundleEncoder);
  }

  insertDebugMarker(markerLabel: string): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.insertDebugMarker: GPURenderBundleEncoder is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_insert_debug_marker(this.renderBundleEncoder, markerLabel);
  }

  setBindGroup(index: u32, bindGroup: GPUBindGroup | null, dynamicOffsets: u32[] = []): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.setBindGroup: GPURenderBundleEncoder is disposed");
      return;
    }
    if (bindGroup != null) {
      if (bindGroup.disposed) {
        recordUsageError("GPURenderBundleEncoder.setBindGroup" + ": GPUBindGroup is disposed");
        return;
      }
    }
    subscript_typegpu_render_bundle_encoder_set_bind_group(this.renderBundleEncoder, index, toNullableSubscriptTypegpuBindGroup(bindGroup), dynamicOffsets);
  }

  setPipeline(pipeline: GPURenderPipeline): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.setPipeline: GPURenderBundleEncoder is disposed");
      return;
    }
    if (pipeline.disposed) {
      recordUsageError("GPURenderBundleEncoder.setPipeline" + ": GPURenderPipeline is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_set_pipeline(this.renderBundleEncoder, pipeline.renderPipeline);
  }

  setIndexBuffer(buffer: GPUBuffer, indexFormat: GPUIndexFormat, offset: u64, size: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.setIndexBuffer: GPURenderBundleEncoder is disposed");
      return;
    }
    if (buffer.disposed) {
      recordUsageError("GPURenderBundleEncoder.setIndexBuffer" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_set_index_buffer(this.renderBundleEncoder, buffer.buffer, indexFormat, offset, size);
  }

  setVertexBuffer(slot: u32, buffer: GPUBuffer | null, offset: u64, size: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.setVertexBuffer: GPURenderBundleEncoder is disposed");
      return;
    }
    if (buffer != null) {
      if (buffer.disposed) {
        recordUsageError("GPURenderBundleEncoder.setVertexBuffer" + ": GPUBuffer is disposed");
        return;
      }
    }
    subscript_typegpu_render_bundle_encoder_set_vertex_buffer(this.renderBundleEncoder, slot, toNullableSubscriptTypegpuBuffer(buffer), offset, size);
  }

  draw(vertexCount: u32, instanceCount: u32 = 1, firstVertex: u32 = 0, firstInstance: u32 = 0): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.draw: GPURenderBundleEncoder is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_draw(this.renderBundleEncoder, vertexCount, instanceCount, firstVertex, firstInstance);
  }

  drawIndexed(indexCount: u32, instanceCount: u32 = 1, firstIndex: u32 = 0, baseVertex: i32 = 0, firstInstance: u32 = 0): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.drawIndexed: GPURenderBundleEncoder is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_draw_indexed(this.renderBundleEncoder, indexCount, instanceCount, firstIndex, baseVertex, firstInstance);
  }

  drawIndirect(indirectBuffer: GPUBuffer, indirectOffset: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.drawIndirect: GPURenderBundleEncoder is disposed");
      return;
    }
    if (indirectBuffer.disposed) {
      recordUsageError("GPURenderBundleEncoder.drawIndirect" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_draw_indirect(this.renderBundleEncoder, indirectBuffer.buffer, indirectOffset);
  }

  drawIndexedIndirect(indirectBuffer: GPUBuffer, indirectOffset: u64): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundleEncoder.drawIndexedIndirect: GPURenderBundleEncoder is disposed");
      return;
    }
    if (indirectBuffer.disposed) {
      recordUsageError("GPURenderBundleEncoder.drawIndexedIndirect" + ": GPUBuffer is disposed");
      return;
    }
    subscript_typegpu_render_bundle_encoder_draw_indexed_indirect(this.renderBundleEncoder, indirectBuffer.buffer, indirectOffset);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_render_bundle_encoder_release(this.renderBundleEncoder);
    this.renderBundleEncoder = nullRenderBundleEncoder;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPURenderBundle {
  private disposedValue: boolean = false;

  constructor(public renderBundle: SubscriptTypegpuRenderBundle) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPURenderBundle {
    const result = new GPURenderBundle(nullRenderBundle);
    result.disposedValue = true;
    return result;
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPURenderBundle.label: GPURenderBundle is disposed");
      return;
    }
    subscript_typegpu_render_bundle_set_label(this.renderBundle, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_render_bundle_release(this.renderBundle);
    this.renderBundle = nullRenderBundle;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export class GPUQuerySet {
  private disposedValue: boolean = false;

  constructor(public querySet: SubscriptTypegpuQuerySet) {}

  get disposed(): boolean {
    return this.disposedValue;
  }

  static disposedResult(): GPUQuerySet {
    const result = new GPUQuerySet(nullQuerySet);
    result.disposedValue = true;
    return result;
  }

  destroy(): void {
    if (this.disposedValue) {
      recordUsageError("GPUQuerySet.destroy: GPUQuerySet is disposed");
      return;
    }
    subscript_typegpu_query_set_destroy(this.querySet);
  }

  get type(): GPUQueryType {
    if (this.disposedValue) {
      recordUsageError("GPUQuerySet.type: GPUQuerySet is disposed");
      return "occlusion";
    }
    return subscript_typegpu_query_set_get_type(this.querySet);
  }

  get count(): u32 {
    if (this.disposedValue) {
      recordUsageError("GPUQuerySet.count: GPUQuerySet is disposed");
      return 0;
    }
    return subscript_typegpu_query_set_get_count(this.querySet);
  }

  label(value: string): void {
    if (this.disposedValue) {
      recordUsageError("GPUQuerySet.label: GPUQuerySet is disposed");
      return;
    }
    subscript_typegpu_query_set_set_label(this.querySet, value);
  }

  dispose(): void {
    if (this.disposedValue) return;
    subscript_typegpu_query_set_release(this.querySet);
    this.querySet = nullQuerySet;
    this.disposedValue = true;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

export const gpu: GPU = new GPU(subscript_typegpu_create_instance());
