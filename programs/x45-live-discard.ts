// program: x45-live-discard
// purpose: verify that discarded fragments leave both color and depth at their clear values
// exercises: K38, K39, PI14, TX16
// questions: none

import {
  Buffer, ComputeInvocation, MutStorage, TextureDepth2d,
  computePipeline, createBuffer, createComputePipeline, createRenderPipeline, discard, renderPipeline,
} from "./typegpu";
import { Vec2i, Vec4f } from "./typegpu-types";
import { GPUBufferUsage, GPUExtent3D, GPUMapMode, GPUTextureUsage, gpu } from "./webgpu";
import {
  Vertex_STRIDE, createReadDepthBindGroup0, createReadDepthLayoutResources,
  quad_FRAGMENT_ENTRY, quad_VERTEX_ENTRY, quad_VERTEX_LAYOUT0, quad_WGSL,
  readDepth_ENTRY, readDepth_LAYOUT0, readDepth_WGSL,
  readDepth_WORKGROUP_X, readDepth_WORKGROUP_Y, readDepth_WORKGROUP_Z,
} from "./x45-live-discard.typegpu";

const WIDTH: u32 = 4;
const HEIGHT: u32 = 2;
const ROW_BYTES: u32 = 256;
const QUAD_DEPTH: f32 = 0.25;

@ValueType
class Vertex {
  constructor(public point: Vec4f, public side: f32) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f, public side: f32) {}
}

class ReadDepthLayout {
  constructor(public source: TextureDepth2d, public values: MutStorage<f32>) {}
}

function vertex(value: Vertex): Varyings {
  return new Varyings(value.point, value.side);
}

function fragment(value: Varyings): Vec4f {
  if (value.side < 0.5) {
    discard();
  }
  return new Vec4f(0.0, 1.0, 0.0, 1.0);
}

const quad = renderPipeline(vertex, fragment, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});

function loadDepth(res: ReadDepthLayout, ctx: ComputeInvocation): void {
  const x = ctx.globalId.x;
  const y = ctx.globalId.y;
  res.values[y * WIDTH + x] = res.source.load(new Vec2i(x as i32, y as i32), 0);
}

const readDepth = computePipeline(loadDepth, { name: "readDepth", workgroupSize: [1, 1, 1] });

function checkHalves(colors: u8[], depths: FixedArray<f32, 8>): boolean {
  let colorLeft = true;
  let colorRight = true;
  let depthLeft = true;
  let depthRight = true;
  for (let y: u32 = 0; y < HEIGHT; y += 1) {
    for (let x: u32 = 0; x < WIDTH; x += 1) {
      const i = (y * ROW_BYTES + x * 4) as i32;
      const depth = depths[(y * WIDTH + x) as i32];
      const redAndAlpha = colors[i] == 0 && colors[i + 3] == 255;
      if (x < WIDTH / 2) {
        colorLeft = colorLeft && redAndAlpha && colors[i + 1] == 0 && colors[i + 2] == 255;
        depthLeft = depthLeft && depth == 1.0;
      } else {
        colorRight = colorRight && redAndAlpha && colors[i + 1] == 255 && colors[i + 2] == 0;
        depthRight = depthRight && depth == QUAD_DEPTH;
      }
    }
  }
  const leftColor = colorLeft ? "blue" : "unexpected";
  const rightColor = colorRight ? "green" : "unexpected";
  const leftDepth = depthLeft ? "clear" : "unexpected";
  const rightDepth = depthRight ? "drawn" : "unexpected";
  print(`color: left=${leftColor} right=${rightColor}`);
  print(`depth: left=${leftDepth} right=${rightDepth}`);
  return colorLeft && colorRight && depthLeft && depthRight;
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
  const extent: GPUExtent3D = { width: WIDTH, height: HEIGHT };
  const colorBytes = (ROW_BYTES * HEIGHT) as u64;
  const depthBytes = (WIDTH * HEIGHT * 4) as u64;

  using vertices: Buffer<Vertex> = createBuffer(
    device, Vertex_STRIDE, 6, GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "x45-vertices",
  );
  const bottomLeft = new Vertex(new Vec4f(-1.0, -1.0, QUAD_DEPTH, 1.0), 0.0);
  const bottomRight = new Vertex(new Vec4f(1.0, -1.0, QUAD_DEPTH, 1.0), 1.0);
  const topLeft = new Vertex(new Vec4f(-1.0, 1.0, QUAD_DEPTH, 1.0), 0.0);
  const topRight = new Vertex(new Vec4f(1.0, 1.0, QUAD_DEPTH, 1.0), 1.0);
  const points: FixedArray<Vertex, 6> = [bottomLeft, bottomRight, topLeft, topLeft, bottomRight, topRight];
  vertices.write(queue, 0, Context.bytesOf<FixedArray<Vertex, 6>>(points));
  using color = device.createTexture({
    size: extent, format: "rgba8unorm",
    usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC,
  });
  using colorView = color.createView();
  using depth = device.createTexture({
    size: extent, format: "depth32float",
    usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TEXTURE_BINDING,
  });
  using depthView = depth.createView();
  using depthValues = device.createBuffer({
    size: depthBytes, usage: GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_SRC,
  });
  using colorReadback = device.createBuffer({
    size: colorBytes, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST,
  });
  using depthReadback = device.createBuffer({
    size: depthBytes, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST,
  });

  device.pushErrorScope("validation");
  using drawPipeline = createRenderPipeline(
    device, quad_WGSL, quad_VERTEX_ENTRY, quad_FRAGMENT_ENTRY, [], [quad_VERTEX_LAYOUT0], quad,
  );
  using readPipeline = createComputePipeline(
    device, readDepth_WGSL, readDepth_ENTRY, [readDepth_LAYOUT0],
    [readDepth_WORKGROUP_X, readDepth_WORKGROUP_Y, readDepth_WORKGROUP_Z],
  );
  using group = createReadDepthBindGroup0(
    device, readPipeline, createReadDepthLayoutResources(depthView, depthValues),
  );
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }
  print("validation=null");

  using encoder = device.createCommandEncoderDefault();
  using pass = encoder.beginRenderPass({
    colorAttachments: [
      { view: colorView, clearValue: { r: 0, g: 0, b: 1, a: 1 }, loadOp: "clear", storeOp: "store" },
    ],
    depthStencilAttachment: {
      view: depthView, depthClearValue: 1.0, depthLoadOp: "clear", depthStoreOp: "store",
    },
  });
  drawPipeline.bind(pass, [], [vertices.handle()]);
  pass.draw(6);
  pass.end();

  encoder.copyTextureToBuffer({ texture: color }, {
    buffer: colorReadback, bytesPerRow: ROW_BYTES, rowsPerImage: HEIGHT,
  }, extent);
  readPipeline.dispatchThreads(encoder, [group], WIDTH, HEIGHT, 1);
  encoder.copyBufferToBuffer(depthValues, 0, depthReadback, 0, depthBytes);
  using command = encoder.finishDefault();
  queue.submit([command]);
  if (!await queue.onSubmittedWorkDone()) { print("FAIL submit"); return; }
  const submitError = device.nextUncapturedError();
  if (submitError != null) { print(`FAIL ${submitError.message.split("\n")[0]}`); return; }

  if (!await colorReadback.mapAsync(GPUMapMode.READ, 0, colorBytes)) { print("FAIL color map"); return; }
  const colors = colorReadback.readMappedRange(0, colorBytes);
  colorReadback.unmap();
  if (colors.length != colorBytes as i32) { print("FAIL color readback length"); return; }
  if (!await depthReadback.mapAsync(GPUMapMode.READ, 0, depthBytes)) { print("FAIL depth map"); return; }
  const depths = Context.fromBytes<FixedArray<f32, 8>>(depthReadback.readMappedRange(0, depthBytes), 0);
  depthReadback.unmap();
  print(checkHalves(colors, depths) ? "PASS" : "FAIL");
}
