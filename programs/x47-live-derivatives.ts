// program: x47-live-derivatives
// purpose: check fragment derivatives at every pixel of a quad
// exercises: K29, K40, K41, PI14
// questions: none

import { Buffer, createBuffer, createRenderPipeline, dpdx, dpdy, fwidth, renderPipeline } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
import { GPUBufferUsage, GPUExtent3D, GPUMapMode, GPUTextureUsage, gpu } from "./webgpu";
import { leafMip } from "./m51-derivatives";
import {
  Vertex_STRIDE, quad_FRAGMENT_ENTRY, quad_VERTEX_ENTRY, quad_VERTEX_LAYOUT0, quad_WGSL,
} from "./x47-live-derivatives.typegpu";

const WIDTH: u32 = 8;
const HEIGHT: u32 = 2;
const ROW_BYTES: u32 = 256;

@ValueType
class Vertex {
  constructor(public point: Vec4f, public ramp: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f, public ramp: Vec2f) {}
}

function vertex(value: Vertex): Varyings {
  return new Varyings(value.point, value.ramp);
}

function fragment(value: Varyings): Vec4f {
  const ramp = value.ramp;
  return new Vec4f(dpdx(ramp.x), dpdy(ramp.y), fwidth(ramp.x + ramp.y), leafMip(ramp, 8.0));
}

const quad = renderPipeline(vertex, fragment, { format: "rgba16float" });

function near(actual: f16, expected: f32): boolean {
  return Math.abs((actual as f32 - expected) as f64) <= 0.001;
}

function checkPixels(bytes: u8[]): boolean {
  for (let y: u32 = 0; y < HEIGHT; y += 1) {
    for (let x: u32 = 0; x < WIDTH; x += 1) {
      const offset = y * ROW_BYTES + x * 8;
      if (!near(Context.fromBytes<f16>(bytes, offset), 0.125) ||
          !near(Context.fromBytes<f16>(bytes, offset + 2), 0.5) ||
          !near(Context.fromBytes<f16>(bytes, offset + 4), 0.625) ||
          !near(Context.fromBytes<f16>(bytes, offset + 6), 2.0)) {
        print(`FAIL pixel ${x},${y}`);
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
  const extent: GPUExtent3D = { width: WIDTH, height: HEIGHT };
  const byteCount = (ROW_BYTES * HEIGHT) as u64;

  using vertices: Buffer<Vertex> = createBuffer(
    device, Vertex_STRIDE, 6, GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "x47-vertices",
  );
  const bottomLeft = new Vertex(new Vec4f(-1.0, -1.0, 0.0, 1.0), new Vec2f(0.0, 1.0));
  const bottomRight = new Vertex(new Vec4f(1.0, -1.0, 0.0, 1.0), new Vec2f(1.0, 1.0));
  const topLeft = new Vertex(new Vec4f(-1.0, 1.0, 0.0, 1.0), new Vec2f(0.0, 0.0));
  const topRight = new Vertex(new Vec4f(1.0, 1.0, 0.0, 1.0), new Vec2f(1.0, 0.0));
  const points: FixedArray<Vertex, 6> = [bottomLeft, bottomRight, topLeft, topLeft, bottomRight, topRight];
  vertices.write(queue, 0, Context.bytesOf<FixedArray<Vertex, 6>>(points));
  using color = device.createTexture({
    size: extent, format: "rgba16float",
    usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC,
  });
  using view = color.createView();
  using readback = device.createBuffer({
    size: byteCount, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST,
  });

  device.pushErrorScope("validation");
  using pipeline = createRenderPipeline(
    device, quad_WGSL, quad_VERTEX_ENTRY, quad_FRAGMENT_ENTRY, [], [quad_VERTEX_LAYOUT0], quad,
  );
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }
  print("validation=null");

  using encoder = device.createCommandEncoderDefault();
  using pass = encoder.beginRenderPass({ colorAttachments: [
    { view, clearValue: { r: 0, g: 0, b: 0, a: 0 }, loadOp: "clear", storeOp: "store" },
  ] });
  pipeline.bind(pass, [], [vertices.handle()]);
  pass.draw(6);
  pass.end();
  encoder.copyTextureToBuffer({ texture: color }, {
    buffer: readback, bytesPerRow: ROW_BYTES, rowsPerImage: HEIGHT,
  }, extent);
  using command = encoder.finishDefault();
  queue.submit([command]);
  if (!await queue.onSubmittedWorkDone()) { print("FAIL submit"); return; }
  const submitError = device.nextUncapturedError();
  if (submitError != null) { print(`FAIL ${submitError.message.split("\n")[0]}`); return; }

  if (!await readback.mapAsync(GPUMapMode.READ, 0, byteCount)) { print("FAIL map"); return; }
  const bytes = readback.readMappedRange(0, byteCount);
  readback.unmap();
  if (bytes.length != byteCount as i32) { print("FAIL readback length"); return; }
  if (!checkPixels(bytes)) { return; }
  print(`pixels=${WIDTH * HEIGHT}`);
  print("PASS");
}
