// program: b41-subpass-typed
// purpose: draw an indexed scene and resolve a transient color through an input attachment
// exercises: PI14, RN13, RN24-RN26
// questions: none

import { bufferResource, createBindGroup, createSubpassRenderPipeline, renderPipelineL } from "./typegpu";
import { gpu, GPUBufferUsage, GPUTextureUsage } from "./webgpu";
import { copyFrag, copyVert, createLayout, drawTiled, extent, indexBuffer, quadPoints, trianglePoints, sceneColors, sceneFrag, sceneVert, vertexBuffer } from "./m41-subpass-scene";
import {
  copy_FRAGMENT_ENTRY, copy_LAYOUT0, copy_LOCATION, copy_VERTEX_ENTRY, copy_VERTEX_LAYOUT0, copy_WGSL,
  scene_FRAGMENT_ENTRY, scene_LAYOUT0, scene_VERTEX_ENTRY, scene_VERTEX_LAYOUT0, scene_WGSL,
} from "./b41-subpass-typed.typegpu";

const scene = renderPipelineL(sceneVert, sceneFrag, {
  format: "rgba8unorm", indexFormat: "uint16",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});
const copy = renderPipelineL(copyVert, copyFrag, { format: "rgba8unorm", location: 1 });

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  if (!gpu.tiled) { print("FAIL tiled support"); return; }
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
  using colors = device.createBuffer({ size: 32, usage: GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_DST });
  device.queue.writeBufferF32(colors, 0, sceneColors);
  using sceneLayout = forward.bindGroupLayout(0);
  using group = createBindGroup(device, sceneLayout, scene_LAYOUT0, [bufferResource(colors)]);
  using quad = vertexBuffer(device, quadPoints);
  using indices = indexBuffer(device);
  using triangle = vertexBuffer(device, trianglePoints);
  using output = device.createTexture({ size: extent, format: "rgba8unorm", usage: GPUTextureUsage.RENDER_ATTACHMENT });
  using outputView = output.createView();
  drawTiled(device, layout, forward, resolve, group, quad, indices, triangle, outputView);
  const error = await device.popErrorScope();
  if (error != null) { print("pipeline:invalid"); print("FAIL"); return; }
  print("pipelines:created");
  print(`scene_VERTEX_LAYOUT0.arrayStride=${scene_VERTEX_LAYOUT0.arrayStride}`);
  print(`copy_LOCATION=${copy_LOCATION}`);
  print(`scene_WGSL_LINES=${scene_WGSL.split("\n").length}`);
  print(`copy_WGSL_LINES=${copy_WGSL.split("\n").length}`);
  print("render:submitted");
  print("validation=null");
  print("PASS");
}
