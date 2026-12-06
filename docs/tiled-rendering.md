# Typed subpasses

A tiled pass can keep an intermediate color on the GPU tile. One subpass writes the color. The next subpass reads the same pixel.

## Discover support

Build yawgpu at `80e3c63` with the `metal` and `tiled` features and Tint support.
Set `SUBSCRIPT_TYPEGPU_BACKEND_LIB` to that library.
`gpu.tiled` is true if the library exports all tiled entry points.
`adapter.hasMultiSubpass()` reports adapter support. `adapter.tiledCapabilities()` supplies the subpass and input attachment limits.
The harness and window host request the feature on supported adapters.
Check device support before you select the tiled path.

```ts program=programs/x37-live-subpass-typed.ts
  if (!gpu.tiled || !device.hasMultiSubpass()) { print("FAIL tiled support"); return; }
```

## Describe the attachments

Slot 0 holds the intermediate color. Slot 1 holds the output. Only subpass 0 uses depth.
The dependency makes the first color available to the second subpass.

```ts program=programs/m41-subpass-scene.ts
export function createLayout(device: GPUDevice): GPUSubpassPassLayout {
  return device.createSubpassPassLayout({
    colorAttachments: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }],
    depthStencilAttachment: { format: "depth32float" },
    subpasses: [
      { colorAttachmentIndices: [0], usesDepthStencil: true },
      { colorAttachmentIndices: [1], inputAttachments: [{ group: 0, binding: 0, sourceSubpass: 0, sourceAttachment: 0 }] },
    ],
    dependencies: [{ srcSubpass: 0, dstSubpass: 1, dependencyType: "color-to-input", byRegion: true }],
  });
}
```

## Declare the input and output

Use `InputAttachment<f32>` in a fragment layout. Its `load()` method returns a `Vec4f` for the current pixel.
The order of the `InputAttachment` fields in a layout class gives each field its `@input_attachment_index`, from 0.
Other fields consume no input attachment index.

```ts program=programs/m41-subpass-scene.ts
export class CopyInputs {
  constructor(public source: InputAttachment<f32>) {}
}
```

```ts program=programs/m41-subpass-scene.ts
export function copyFrag(res: CopyInputs): Vec4f {
  return res.source.load();
}
```

The generator emits the input attachment enable directive and a fragment-visible layout entry with sample type `float`.
Omit each input attachment from the resources passed to `createBindGroup`.
If a group contains only input attachments, pass no bind group for it.

Set `location` to the first global color slot that the fragment writes. Its default is zero.
A class result uses consecutive slots in field order. List only the targets that the subpass writes.
An ordinary pipeline requires location zero. A nonzero location traps with RN24.

```ts program=programs/b41-subpass-typed.ts
const scene = renderPipelineL(sceneVert, sceneFrag, {
  format: "rgba8unorm", indexFormat: "uint16",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});
const copy = renderPipelineL(copyVert, copyFrag, { format: "rgba8unorm", location: 1 });
```

## Create the pipelines and draw

Pass the same layout to both pipeline constructors. Select the subpass with the index after the layout.
Keep shader and pipeline creation inside a validation error scope.

```ts program=programs/b41-subpass-typed.ts
  device.pushErrorScope("validation");
  using layout = createLayout(device);
  using forward = createSubpassRenderPipeline(
    device, layout, 0, scene_WGSL, scene_VERTEX_ENTRY, scene_FRAGMENT_ENTRY,
    [scene_LAYOUT0], [scene_VERTEX_LAYOUT0], scene,
  );
  using resolve = createSubpassRenderPipeline(
    device, layout, 1, copy_WGSL, copy_VERTEX_ENTRY, copy_FRAGMENT_ENTRY,
    [copy_LAYOUT0], [copy_VERTEX_LAYOUT0], copy,
  );
```

Create the intermediate color and depth textures with transient attachment usage. Store the output color for readback.
Begin the tiled pass as the first command on its encoder.
Use `bindSubpass` and `setIndexBufferSubpass` with this encoder.

```ts program=programs/m41-subpass-scene.ts
  const transient = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TRANSIENT_ATTACHMENT;
  using color = device.createTexture({ size: extent, format: "rgba8unorm", usage: transient });
  using depth = device.createTexture({ size: extent, format: "depth32float", usage: transient });
  using colorView = color.createView();
  using depthView = depth.createView();
  using encoder = device.createCommandEncoder();
  using pass = encoder.beginSubpassRenderPass({
    passLayout: layout, extent,
    colorAttachments: [
      { view: colorView, loadOp: "clear", storeOp: "discard" },
      { view: output, loadOp: "clear", storeOp: "store" },
    ],
    depthStencilAttachment: { view: depthView, depthLoadOp: "clear", depthStoreOp: "discard", depthClearValue: 1 },
  });
  forward.bindSubpass(pass, [sceneGroup], [quad]);
  forward.setIndexBufferSubpass(pass, indices);
  pass.drawIndexed(6, 2);
  pass.nextSubpass();
  resolve.bindSubpass(pass, [], [triangle]);
  pass.draw(3);
  pass.end();
  using command = encoder.finish();
  device.queue.submit([command]);
```

The live example compares the output bytes with two ordinary passes in `programs/x37-live-subpass-typed.ts`.
For a fragment with two outputs and two input attachments, see `programs/x38-live-subpass-outputs.ts`.
