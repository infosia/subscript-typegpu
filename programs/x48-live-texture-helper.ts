// program: x48-live-texture-helper
// purpose: compare two render targets that share color and depth helpers
// exercises: K37, PI14, TX3, TX16
// questions: none

import {
  createRenderPipeline, renderPipelineL, Sampler, Texture2d, TextureDepth2d, writeTexturePixels,
} from "./typegpu";
import { Vec2f, Vec2i, Vec4f } from "./typegpu-types";
import { gpu, GPUBufferUsage, GPUExtent3D, GPUMapMode, GPUTextureUsage } from "./webgpu";
import {
  createFirstBindGroup0, createFirstInputsResources, createSecondBindGroup0, createSecondInputsResources,
  first_FRAGMENT_ENTRY, first_LAYOUT0, first_VERTEX_ENTRY, first_VERTEX_LAYOUT0, first_WGSL,
  second_FRAGMENT_ENTRY, second_LAYOUT0, second_VERTEX_ENTRY, second_VERTEX_LAYOUT0, second_WGSL,
} from "./x48-live-texture-helper.typegpu";

const WIDTH: u32 = 2;
const HEIGHT: u32 = 2;
const ROW_BYTES: u32 = 256;
const IMAGE_BYTES: u32 = ROW_BYTES * HEIGHT;
const DEPTH: f32 = 0.5;

@ValueType
class Vertex {
  constructor(public point: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

class FirstInputs {
  constructor(public color: Texture2d<f32>, public filter: Sampler, public depth: TextureDepth2d) {}
}

class SecondInputs {
  constructor(public sceneDepth: TextureDepth2d, public sceneColor: Texture2d<f32>, public nearest: Sampler) {}
}

function depthAt(depth: TextureDepth2d, coords: Vec2i): f32 {
  return depth.load(coords, 0);
}

function shade(color: Texture2d<f32>, filter: Sampler, depth: TextureDepth2d, position: Vec4f): Vec4f {
  const uv = new Vec2f(position.x / (WIDTH as f32), position.y / (HEIGHT as f32));
  const texel = color.sample(filter, uv);
  const d = depthAt(depth, new Vec2i(position.x as i32, position.y as i32));
  return new Vec4f(texel.x, texel.y, d, texel.w);
}

function firstVertex(res: FirstInputs, vertex: Vertex): Varyings {
  return new Varyings(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function secondVertex(res: SecondInputs, vertex: Vertex): Varyings {
  return new Varyings(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function firstFragment(res: FirstInputs, input: Varyings): Vec4f {
  return shade(res.color, res.filter, res.depth, input.position);
}

function secondFragment(res: SecondInputs, input: Varyings): Vec4f {
  return shade(res.sceneColor, res.nearest, res.sceneDepth, input.position);
}

const first = renderPipelineL(firstVertex, firstFragment, { format: "rgba16float" });
const second = renderPipelineL(secondVertex, secondFragment, { format: "rgba16float" });

function checkPixels(bytes: u8[], colors: Vec4f[]): boolean {
  let equal = true;
  let matchesExpected = true;
  for (let y: u32 = 0; y < HEIGHT; y += 1) {
    for (let x: u32 = 0; x < WIDTH; x += 1) {
      const color = colors[(y * WIDTH + x) as i32];
      const expected: FixedArray<f32, 4> = [color.x, color.y, DEPTH, color.w];
      for (let channel: u32 = 0; channel < 4; channel += 1) {
        const offset = y * ROW_BYTES + x * 8 + channel * 2;
        const a = Context.fromBytes<f16>(bytes, offset) as f32;
        const b = Context.fromBytes<f16>(bytes, IMAGE_BYTES + offset) as f32;
        if (a != b) equal = false;
        if (a != expected[channel as i32] || b != expected[channel as i32]) matchesExpected = false;
      }
    }
  }
  print(`equal=${equal}`);
  print(`expected=${matchesExpected}`);
  return equal && matchesExpected;
}

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;

  device.pushErrorScope("validation");
  using firstPipeline = createRenderPipeline(
    device, first_WGSL, first_VERTEX_ENTRY, first_FRAGMENT_ENTRY, [first_LAYOUT0], [first_VERTEX_LAYOUT0], first,
  );
  using secondPipeline = createRenderPipeline(
    device, second_WGSL, second_VERTEX_ENTRY, second_FRAGMENT_ENTRY, [second_LAYOUT0], [second_VERTEX_LAYOUT0], second,
  );
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }

  const extent: GPUExtent3D = { width: WIDTH, height: HEIGHT };
  const colors: Vec4f[] = [
    new Vec4f(1.0, 0.0, 0.0, 1.0), new Vec4f(0.0, 1.0, 0.0, 1.0),
    new Vec4f(1.0, 1.0, 0.0, 1.0), new Vec4f(0.0, 0.0, 0.0, 1.0),
  ];
  using color = device.createTexture({
    size: extent, format: "rgba8unorm", usage: GPUTextureUsage.TEXTURE_BINDING + GPUTextureUsage.COPY_DST,
  });
  writeTexturePixels(device.queue, color, colors, WIDTH, HEIGHT);
  using depth = device.createTexture({
    size: extent, format: "depth32float", usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TEXTURE_BINDING,
  });
  using nearest = device.createSampler({ minFilter: "nearest", magFilter: "nearest" });
  using colorView = color.createView();
  using depthView = depth.createView();
  using firstGroup = createFirstBindGroup0(device, firstPipeline, createFirstInputsResources(colorView, nearest, depthView));
  using secondGroup = createSecondBindGroup0(device, secondPipeline, createSecondInputsResources(depthView, colorView, nearest));

  const targetUsage = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC;
  using firstTarget = device.createTexture({ size: extent, format: first.format, usage: targetUsage });
  using secondTarget = device.createTexture({ size: extent, format: second.format, usage: targetUsage });
  using firstView = firstTarget.createView();
  using secondView = secondTarget.createView();

  const points: f32[] = [-1.0, -3.0, -1.0, 1.0, 3.0, 1.0];
  using triangle = device.createBuffer({ size: 24, usage: GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST });
  device.queue.writeBufferF32(triangle, 0, points);
  const byteCount = (2 * IMAGE_BYTES) as u64;
  using readback = device.createBuffer({ size: byteCount, usage: GPUBufferUsage.COPY_DST + GPUBufferUsage.MAP_READ });

  using encoder = device.createCommandEncoderDefault();
  using depthPass = encoder.beginRenderPass({
    colorAttachments: [],
    depthStencilAttachment: { view: depthView, depthClearValue: DEPTH, depthLoadOp: "clear", depthStoreOp: "store" },
  });
  depthPass.end();
  using firstPass = encoder.beginRenderPass({ colorAttachments: [{ view: firstView, loadOp: "clear", storeOp: "store" }] });
  firstPipeline.bind(firstPass, [firstGroup], [triangle]);
  firstPass.draw(3);
  firstPass.end();
  using secondPass = encoder.beginRenderPass({ colorAttachments: [{ view: secondView, loadOp: "clear", storeOp: "store" }] });
  secondPipeline.bind(secondPass, [secondGroup], [triangle]);
  secondPass.draw(3);
  secondPass.end();
  encoder.copyTextureToBuffer({ texture: firstTarget }, { buffer: readback, bytesPerRow: ROW_BYTES, rowsPerImage: HEIGHT }, extent);
  encoder.copyTextureToBuffer(
    { texture: secondTarget },
    { buffer: readback, bytesPerRow: ROW_BYTES, rowsPerImage: HEIGHT, offset: IMAGE_BYTES as u64 },
    extent,
  );
  using command = encoder.finishDefault();
  device.queue.submit([command]);
  if (!await device.queue.onSubmittedWorkDone()) { print("FAIL submit"); return; }
  if (!await readback.mapAsync(GPUMapMode.READ, 0, byteCount)) { print("FAIL map"); return; }
  const bytes = readback.readMappedRange(0, byteCount);
  readback.unmap();
  if (bytes.length != (byteCount as i32)) { print("FAIL readback length"); return; }
  print(checkPixels(bytes, colors) ? "PASS" : "FAIL pixels");
}
