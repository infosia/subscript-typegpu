// program: x49-live-sample-grad
// purpose: compare implicit and explicit gradients on a receding plane
// exercises: K37, K40, PI14, TX22, TX23
// questions: none

import { Sampler, Texture2d, Uniform, createRenderPipeline, dpdx, dpdy, renderPipelineL } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
import { GPUBufferUsage, GPUExtent3D, GPUMapMode, GPUQueue, GPUTexture, GPUTextureUsage, gpu } from "./webgpu";
import {
  Vertex_STRIDE, createPlaneBindGroup0, createMaterialResources,
  plane_FRAGMENT_ENTRY, plane_LAYOUT0, plane_VERTEX_ENTRY, plane_VERTEX_LAYOUT0, plane_WGSL,
} from "./x49-live-sample-grad.typegpu";

const WIDTH: u32 = 256;
const HEIGHT: u32 = 256;
const ROW_BYTES: u32 = WIDTH * 4;
const IMAGE_BYTES: u32 = ROW_BYTES * HEIGHT;
const TEXTURE_SIZE: u32 = 64;
const MIP_COUNT: u32 = 7;
const MIP_STEP: u8 = 16;
// One mip level step is MIP_STEP, and the tolerance is a quarter of it.
const GRADIENT_TOLERANCE: i32 = (MIP_STEP as i32) / 4;

@ValueType
class Vertex {
  constructor(public point: Vec4f, public uv: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f, public uv: Vec2f) {}
}

class Material {
  constructor(public color: Texture2d<f32>, public filter: Sampler, public mode: Uniform<u32>) {}
}

function sampleColor(color: Texture2d<f32>, filter: Sampler, uv: Vec2f, dx: Vec2f, dy: Vec2f): Vec4f {
  return color.sampleGrad(filter, uv, dx, dy);
}

function vertex(res: Material, value: Vertex): Varyings {
  return new Varyings(value.point, value.uv);
}

function fragment(res: Material, value: Varyings): Vec4f {
  const uv = value.uv;
  if (res.mode.$ == 0) {
    return res.color.sample(res.filter, uv);
  }
  const scale: f32 = res.mode.$ == 2 ? 4.0 : 1.0;
  const dx = dpdx(uv).scale(scale);
  const dy = dpdy(uv).scale(scale);
  if (uv.x > 32.0) {
    return sampleColor(res.color, res.filter, uv, dx, dy);
  }
  // A full repeat gives the same sample on this side of the branch.
  return sampleColor(res.color, res.filter, uv.add(new Vec2f(1.0, 0.0)), dx, dy);
}

const plane = renderPipelineL(vertex, fragment, { format: "rgba8unorm" });

function uploadMips(queue: GPUQueue, source: GPUTexture): void {
  const rowBytes = TEXTURE_SIZE * 4;
  let size = TEXTURE_SIZE;
  for (let level: u32 = 0; level < MIP_COUNT; level += 1) {
    const bytes: u8[] = [];
    const red = (level * (MIP_STEP as u32)) as u8;
    for (let i: u32 = 0; i < size * TEXTURE_SIZE; i += 1) {
      bytes.push(red);
      bytes.push(0);
      bytes.push(0);
      bytes.push(255);
    }
    queue.writeTexture(
      { texture: source, mipLevel: level }, bytes,
      { bytesPerRow: rowBytes, rowsPerImage: size }, { width: size, height: size },
    );
    size /= 2;
  }
}

function checkPixels(bytes: u8[]): boolean {
  let largestDifference: i32 = 0;
  let largestScaledDifference: i32 = 0;
  let changedPixels: u32 = 0;
  let coarsePixels: u32 = 0;
  for (let pixel: u32 = 0; pixel < WIDTH * HEIGHT; pixel += 1) {
    const start = pixel * 4;
    let changed = false;
    if (bytes[start as i32] >= MIP_STEP) coarsePixels += 1;
    for (let channel: u32 = 0; channel < 4; channel += 1) {
      const offset = start + channel;
      const implicit = bytes[offset as i32] as i32;
      const explicit = bytes[(IMAGE_BYTES + offset) as i32] as i32;
      const scaled = bytes[(2 * IMAGE_BYTES + offset) as i32] as i32;
      const delta = implicit >= explicit ? implicit - explicit : explicit - implicit;
      if (delta > largestDifference) largestDifference = delta;
      const scaledDelta = implicit >= scaled ? implicit - scaled : scaled - implicit;
      if (scaledDelta > largestScaledDifference) largestScaledDifference = scaledDelta;
      if (scaledDelta != 0) changed = true;
    }
    if (changed) changedPixels += 1;
  }
  print(`largestDifference=${largestDifference}`);
  print(`largestScaledDifference=${largestScaledDifference}`);
  print(`changedPixels=${changedPixels}`);
  if (coarsePixels <= WIDTH * HEIGHT / 2) { print("FAIL mip coverage"); return false; }
  return largestDifference <= GRADIENT_TOLERANCE && changedPixels >= WIDTH * HEIGHT / 4;
}

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  const queue = device.queue;

  device.pushErrorScope("validation");
  using pipeline = createRenderPipeline(
    device, plane_WGSL, plane_VERTEX_ENTRY, plane_FRAGMENT_ENTRY, [plane_LAYOUT0], [plane_VERTEX_LAYOUT0], plane,
  );
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }

  using source = device.createTexture({
    size: { width: TEXTURE_SIZE, height: TEXTURE_SIZE }, mipLevelCount: MIP_COUNT,
    format: "rgba8unorm", usage: GPUTextureUsage.TEXTURE_BINDING + GPUTextureUsage.COPY_DST,
  });
  uploadMips(queue, source);
  using sourceView = source.createView();
  using filter = device.createSampler({
    minFilter: "linear", magFilter: "linear", mipmapFilter: "linear", maxAnisotropy: 8,
    addressModeU: "repeat", addressModeV: "repeat",
  });
  using mode = device.createBuffer({ size: 4, usage: GPUBufferUsage.UNIFORM + GPUBufferUsage.COPY_DST });
  using group = createPlaneBindGroup0(device, pipeline, createMaterialResources(sourceView, filter, mode));

  // The far edge has four times the clip W of the near edge.
  const nearLeft = new Vertex(new Vec4f(-4.25, -1.0625, 0.25, 1.0), new Vec2f(0.0, 64.0));
  const nearRight = new Vertex(new Vec4f(4.25, -1.0625, 0.25, 1.0), new Vec2f(64.0, 64.0));
  const farLeft = new Vertex(new Vec4f(-4.25, 4.25, 3.0, 4.0), new Vec2f(0.0, 0.0));
  const farRight = new Vertex(new Vec4f(4.25, 4.25, 3.0, 4.0), new Vec2f(64.0, 0.0));
  const points: FixedArray<Vertex, 6> = [nearLeft, nearRight, farLeft, farLeft, nearRight, farRight];
  using vertices = device.createBuffer({
    size: (Vertex_STRIDE as u64) * 6, usage: GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST,
  });
  queue.writeBuffer(vertices, 0, Context.bytesOf<FixedArray<Vertex, 6>>(points));

  const extent: GPUExtent3D = { width: WIDTH, height: HEIGHT };
  const byteCount = (3 * IMAGE_BYTES) as u64;
  using readback = device.createBuffer({ size: byteCount, usage: GPUBufferUsage.COPY_DST + GPUBufferUsage.MAP_READ });
  for (let draw: u32 = 0; draw < 3; draw += 1) {
    queue.writeBuffer(mode, 0, Context.bytesOf<u32>(draw));
    using target = device.createTexture({
      size: extent, format: plane.format, usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC,
    });
    using view = target.createView();
    using encoder = device.createCommandEncoderDefault();
    using pass = encoder.beginRenderPass({ colorAttachments: [{ view, loadOp: "clear", storeOp: "store" }] });
    pipeline.bind(pass, [group], [vertices]);
    pass.draw(6);
    pass.end();
    encoder.copyTextureToBuffer({ texture: target }, {
      buffer: readback, bytesPerRow: ROW_BYTES, rowsPerImage: HEIGHT, offset: (draw * IMAGE_BYTES) as u64,
    }, extent);
    using command = encoder.finishDefault();
    queue.submit([command]);
  }

  if (!await queue.onSubmittedWorkDone()) { print("FAIL submit"); return; }
  const submitError = device.nextUncapturedError();
  if (submitError != null) { print(`FAIL ${submitError.message.split("\n")[0]}`); return; }
  if (!await readback.mapAsync(GPUMapMode.READ, 0, byteCount)) { print("FAIL map"); return; }
  const bytes = readback.readMappedRange(0, byteCount);
  readback.unmap();
  if (bytes.length != byteCount as i32) { print("FAIL readback length"); return; }
  if (!checkPixels(bytes)) { print("FAIL pixels"); return; }
  print("PASS");
}
