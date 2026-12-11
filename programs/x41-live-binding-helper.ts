// program: x41-live-binding-helper
// purpose: compare pixels shaded by one binding helper in portable and tiled passes
// exercises: K37, PI14, RN24-RN26
// questions: none

import {
  bufferResource, createBindGroup, createRenderPipeline, createSubpassRenderPipeline,
  InputAttachment, renderPipeline, renderPipelineL, Storage, textureResource, Texture2d, Uniform,
} from "./typegpu";
import { Vec2f, Vec2i, Vec4f } from "./typegpu-types";
import { gpu, GPUBufferUsage, GPUExtent3D, GPUMapMode, GPUTextureUsage } from "./webgpu";
import {
  Light_STRIDE, LightCount_STRIDE,
  portable_FRAGMENT_ENTRY, portable_LAYOUT0, portable_VERTEX_ENTRY, portable_VERTEX_LAYOUT0, portable_WGSL,
  source_FRAGMENT_ENTRY, source_VERTEX_ENTRY, source_VERTEX_LAYOUT0, source_WGSL,
  tiled_FRAGMENT_ENTRY, tiled_LAYOUT0, tiled_VERTEX_ENTRY, tiled_VERTEX_LAYOUT0, tiled_WGSL,
} from "./x41-live-binding-helper.typegpu";

@ValueType
class Light {
  constructor(public intensity: f32) {}
}

@ValueType
class LightCount {
  constructor(public count: u32) {}
}

@ValueType
class Vertex {
  constructor(public point: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

class PortableInputs {
  constructor(public source: Texture2d<f32>, public lights: Storage<Light>, public lightCount: Uniform<LightCount>) {}
}

class TiledInputs {
  constructor(public source: InputAttachment<f32>, public lights: Storage<Light>, public lightCount: Uniform<LightCount>) {}
}

function shade(color: Vec4f, lights: Storage<Light>, lightCount: Uniform<LightCount>): Vec4f {
  let intensity: f32 = 0.0;
  for (let i: u32 = 0; i < lightCount.$.count; i += 1) {
    intensity += lights[i].intensity;
  }
  return new Vec4f(color.x * intensity, color.y * intensity, color.z * intensity, color.w);
}

function sourceVertex(vertex: Vertex): Varyings {
  return new Varyings(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function sourceFragment(input: Varyings): Vec4f {
  if (input.position.x < 32.0) return new Vec4f(1.0, 0.0, 0.0, 1.0);
  return new Vec4f(0.0, 1.0, 0.0, 1.0);
}

function portableVertex(res: PortableInputs, vertex: Vertex): Varyings {
  return sourceVertex(vertex);
}

function portableFragment(res: PortableInputs, input: Varyings): Vec4f {
  const color = res.source.load(new Vec2i(input.position.x as i32, input.position.y as i32), 0);
  return shade(color, res.lights, res.lightCount);
}

function tiledVertex(res: TiledInputs, vertex: Vertex): Varyings {
  return sourceVertex(vertex);
}

function tiledFragment(res: TiledInputs): Vec4f {
  return shade(res.source.load(), res.lights, res.lightCount);
}

const source = renderPipeline(sourceVertex, sourceFragment, { format: "rgba8unorm" });
const portable = renderPipelineL(portableVertex, portableFragment, { format: "rgba8unorm" });
const tiled = renderPipelineL(tiledVertex, tiledFragment, { format: "rgba8unorm", location: 1 });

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
  using layout = device.createSubpassPassLayout({
    colorAttachments: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }],
    subpasses: [
      { colorAttachmentIndices: [0] },
      { colorAttachmentIndices: [1], inputAttachments: [{ group: 0, binding: 0, sourceSubpass: 0, sourceAttachment: 0 }] },
    ],
    dependencies: [{ srcSubpass: 0, dstSubpass: 1, dependencyType: "color-to-input", byRegion: true }],
  });
  using tiledSource = createSubpassRenderPipeline(
    device, layout, 0, source_WGSL, source_VERTEX_ENTRY, source_FRAGMENT_ENTRY,
    [], [source_VERTEX_LAYOUT0], source,
  );
  using tiledShade = createSubpassRenderPipeline(
    device, layout, 1, tiled_WGSL, tiled_VERTEX_ENTRY, tiled_FRAGMENT_ENTRY,
    [tiled_LAYOUT0], [tiled_VERTEX_LAYOUT0], tiled,
  );
  using portableSource = createRenderPipeline(
    device, source_WGSL, source_VERTEX_ENTRY, source_FRAGMENT_ENTRY, [], [source_VERTEX_LAYOUT0], source,
  );
  using portableShade = createRenderPipeline(
    device, portable_WGSL, portable_VERTEX_ENTRY, portable_FRAGMENT_ENTRY,
    [portable_LAYOUT0], [portable_VERTEX_LAYOUT0], portable,
  );

  const intensities: f32[] = [0.0625, 0.1875, 0.375];
  const count = intensities.length as u32;
  using lights = device.createBuffer({ size: (Light_STRIDE * count) as u64, usage: GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_DST });
  using lightCount = device.createBuffer({ size: LightCount_STRIDE as u64, usage: GPUBufferUsage.UNIFORM + GPUBufferUsage.COPY_DST });
  device.queue.writeBufferF32(lights, 0, intensities);
  device.queue.writeBuffer(lightCount, 0, Context.bytesOf<LightCount>(new LightCount(count)));
  const points: f32[] = [-1.0, -3.0, -1.0, 1.0, 3.0, 1.0];
  using triangle = device.createBuffer({ size: (points.length * 4) as u64, usage: GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST });
  device.queue.writeBufferF32(triangle, 0, points);

  const extent: GPUExtent3D = { width: 64, height: 2 };
  const outputUsage = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC;
  const transient = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TRANSIENT_ATTACHMENT;
  const sampled = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TEXTURE_BINDING;
  using tiledColor = device.createTexture({ size: extent, format: "rgba8unorm", usage: transient });
  using portableColor = device.createTexture({ size: extent, format: "rgba8unorm", usage: sampled });
  using tiledOutput = device.createTexture({ size: extent, format: "rgba8unorm", usage: outputUsage });
  using portableOutput = device.createTexture({ size: extent, format: "rgba8unorm", usage: outputUsage });
  using tiledColorView = tiledColor.createView();
  using portableColorView = portableColor.createView();
  using tiledOutputView = tiledOutput.createView();
  using portableOutputView = portableOutput.createView();
  using tiledLayout = tiledShade.bindGroupLayout(0);
  using tiledGroup = createBindGroup(device, tiledLayout, tiled_LAYOUT0, [bufferResource(lights), bufferResource(lightCount)]);
  using portableLayout = portableShade.bindGroupLayout(0);
  using portableGroup = createBindGroup(device, portableLayout, portable_LAYOUT0, [
    textureResource(portableColorView), bufferResource(lights), bufferResource(lightCount),
  ]);

  using encoder = device.createCommandEncoder();
  using tiledPass = encoder.beginSubpassRenderPass({
    passLayout: layout, extent,
    colorAttachments: [
      { view: tiledColorView, loadOp: "clear", storeOp: "discard" },
      { view: tiledOutputView, loadOp: "clear", storeOp: "store" },
    ],
  });
  tiledSource.bindSubpass(tiledPass, [], [triangle]);
  tiledPass.draw(3);
  tiledPass.nextSubpass();
  tiledShade.bindSubpass(tiledPass, [tiledGroup], [triangle]);
  tiledPass.draw(3);
  tiledPass.end();

  using first = encoder.beginRenderPass({
    colorAttachments: [{ view: portableColorView, loadOp: "clear", storeOp: "store" }],
  });
  portableSource.bind(first, [], [triangle]);
  first.draw(3);
  first.end();
  using second = encoder.beginRenderPass({
    colorAttachments: [{ view: portableOutputView, loadOp: "clear", storeOp: "store" }],
  });
  portableShade.bind(second, [portableGroup], [triangle]);
  second.draw(3);
  second.end();

  const rowBytes = extent.width * 4;
  const imageBytes = rowBytes * extent.height;
  const byteCount = (2 * imageBytes) as u64;
  using readback = device.createBuffer({ size: byteCount, usage: GPUBufferUsage.COPY_DST + GPUBufferUsage.MAP_READ });
  encoder.copyTextureToBuffer({ texture: tiledOutput }, { buffer: readback, bytesPerRow: rowBytes, rowsPerImage: extent.height }, extent);
  encoder.copyTextureToBuffer({ texture: portableOutput }, { buffer: readback, bytesPerRow: rowBytes, rowsPerImage: extent.height, offset: imageBytes as u64 }, extent);
  using command = encoder.finish();
  device.queue.submit([command]);
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }
  if (!await readback.mapAsync(GPUMapMode.READ, 0, byteCount)) { print("FAIL map"); return; }
  const bytes = readback.readMappedRange(0, byteCount);
  readback.unmap();
  if (bytes.length != (byteCount as i32)) { print("FAIL readback length"); return; }
  for (let i: i32 = 0; i < (imageBytes as i32); i++) {
    const portableByte = bytes[(imageBytes as i32) + i];
    if (bytes[i] != portableByte) {
      print("equal=false");
      print(`FAIL byte=${i} tiled=${bytes[i]} portable=${portableByte}`);
      return;
    }
  }
  print("equal=true");
  // The three lights sum to 0.625, which is 159 in the active color channel.
  const right = 32 * 4;
  if (bytes[0] != 159 || bytes[1] != 0 || bytes[3] != 255 ||
      bytes[right] != 0 || bytes[right + 1] != 159 || bytes[right + 3] != 255) {
    print("FAIL shaded colors");
    return;
  }
  print("PASS");
}
