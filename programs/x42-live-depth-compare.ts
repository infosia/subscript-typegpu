// program: x42-live-depth-compare
// purpose: compare fragment depth samples from a rendered ramp with the host sampler
// exercises: PI14, RN10, RN22, T4, TX4, TX5, TX15, TX16, TX17, TX18
// questions: none

import {
  Buffer,
  ComparisonSampler,
  FragmentInvocation,
  RenderPipelineSpec,
  TextureDepth2d,
  VertexInvocation,
  comparisonSamplerFromDescriptor,
  createBindGroup,
  createBuffer,
  createRenderPipeline,
  renderPipeline,
  renderPipelineL,
  samplerResource,
  textureResource,
} from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
import {
  GPUAdapter,
  GPUBufferUsage,
  GPUDevice,
  GPUMapMode,
  GPUQueue,
  GPUSamplerDescriptor,
  GPUTextureUsage,
  gpu,
} from "./webgpu";
import {
  DepthVertex_STRIDE,
  compare_FRAGMENT_ENTRY,
  compare_LAYOUT0,
  compare_VERTEX_ENTRY,
  compare_VERTEX_LAYOUT0,
  compare_WGSL,
  ramp_FRAGMENT_ENTRY,
  ramp_VERTEX_ENTRY,
  ramp_VERTEX_LAYOUT0,
  ramp_WGSL,
} from "./x42-live-depth-compare.typegpu";

const RAMP_WIDTH: u32 = 4;
const CASE_COUNT: u32 = 5;
const EQUALITY_CASE_INDEX: u32 = 3;
const PIXELS_PER_CASE: u32 = 2;
const TARGET_WIDTH: u32 = CASE_COUNT * PIXELS_PER_CASE;
const TARGET_HEIGHT: u32 = 2;
const ROW_BYTES: u32 = 256;
const BORDER_TOLERANCE: f64 = 0.05;

@ValueType
class DepthVertex {
  constructor(public position: Vec4f, public uv: Vec2f, public reference: f32) {}
}

@ValueType
class DepthVaryings {
  constructor(public position: Vec4f, public uv: Vec2f, public reference: f32) {}
}

class DepthLayout {
  constructor(
    public source: TextureDepth2d,
    public linearSampler: ComparisonSampler,
    public nearestSampler: ComparisonSampler,
  ) {}
}

class CompareCase {
  constructor(public uv: Vec2f, public reference: f32) {}
}

function rampVertex(value: DepthVertex, ctx: VertexInvocation): DepthVaryings {
  return new DepthVaryings(value.position, value.uv, value.reference);
}

function rampFragment(value: DepthVaryings, ctx: FragmentInvocation): Vec4f {
  return new Vec4f(0.0, 0.0, 0.0, 1.0);
}

const ramp: RenderPipelineSpec = renderPipeline(rampVertex, rampFragment, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});

function compareVertex(res: DepthLayout, value: DepthVertex, ctx: VertexInvocation): DepthVaryings {
  return new DepthVaryings(value.position, value.uv, value.reference);
}

function compareFragment(res: DepthLayout, value: DepthVaryings, ctx: FragmentInvocation): Vec4f {
  return new Vec4f(
    res.source.sampleCompare(res.linearSampler, value.uv, value.reference),
    res.source.sampleCompareLevel(res.linearSampler, value.uv, value.reference),
    res.source.sampleCompare(res.nearestSampler, value.uv, value.reference),
    res.source.sampleCompareLevel(res.nearestSampler, value.uv, value.reference),
  );
}

const compare: RenderPipelineSpec = renderPipelineL(compareVertex, compareFragment, { format: "rgba8unorm" });

function writeQuad(
  buffer: Buffer<DepthVertex>,
  queue: GPUQueue,
  index: u32,
  left: f32,
  right: f32,
  depth: f32,
  uv: Vec2f,
  reference: f32,
): void {
  const bottomLeft = new DepthVertex(new Vec4f(left, -1.0, depth, 1.0), uv, reference);
  const bottomRight = new DepthVertex(new Vec4f(right, -1.0, depth, 1.0), uv, reference);
  const topLeft = new DepthVertex(new Vec4f(left, 1.0, depth, 1.0), uv, reference);
  const topRight = new DepthVertex(new Vec4f(right, 1.0, depth, 1.0), uv, reference);
  const vertices: FixedArray<DepthVertex, 6> = [bottomLeft, bottomRight, topLeft, topLeft, bottomRight, topRight];
  buffer.write(queue, index * 6, Context.bytesOf<FixedArray<DepthVertex, 6>>(vertices));
}

function matchesBorder(actual: u8, expected: f32): boolean {
  const value: f64 = (actual as f64) / 255.0;
  return value > 0.0 && value < 1.0 && Math.abs(value - (expected as f64)) <= BORDER_TOLERANCE;
}

function checkPixels(pixels: u8[], cases: CompareCase[], host: DepthLayout): boolean {
  const invocation = new FragmentInvocation(true);
  for (let index: u32 = 0; index < CASE_COUNT; index += 1) {
    const point = cases[index as i32];
    const input = new DepthVaryings(new Vec4f(0.0, 0.0, 0.0, 1.0), point.uv, point.reference);
    const expected = compareFragment(host, input, invocation);
    if (index == EQUALITY_CASE_INDEX && (expected.x != 1.0 || expected.y != 1.0 || expected.z != 1.0 || expected.w != 1.0)) {
      print(`FAIL equality expected=1,1,1,1 host=${expected.x},${expected.y},${expected.z},${expected.w}`);
      return false;
    }
    for (let y: u32 = 0; y < TARGET_HEIGHT; y += 1) {
      for (let column: u32 = 0; column < PIXELS_PER_CASE; column += 1) {
        const offset: i32 = (y * ROW_BYTES + (index * PIXELS_PER_CASE + column) * 4) as i32;
        const r: u8 = pixels[offset];
        const g: u8 = pixels[offset + 1];
        const b: u8 = pixels[offset + 2];
        const a: u8 = pixels[offset + 3];
        if (index == CASE_COUNT - 1) {
          // The border lies halfway between texels. Check both linear channels there.
          if (!matchesBorder(r, expected.x) || !matchesBorder(g, expected.y)) {
            print(`FAIL border expected=${expected.x},${expected.y} bytes=${r},${g}`);
            return false;
          }
        } else if (r != ((expected.x * 255.0) as u8) || g != ((expected.y * 255.0) as u8)
          || b != ((expected.z * 255.0) as u8) || a != ((expected.w * 255.0) as u8)) {
          print(`FAIL case=${index} expected=${expected.x},${expected.y},${expected.z},${expected.w} bytes=${r},${g},${b},${a}`);
          return false;
        }
      }
    }
  }
  return true;
}

export async function main(): Promise<void> {
  const adapterResult: GPUAdapter | null = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); gpu.dispose(); return; }
  const deviceResult: GPUDevice | null = await adapterResult.requestDevice();
  if (deviceResult == null) { print("FAIL device"); adapterResult.dispose(); gpu.dispose(); return; }
  {
    using adapter = adapterResult;
    using device = deviceResult;
    const depths: f32[] = [0.125, 0.375, 0.625, 0.875];
    const cases: CompareCase[] = [
      new CompareCase(new Vec2f(0.125, 0.5), 0.5),
      new CompareCase(new Vec2f(0.875, 0.5), 0.5),
      new CompareCase(new Vec2f(0.375, 0.5), 0.125),
      new CompareCase(new Vec2f(0.375, 0.5), 0.375),
      new CompareCase(new Vec2f(0.5, 0.5), 0.5),
    ];
    const linearDescriptor: GPUSamplerDescriptor = { compare: "less-equal", minFilter: "linear", magFilter: "linear" };
    const nearestDescriptor: GPUSamplerDescriptor = { compare: "less-equal", minFilter: "nearest", magFilter: "nearest" };
    const byteCount: u64 = (ROW_BYTES * TARGET_HEIGHT) as u64;

    device.pushErrorScope("validation");
    using rampVertices: Buffer<DepthVertex> = createBuffer(
      device, DepthVertex_STRIDE, RAMP_WIDTH * 6,
      GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "x42-ramp-vertices",
    );
    using compareVertices: Buffer<DepthVertex> = createBuffer(
      device, DepthVertex_STRIDE, CASE_COUNT * 6,
      GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "x42-compare-vertices",
    );
    using rampColor = device.createTexture({
      size: { width: RAMP_WIDTH, height: 1 }, format: ramp.format,
      usage: GPUTextureUsage.RENDER_ATTACHMENT,
    });
    using depth = device.createTexture({
      size: { width: RAMP_WIDTH, height: 1 }, format: "depth32float",
      usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TEXTURE_BINDING,
    });
    using target = device.createTexture({
      size: { width: TARGET_WIDTH, height: TARGET_HEIGHT }, format: compare.format,
      usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC,
    });
    using rampColorView = rampColor.createView();
    using depthView = depth.createView();
    using targetView = target.createView();
    using linear = device.createSampler(linearDescriptor);
    using nearest = device.createSampler(nearestDescriptor);
    using readback = device.createBuffer({
      size: byteCount, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST,
    });
    using rampPipeline = createRenderPipeline(
      device, ramp_WGSL, ramp_VERTEX_ENTRY, ramp_FRAGMENT_ENTRY, [], [ramp_VERTEX_LAYOUT0], ramp,
    );
    using comparePipeline = createRenderPipeline(
      device, compare_WGSL, compare_VERTEX_ENTRY, compare_FRAGMENT_ENTRY,
      [compare_LAYOUT0], [compare_VERTEX_LAYOUT0], compare,
    );
    using nativeLayout = comparePipeline.bindGroupLayout(0);
    using group = createBindGroup(device, nativeLayout, compare_LAYOUT0, [
      textureResource(depthView), samplerResource(linear), samplerResource(nearest),
    ]);

    for (let index: u32 = 0; index < RAMP_WIDTH; index += 1) {
      const left: f32 = (index as f32) * 0.5 - 1.0;
      writeQuad(rampVertices, device.queue, index, left, left + 0.5, depths[index as i32], new Vec2f(0.0, 0.0), 0.0);
    }
    const caseWidth: f32 = 2.0 / (CASE_COUNT as f32);
    for (let index: u32 = 0; index < CASE_COUNT; index += 1) {
      const left: f32 = (index as f32) * caseWidth - 1.0;
      const right: f32 = ((index + 1) as f32) * caseWidth - 1.0;
      const point = cases[index as i32];
      writeQuad(compareVertices, device.queue, index, left, right, 0.0, point.uv, point.reference);
    }
    print("inputs:written");

    using encoder = device.createCommandEncoderDefault();
    using rampPass = encoder.beginRenderPass({
      colorAttachments: [{ view: rampColorView, loadOp: "clear", storeOp: "discard" }],
      depthStencilAttachment: {
        view: depthView, depthClearValue: 1.0, depthLoadOp: "clear", depthStoreOp: "store",
      },
    });
    rampPipeline.bind(rampPass, [], [rampVertices.handle()]);
    rampPass.draw(RAMP_WIDTH * 6);
    rampPass.end();

    using comparePass = encoder.beginRenderPass({
      colorAttachments: [{
        view: targetView, clearValue: { r: 0.25, g: 0.25, b: 0.25, a: 0.25 },
        loadOp: "clear", storeOp: "store",
      }],
    });
    comparePipeline.bind(comparePass, [group], [compareVertices.handle()]);
    comparePass.draw(CASE_COUNT * 6);
    comparePass.end();
    encoder.copyTextureToBuffer(
      { texture: target },
      { buffer: readback, bytesPerRow: ROW_BYTES, rowsPerImage: TARGET_HEIGHT },
      { width: TARGET_WIDTH, height: TARGET_HEIGHT },
    );
    using command = encoder.finishDefault();
    const validationError = await device.popErrorScope();
    if (validationError != null) {
      print(`FAIL validation ${validationError.message.split("\n")[0]}`);
      return;
    }
    print("passes:validated");
    device.queue.submit([command]);
    if (!await device.queue.onSubmittedWorkDone()) { print("FAIL submit"); return; }
    print("draw:submitted");
    if (!await readback.mapAsync(GPUMapMode.READ, 0, byteCount)) { print("FAIL map"); return; }
    const pixels: u8[] = readback.readMappedRange(0, byteCount);
    readback.unmap();
    print("readback:complete");
    const host = new DepthLayout(
      new TextureDepth2d(depths, RAMP_WIDTH, 1),
      comparisonSamplerFromDescriptor(linearDescriptor),
      comparisonSamplerFromDescriptor(nearestDescriptor),
    );
    if (!checkPixels(pixels, cases, host)) return;
    print(`depth comparisons matched (border tolerance=${BORDER_TOLERANCE})`);
  }
  gpu.dispose();
  print("PASS");
}
