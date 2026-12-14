// program: x44-live-depth-cube
// purpose: render a depth plane into each cube face and check face selection and orientation
// exercises: PI14, RN27, TX19, TX20, TX21
// questions: none

import {
  ComparisonSampler,
  ComputeInvocation,
  MutStorage,
  TextureDepthCube,
  Uniform,
  VertexInvocation,
  comparisonSamplerFromDescriptor,
  computePipeline,
  createComputePipeline,
  createRenderPipeline,
  renderPipelineDepthL,
} from "./typegpu";
import { Vec2f, Vec3f, Vec4f } from "./typegpu-types";
import { GPUBufferUsage, GPUMapMode, GPUSamplerDescriptor, GPUTexture, GPUTextureUsage, GPUTextureView, gpu } from "./webgpu";
import {
  FaceDepths_SIZE,
  createCubeReadLayoutResources,
  createRampBindGroup0,
  createRampLayoutResources,
  createReadCubeBindGroup0,
  ramp_FRAGMENT_ENTRY,
  ramp_LAYOUT0,
  ramp_VERTEX_ENTRY,
  ramp_VERTEX_LAYOUT0,
  ramp_WGSL,
  readCube_ENTRY,
  readCube_LAYOUT0,
  readCube_WGSL,
  readCube_WORKGROUP_X,
  readCube_WORKGROUP_Y,
  readCube_WORKGROUP_Z,
} from "./x44-live-depth-cube.typegpu";

const SIZE: u32 = 4;
const FACE_COUNT: u32 = 6;
const CENTER_REFERENCES: u32 = 7;
const CASES_PER_FACE: u32 = CENTER_REFERENCES + 4;
const RESULT_COUNT: u32 = FACE_COUNT * CASES_PER_FACE;

@ValueType
class RampVertex {
  constructor(public point: Vec2f) {}
}

@ValueType
class RampVaryings {
  constructor(public position: Vec4f) {}
}

@ValueType
class FaceDepths {
  constructor(public base: FixedArray<Vec4f, 6>) {}
}

class RampLayout {
  constructor(public depths: Uniform<FaceDepths>) {}
}

class CubeReadLayout {
  constructor(public source: TextureDepthCube, public comparison: ComparisonSampler, public values: MutStorage<f32>) {}
}

function baseDepth(face: u32): f32 {
  return 0.125 * ((face + 1) as f32);
}

function depthAt(base: f32, px: f32, py: f32): f32 {
  return base + 0.004 * px + 0.008 * py;
}

function rampVertex(res: RampLayout, value: RampVertex, ctx: VertexInvocation): RampVaryings {
  const halfSize: f32 = (SIZE as f32) * 0.5;
  // Invert the viewport transform so integer px and py are texel centers.
  const px: f32 = (value.point.x + 1.0) * halfSize - 0.5;
  const py: f32 = (1.0 - value.point.y) * halfSize - 0.5;
  const z = depthAt(res.depths.$.base[ctx.instanceIndex as i32].x, px, py);
  return new RampVaryings(new Vec4f(value.point.x, value.point.y, z, 1.0));
}

const ramp = renderPipelineDepthL(rampVertex, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});

function faceDirection(face: u32, sc: f32, tc: f32): Vec3f {
  if (face == 0) return new Vec3f(1.0, -tc, -sc);
  if (face == 1) return new Vec3f(-1.0, -tc, sc);
  if (face == 2) return new Vec3f(sc, 1.0, tc);
  if (face == 3) return new Vec3f(sc, -1.0, -tc);
  if (face == 4) return new Vec3f(sc, -tc, 1.0);
  return new Vec3f(-sc, -tc, -1.0);
}

function comparePoint(face: u32, index: u32): Vec4f {
  if (index < CENTER_REFERENCES) {
    const direction = faceDirection(face, 0.0, 0.0);
    const reference: f32 = 0.125 * (index as f32) + 0.0625;
    return new Vec4f(direction.x, direction.y, direction.z, reference);
  }
  const texelCase: u32 = index - CENTER_REFERENCES;
  const px: f32 = texelCase < 2 ? 0.0 : 3.0;
  const py: f32 = texelCase < 2 ? 1.0 : 2.0;
  const sc: f32 = 2.0 * (px + 0.5) / (SIZE as f32) - 1.0;
  const tc: f32 = 2.0 * (py + 0.5) / (SIZE as f32) - 1.0;
  const direction = faceDirection(face, sc, tc);
  const delta: f32 = texelCase % 2 == 0 ? -0.002 : 0.002;
  const reference = depthAt(baseDepth(face), px, py) + delta;
  return new Vec4f(direction.x, direction.y, direction.z, reference);
}

function compareKernel(res: CubeReadLayout, ctx: ComputeInvocation): void {
  const index = ctx.globalId.x;
  const face = ctx.globalId.y;
  const point = comparePoint(face, index);
  res.values[face * CASES_PER_FACE + index] =
    res.source.sampleCompareLevel(res.comparison, new Vec3f(point.x, point.y, point.z), point.w);
}

const readCube = computePipeline(compareKernel, { name: "readCube", workgroupSize: [1, 1, 1] });

function faceView(texture: GPUTexture, face: u32): GPUTextureView {
  return texture.createView({ dimension: "2d", mipLevelCount: 1, baseArrayLayer: face, arrayLayerCount: 1 });
}

function hostCube(): TextureDepthCube {
  const depths: f32[] = [];
  for (let face: u32 = 0; face < FACE_COUNT; face += 1) {
    for (let py: u32 = 0; py < SIZE; py += 1) {
      for (let px: u32 = 0; px < SIZE; px += 1) {
        depths.push(depthAt(baseDepth(face), px as f32, py as f32));
      }
    }
  }
  return new TextureDepthCube(depths, SIZE);
}

function checkResults(actual: FixedArray<f32, 66>, sampler: ComparisonSampler): boolean {
  const host = hostCube();
  const faceSums: f32[] = [];
  let facesMatch: boolean = true;
  let orientedTexels: u32 = 0;
  let hostMatches: u32 = 0;
  for (let face: u32 = 0; face < FACE_COUNT; face += 1) {
    const offset: u32 = face * CASES_PER_FACE;
    let sum: f32 = 0.0;
    for (let index: u32 = 0; index < CASES_PER_FACE; index += 1) {
      const result = actual[(offset + index) as i32];
      const point = comparePoint(face, index);
      if (result == host.sampleCompareLevel(sampler, new Vec3f(point.x, point.y, point.z), point.w)) {
        hostMatches += 1;
      }
      if (index < CENTER_REFERENCES) sum += result;
    }
    faceSums.push(sum);
    facesMatch = facesMatch && sum == ((face + 1) as f32);
    for (let index: u32 = CENTER_REFERENCES; index < CASES_PER_FACE; index += 2) {
      if (actual[(offset + index) as i32] == 1.0 && actual[(offset + index + 1) as i32] == 0.0) {
        orientedTexels += 1;
      }
    }
  }
  const texelCount: u32 = FACE_COUNT * 2;
  print(`face sums: ${faceSums.join(",")}`);
  print(`texel orientation: ${orientedTexels}/${texelCount}`);
  print(`host parity: ${hostMatches}/${RESULT_COUNT}`);
  return facesMatch && orientedTexels == texelCount && hostMatches == RESULT_COUNT;
}

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  const samplerDescriptor: GPUSamplerDescriptor = {
    compare: "less-equal", minFilter: "nearest", magFilter: "nearest",
  };
  const byteCount: u64 = (RESULT_COUNT * 4) as u64;

  device.pushErrorScope("validation");
  using vertices = device.createBuffer({ size: 24, usage: GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST });
  using bases = device.createBuffer({ size: FaceDepths_SIZE as u64, usage: GPUBufferUsage.UNIFORM + GPUBufferUsage.COPY_DST });
  using depth = device.createTexture({
    size: { width: SIZE, height: SIZE, depthOrArrayLayers: FACE_COUNT }, format: "depth32float",
    usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TEXTURE_BINDING,
  });
  using positiveX = faceView(depth, 0);
  using negativeX = faceView(depth, 1);
  using positiveY = faceView(depth, 2);
  using negativeY = faceView(depth, 3);
  using positiveZ = faceView(depth, 4);
  using negativeZ = faceView(depth, 5);
  const faces: GPUTextureView[] = [positiveX, negativeX, positiveY, negativeY, positiveZ, negativeZ];
  using cubeView = depth.createView({ dimension: "cube", mipLevelCount: 1, baseArrayLayer: 0, arrayLayerCount: FACE_COUNT });
  using sampler = device.createSampler(samplerDescriptor);
  using values = device.createBuffer({ size: byteCount, usage: GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_SRC });
  using readback = device.createBuffer({ size: byteCount, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST });
  using rampPipeline = createRenderPipeline(
    device, ramp_WGSL, ramp_VERTEX_ENTRY, ramp_FRAGMENT_ENTRY, [ramp_LAYOUT0], [ramp_VERTEX_LAYOUT0], ramp,
  );
  using readPipeline = createComputePipeline(
    device, readCube_WGSL, readCube_ENTRY, [readCube_LAYOUT0],
    [readCube_WORKGROUP_X, readCube_WORKGROUP_Y, readCube_WORKGROUP_Z],
  );
  using rampGroup = createRampBindGroup0(device, rampPipeline, createRampLayoutResources(bases));
  using readGroup = createReadCubeBindGroup0(device, readPipeline, createCubeReadLayoutResources(cubeView, sampler, values));
  const validationError = await device.popErrorScope();
  if (validationError != null) {
    print(`FAIL validation ${validationError.message.split("\n")[0]}`);
    return;
  }
  print("validation=null");

  const queue = device.queue;
  queue.writeBufferF32(vertices, 0, [-1.0, -3.0, -1.0, 1.0, 3.0, 1.0]);
  queue.writeBuffer(bases, 0, Context.bytesOf<FaceDepths>(new FaceDepths([
    new Vec4f(baseDepth(0), 0.0, 0.0, 0.0), new Vec4f(baseDepth(1), 0.0, 0.0, 0.0),
    new Vec4f(baseDepth(2), 0.0, 0.0, 0.0), new Vec4f(baseDepth(3), 0.0, 0.0, 0.0),
    new Vec4f(baseDepth(4), 0.0, 0.0, 0.0), new Vec4f(baseDepth(5), 0.0, 0.0, 0.0),
  ])));

  using encoder = device.createCommandEncoderDefault();
  for (let face: u32 = 0; face < FACE_COUNT; face += 1) {
    using pass = encoder.beginRenderPass({
      colorAttachments: [],
      depthStencilAttachment: {
        view: faces[face as i32], depthClearValue: 1.0, depthLoadOp: "clear", depthStoreOp: "store",
      },
    });
    rampPipeline.bind(pass, [rampGroup], [vertices]);
    pass.draw(3, 1, 0, face);
    pass.end();
  }
  readPipeline.dispatchThreads(encoder, [readGroup], CASES_PER_FACE, FACE_COUNT, 1);
  encoder.copyBufferToBuffer(values, 0, readback, 0, byteCount);
  using command = encoder.finishDefault();
  queue.submit([command]);
  if (!await queue.onSubmittedWorkDone()) { print("FAIL submit"); return; }
  print(`depth passes: ${FACE_COUNT} layers`);
  if (!await readback.mapAsync(GPUMapMode.READ, 0, byteCount)) { print("FAIL map"); return; }
  const actual = Context.fromBytes<FixedArray<f32, 66>>(readback.readMappedRange(0, byteCount), 0);
  readback.unmap();
  print(checkResults(actual, comparisonSamplerFromDescriptor(samplerDescriptor)) ? "PASS" : "FAIL");
}
