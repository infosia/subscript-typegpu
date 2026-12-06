// program: x37-live-subpass-typed
// purpose: compare the tiled scene with the same indexed draw and a texture load in two ordinary passes
// exercises: PI14, RN14, RN24-RN26
// questions: none

import { bufferResource, createBindGroup, createRenderPipeline, createSubpassRenderPipeline, renderPipelineL, textureResource, Texture2d } from "./typegpu";
import { Vec2i, Vec4f } from "./typegpu-types";
import { gpu, GPUBufferUsage, GPUMapMode, GPUTextureUsage } from "./webgpu";
import { CopyPoint, Vertex, copyFrag, copyVert, createLayout, drawTiled, extent, indexBuffer, quadPoints, trianglePoints, sceneColors, sceneFrag, sceneVert, vertexBuffer } from "./m41-subpass-scene";
import {
  copy_FRAGMENT_ENTRY, copy_LAYOUT0, copy_VERTEX_ENTRY, copy_VERTEX_LAYOUT0, copy_WGSL,
  scene_FRAGMENT_ENTRY, scene_LAYOUT0, scene_VERTEX_ENTRY, scene_VERTEX_LAYOUT0, scene_WGSL,
  sampled_FRAGMENT_ENTRY, sampled_LAYOUT0, sampled_VERTEX_ENTRY, sampled_VERTEX_LAYOUT0, sampled_WGSL,
} from "./x37-live-subpass-typed.typegpu";

const scene = renderPipelineL(sceneVert, sceneFrag, {
  format: "rgba8unorm", indexFormat: "uint16",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});
const copy = renderPipelineL(copyVert, copyFrag, { format: "rgba8unorm", location: 1 });

class SampledInputs {
  constructor(public source: Texture2d<f32>) {}
}

function sampledVert(res: SampledInputs, vertex: Vertex): CopyPoint {
  return new CopyPoint(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function sampledFrag(res: SampledInputs, input: CopyPoint): Vec4f {
  return res.source.load(new Vec2i(input.position.x as i32, input.position.y as i32), 0);
}

const sampled = renderPipelineL(sampledVert, sampledFrag, { format: "rgba8unorm" });

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  if (!gpu.tiled || !device.hasMultiSubpass()) { print("FAIL tiled support"); return; }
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
  using ordinary = createRenderPipeline(
    device, scene_WGSL, scene_VERTEX_ENTRY, scene_FRAGMENT_ENTRY,
    [scene_LAYOUT0], [scene_VERTEX_LAYOUT0], scene,
  );
  using load = createRenderPipeline(
    device, sampled_WGSL, sampled_VERTEX_ENTRY, sampled_FRAGMENT_ENTRY,
    [sampled_LAYOUT0], [sampled_VERTEX_LAYOUT0], sampled,
  );
  using colors = device.createBuffer({ size: 32, usage: GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_DST });
  device.queue.writeBufferF32(colors, 0, sceneColors);
  using sceneLayout = forward.bindGroupLayout(0);
  using group = createBindGroup(device, sceneLayout, scene_LAYOUT0, [bufferResource(colors)]);
  using quad = vertexBuffer(device, quadPoints);
  using indices = indexBuffer(device);
  using triangle = vertexBuffer(device, trianglePoints);
  const outputUsage = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC;
  using output = device.createTexture({ size: extent, format: "rgba8unorm", usage: outputUsage });
  using outputView = output.createView();
  drawTiled(device, layout, forward, resolve, group, quad, indices, triangle, outputView);
  using color = device.createTexture({ size: extent, format: "rgba8unorm", usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TEXTURE_BINDING });
  using depth = device.createTexture({ size: extent, format: "depth32float", usage: GPUTextureUsage.RENDER_ATTACHMENT });
  using reference = device.createTexture({ size: extent, format: "rgba8unorm", usage: outputUsage });
  using colorView = color.createView();
  using depthView = depth.createView();
  using referenceView = reference.createView();
  using loadLayout = load.bindGroupLayout(0);
  using loadGroup = createBindGroup(device, loadLayout, sampled_LAYOUT0, [textureResource(colorView)]);
  using encoder = device.createCommandEncoder();
  using first = encoder.beginRenderPass({
    colorAttachments: [{ view: colorView, loadOp: "clear", storeOp: "store" }],
    depthStencilAttachment: { view: depthView, depthLoadOp: "clear", depthStoreOp: "discard", depthClearValue: 1 },
  });
  ordinary.bind(first, [group], [quad]);
  ordinary.setIndexBuffer(first, indices);
  first.drawIndexed(6, 2);
  first.end();
  using second = encoder.beginRenderPass({
    colorAttachments: [{ view: referenceView, loadOp: "clear", storeOp: "store" }],
  });
  load.bind(second, [loadGroup], [triangle]);
  second.draw(3);
  second.end();

  const rowBytes = extent.width * 4;
  const imageBytes = rowBytes * extent.height;
  const byteCount = (2 * imageBytes) as u64;
  using readback = device.createBuffer({ size: byteCount, usage: GPUBufferUsage.COPY_DST + GPUBufferUsage.MAP_READ });
  encoder.copyTextureToBuffer({ texture: output }, { buffer: readback, bytesPerRow: rowBytes, rowsPerImage: extent.height }, extent);
  encoder.copyTextureToBuffer({ texture: reference }, { buffer: readback, bytesPerRow: rowBytes, rowsPerImage: extent.height, offset: imageBytes as u64 }, extent);
  using command = encoder.finish();
  device.queue.submit([command]);
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }
  if (!await readback.mapAsync(GPUMapMode.READ, 0, byteCount)) { print("FAIL map"); return; }
  const bytes = readback.readMappedRange(0, byteCount);
  readback.unmap();
  if (bytes.length != (byteCount as i32)) { print("FAIL readback length"); return; }
  for (let i: i32 = 0; i < (imageBytes as i32); i++) {
    if (bytes[i] != bytes[(imageBytes as i32) + i]) { print(`FAIL byte=${i}`); return; }
  }
  // The near red quad wins the overlap. Only the second instance covers pixel 40.
  if (bytes[28 * 4] != 255 || bytes[40 * 4 + 1] != 255) { print("FAIL scene colors"); return; }
  print("equal=true");
  print("PASS");
}
