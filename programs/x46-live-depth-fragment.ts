// program: x46-live-depth-fragment
// purpose: verify that an opacity cut preserves clear depth in a depth-only pass
// exercises: K38, PI14, RN29, RN30, TX16
// questions: none

import {
  Buffer, ComputeInvocation, MutStorage, Sampler, Texture2d, TextureDepth2d,
  computePipeline, createBuffer, createComputePipeline, createRenderPipeline, discard,
  renderPipelineDepthFragmentL, writeTexturePixels,
} from "./typegpu";
import { Vec2f, Vec2i, Vec4f } from "./typegpu-types";
import { GPUBufferUsage, GPUMapMode, GPUTextureUsage, gpu } from "./webgpu";
import {
  Vertex_STRIDE, createOpacityLayoutResources, createQuadBindGroup0,
  createReadDepthBindGroup0, createReadDepthLayoutResources,
  quad_FRAGMENT_ENTRY, quad_LAYOUT0, quad_VERTEX_ENTRY, quad_VERTEX_LAYOUT0, quad_WGSL,
  readDepth_ENTRY, readDepth_LAYOUT0, readDepth_WGSL,
  readDepth_WORKGROUP_X, readDepth_WORKGROUP_Y, readDepth_WORKGROUP_Z,
} from "./x46-live-depth-fragment.typegpu";

const WIDTH: u32 = 4;
const HEIGHT: u32 = 2;
const QUAD_DEPTH: f32 = 0.25;

@ValueType
class Vertex {
  constructor(public point: Vec4f, public uv: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f, public uv: Vec2f) {}
}

class OpacityLayout {
  constructor(public opacity: Texture2d<f32>, public nearest: Sampler) {}
}

class ReadDepthLayout {
  constructor(public source: TextureDepth2d, public values: MutStorage<f32>) {}
}

function vertex(res: OpacityLayout, value: Vertex): Varyings {
  return new Varyings(value.point, value.uv);
}

function fragment(res: OpacityLayout, input: Varyings): void {
  if (res.opacity.sampleLevel(res.nearest, input.uv, 0.0).x < 0.5) {
    discard();
  }
}

const quad = renderPipelineDepthFragmentL(vertex, fragment, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});

function loadDepth(res: ReadDepthLayout, ctx: ComputeInvocation): void {
  const x = ctx.globalId.x;
  const y = ctx.globalId.y;
  res.values[y * WIDTH + x] = res.source.load(new Vec2i(x as i32, y as i32), 0);
}

const readDepth = computePipeline(loadDepth, { name: "readDepth", workgroupSize: [1, 1, 1] });

function checkDepths(depths: FixedArray<f32, 8>): boolean {
  for (let y: u32 = 0; y < HEIGHT; y += 1) {
    for (let x: u32 = 0; x < WIDTH; x += 1) {
      const expected: f32 = x < WIDTH / 2 ? 1.0 : QUAD_DEPTH;
      const actual = depths[(y * WIDTH + x) as i32];
      if (actual != expected) {
        print(`FAIL depth x=${x} y=${y} expected=${expected} got=${actual}`);
        return false;
      }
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
  const queue = device.queue;
  const depthBytes = (WIDTH * HEIGHT * 4) as u64;

  using vertices: Buffer<Vertex> = createBuffer(
    device, Vertex_STRIDE, 6, GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "x46-vertices",
  );
  const bottomLeft = new Vertex(new Vec4f(-1.0, -1.0, QUAD_DEPTH, 1.0), new Vec2f(0.0, 1.0));
  const bottomRight = new Vertex(new Vec4f(1.0, -1.0, QUAD_DEPTH, 1.0), new Vec2f(1.0, 1.0));
  const topLeft = new Vertex(new Vec4f(-1.0, 1.0, QUAD_DEPTH, 1.0), new Vec2f(0.0, 0.0));
  const topRight = new Vertex(new Vec4f(1.0, 1.0, QUAD_DEPTH, 1.0), new Vec2f(1.0, 0.0));
  const points: FixedArray<Vertex, 6> = [bottomLeft, bottomRight, topLeft, topLeft, bottomRight, topRight];
  vertices.write(queue, 0, Context.bytesOf<FixedArray<Vertex, 6>>(points));
  using opacity = device.createTexture({
    size: { width: 2, height: 1 }, format: "rgba8unorm",
    usage: GPUTextureUsage.TEXTURE_BINDING + GPUTextureUsage.COPY_DST,
  });
  const mask: Vec4f[] = [new Vec4f(0.0, 0.0, 0.0, 1.0), new Vec4f(1.0, 0.0, 0.0, 1.0)];
  writeTexturePixels(queue, opacity, mask, 2, 1);
  using opacityView = opacity.createView();
  using nearest = device.createSampler({ minFilter: "nearest", magFilter: "nearest" });
  using depth = device.createTexture({
    size: { width: WIDTH, height: HEIGHT }, format: "depth32float",
    usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TEXTURE_BINDING,
  });
  using depthView = depth.createView();
  using depthValues = device.createBuffer({
    size: depthBytes, usage: GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_SRC,
  });
  using readback = device.createBuffer({
    size: depthBytes, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST,
  });

  device.pushErrorScope("validation");
  using drawPipeline = createRenderPipeline(
    device, quad_WGSL, quad_VERTEX_ENTRY, quad_FRAGMENT_ENTRY, [quad_LAYOUT0], [quad_VERTEX_LAYOUT0], quad,
  );
  using quadGroup = createQuadBindGroup0(
    device, drawPipeline, createOpacityLayoutResources(opacityView, nearest),
  );
  using readPipeline = createComputePipeline(
    device, readDepth_WGSL, readDepth_ENTRY, [readDepth_LAYOUT0],
    [readDepth_WORKGROUP_X, readDepth_WORKGROUP_Y, readDepth_WORKGROUP_Z],
  );
  using depthGroup = createReadDepthBindGroup0(
    device, readPipeline, createReadDepthLayoutResources(depthView, depthValues),
  );
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }
  print("validation=null");

  using encoder = device.createCommandEncoderDefault();
  using pass = encoder.beginRenderPass({
    colorAttachments: [],
    depthStencilAttachment: {
      view: depthView, depthClearValue: 1.0, depthLoadOp: "clear", depthStoreOp: "store",
    },
  });
  drawPipeline.bind(pass, [quadGroup], [vertices.handle()]);
  pass.draw(6);
  pass.end();

  readPipeline.dispatchThreads(encoder, [depthGroup], WIDTH, HEIGHT, 1);
  encoder.copyBufferToBuffer(depthValues, 0, readback, 0, depthBytes);
  using command = encoder.finishDefault();
  queue.submit([command]);
  if (!await queue.onSubmittedWorkDone()) { print("FAIL submit"); return; }
  const submitError = device.nextUncapturedError();
  if (submitError != null) { print(`FAIL ${submitError.message.split("\n")[0]}`); return; }

  if (!await readback.mapAsync(GPUMapMode.READ, 0, depthBytes)) { print("FAIL depth map"); return; }
  const depths = Context.fromBytes<FixedArray<f32, 8>>(readback.readMappedRange(0, depthBytes), 0);
  readback.unmap();
  if (checkDepths(depths)) {
    print("PASS");
  }
}
