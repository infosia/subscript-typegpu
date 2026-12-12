// program: x43-live-depth-only
// purpose: read a depth-only ramp and verify the effect of depth bias
// exercises: PI14, RN22, RN27, RN28, TX16
// questions: none

import {
  Buffer,
  ComputeInvocation,
  MutStorage,
  TextureDepth2d,
  VertexInvocation,
  computePipeline,
  createBuffer,
  createComputePipeline,
  createRenderPipeline,
  renderPipelineDepth,
} from "./typegpu";
import { Vec2i, Vec4f } from "./typegpu-types";
import { GPUBufferUsage, GPUMapMode, GPUQueue, GPUTextureUsage, gpu } from "./webgpu";
import {
  Vertex_STRIDE,
  biased_FRAGMENT_ENTRY,
  biased_VERTEX_ENTRY,
  biased_VERTEX_LAYOUT0,
  biased_WGSL,
  createReadDepthBindGroup0,
  createReadDepthLayoutResources,
  ramp_FRAGMENT_ENTRY,
  ramp_VERTEX_ENTRY,
  ramp_VERTEX_LAYOUT0,
  ramp_WGSL,
  readDepth_ENTRY,
  readDepth_LAYOUT0,
  readDepth_WGSL,
  readDepth_WORKGROUP_X,
  readDepth_WORKGROUP_Y,
  readDepth_WORKGROUP_Z,
} from "./x43-live-depth-only.typegpu";

const WIDTH: u32 = 4;
const HEIGHT: u32 = 3;
const FLAT_DEPTH: f32 = 0.5;
const BIAS_MIN: f32 = 1e-5;
const BIAS_BOUND: f32 = 0.001;

@ValueType
class Vertex {
  constructor(public point: Vec4f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

class ReadDepthLayout {
  constructor(public source: TextureDepth2d, public values: MutStorage<f32>) {}
}

function vertex(value: Vertex, ctx: VertexInvocation): Varyings {
  return new Varyings(value.point);
}

const ramp = renderPipelineDepth(vertex, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});

const biased = renderPipelineDepth(vertex, {
  format: "rgba8unorm",
  depthStencil: {
    format: "depth32float", depthWriteEnabled: true, depthCompare: "less", depthBias: 1000,
  },
});

function loadDepth(res: ReadDepthLayout, ctx: ComputeInvocation): void {
  const x = ctx.globalId.x;
  const y = ctx.globalId.y;
  res.values[y * WIDTH + x] = res.source.load(new Vec2i(x as i32, y as i32), 0);
}

const readDepth = computePipeline(loadDepth, { name: "readDepth", workgroupSize: [1, 1, 1] });

function writeQuad(
  buffer: Buffer<Vertex>, queue: GPUQueue, index: u32, left: f32, right: f32, depth: f32,
): void {
  const bottomLeft = new Vertex(new Vec4f(left, -1.0, depth, 1.0));
  const bottomRight = new Vertex(new Vec4f(right, -1.0, depth, 1.0));
  const topLeft = new Vertex(new Vec4f(left, 1.0, depth, 1.0));
  const topRight = new Vertex(new Vec4f(right, 1.0, depth, 1.0));
  const vertices: FixedArray<Vertex, 6> = [bottomLeft, bottomRight, topLeft, topLeft, bottomRight, topRight];
  buffer.write(queue, index * 6, Context.bytesOf<FixedArray<Vertex, 6>>(vertices));
}

function checkDepths(actual: FixedArray<f32, 12>, depths: f32[]): boolean {
  const width: i32 = WIDTH as i32;
  for (let x: i32 = 0; x < width; x += 1) {
    if (actual[x] != depths[x]) {
      print(`FAIL ramp x=${x} expected=${depths[x]} got=${actual[x]}`);
      return false;
    }
    const unbiasedDepth = actual[width + x];
    const biasedDepth = actual[width * 2 + x];
    const delta = biasedDepth - unbiasedDepth;
    if (unbiasedDepth != FLAT_DEPTH || !(BIAS_MIN < delta && delta < BIAS_BOUND)) {
      print(`FAIL depth bias x=${x}`);
      return false;
    }
  }
  return true;
}

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  const depths: f32[] = [0.125, 0.375, 0.625, 0.875];
  const byteCount: u64 = (WIDTH * HEIGHT * 4) as u64;

  device.pushErrorScope("validation");
  using vertices: Buffer<Vertex> = createBuffer(
    device, Vertex_STRIDE, (WIDTH + 1) * 6, GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "x43-vertices",
  );
  using depth = device.createTexture({
    size: { width: WIDTH, height: HEIGHT }, format: "depth32float",
    usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TEXTURE_BINDING,
  });
  using depthView = depth.createView();
  using values = device.createBuffer({
    size: byteCount, usage: GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_SRC,
  });
  using readback = device.createBuffer({
    size: byteCount, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST,
  });
  using rampPipeline = createRenderPipeline(
    device, ramp_WGSL, ramp_VERTEX_ENTRY, ramp_FRAGMENT_ENTRY, [], [ramp_VERTEX_LAYOUT0], ramp,
  );
  using biasedPipeline = createRenderPipeline(
    device, biased_WGSL, biased_VERTEX_ENTRY, biased_FRAGMENT_ENTRY, [], [biased_VERTEX_LAYOUT0], biased,
  );
  using readPipeline = createComputePipeline(
    device, readDepth_WGSL, readDepth_ENTRY, [readDepth_LAYOUT0],
    [readDepth_WORKGROUP_X, readDepth_WORKGROUP_Y, readDepth_WORKGROUP_Z],
  );
  using group = createReadDepthBindGroup0(device, readPipeline, createReadDepthLayoutResources(depthView, values));

  const queue = device.queue;
  for (let x: u32 = 0; x < WIDTH; x += 1) {
    const left: f32 = (x as f32) * 0.5 - 1.0;
    writeQuad(vertices, queue, x, left, left + 0.5, depths[x as i32]);
  }
  writeQuad(vertices, queue, WIDTH, -1.0, 1.0, FLAT_DEPTH);

  using encoder = device.createCommandEncoderDefault();
  using pass = encoder.beginRenderPass({
    colorAttachments: [],
    depthStencilAttachment: {
      view: depthView, depthClearValue: 1.0, depthLoadOp: "clear", depthStoreOp: "store",
    },
  });
  rampPipeline.bind(pass, [], [vertices.handle()]);
  pass.setViewport(0.0, 0.0, WIDTH as f32, 1.0, 0.0, 1.0);
  pass.draw(WIDTH * 6);
  pass.setViewport(0.0, 1.0, WIDTH as f32, 1.0, 0.0, 1.0);
  pass.draw(6, 1, WIDTH * 6);
  biasedPipeline.bind(pass, [], [vertices.handle()]);
  pass.setViewport(0.0, 2.0, WIDTH as f32, 1.0, 0.0, 1.0);
  pass.draw(6, 1, WIDTH * 6);
  pass.end();

  readPipeline.dispatchThreads(encoder, [group], WIDTH, HEIGHT, 1);
  encoder.copyBufferToBuffer(values, 0, readback, 0, byteCount);
  using command = encoder.finishDefault();
  queue.submit([command]);
  const validationError = await device.popErrorScope();
  if (validationError != null) {
    print(`FAIL validation ${validationError.message.split("\n")[0]}`);
    return;
  }
  print("validation=null");

  if (!await queue.onSubmittedWorkDone()) { print("FAIL submit"); return; }
  if (!await readback.mapAsync(GPUMapMode.READ, 0, byteCount)) { print("FAIL map"); return; }
  const actual = Context.fromBytes<FixedArray<f32, 12>>(readback.readMappedRange(0, byteCount), 0);
  readback.unmap();
  if (!checkDepths(actual, depths)) return;
  print("ramp:exact");
  print("depth bias: 1e-5 < delta < 0.001");
  print("PASS");
}
