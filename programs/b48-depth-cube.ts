// program: b48-depth-cube
// purpose: check cube depth bindings and host face selection
// exercises: TX19, TX20, TX21
// questions: none

import {
  BindGroupLayoutSpec,
  ComparisonSampler,
  ComputeInvocation,
  FragmentInvocation,
  MutStorage,
  Storage,
  TextureDepthCube,
  VertexInvocation,
  computePipeline2,
  renderPipelineL,
  simulateCompute2,
} from "./typegpu";
import { Vec2f, Vec3f, Vec4f } from "./typegpu-types";
import { cubeCompare_HOST_RUNNABLE, cubeCompare_LAYOUT0, cubeRender_LAYOUT0 } from "./b48-depth-cube.typegpu";

const SIZE: u32 = 4;
const FACE_COUNT: u32 = 6;
const CENTER_REFERENCES: u32 = 7;
const CASES_PER_FACE: u32 = CENTER_REFERENCES + 4;

class CubeLayout {
  constructor(public source: TextureDepthCube, public comparison: ComparisonSampler) {}
}

class CompareLayout {
  constructor(public cases: Storage<Vec4f>, public values: MutStorage<f32>) {}
}

@ValueType
class CubeVertex {
  constructor(public point: Vec2f) {}
}

@ValueType
class CubeVaryings {
  constructor(public position: Vec4f) {}
}

function compareKernel(res: CubeLayout, io: CompareLayout, ctx: ComputeInvocation): void {
  const size = res.source.dimensions();
  if (size.x != SIZE || size.y != SIZE) return;
  const index = ctx.globalId.x;
  const point = io.cases[index];
  io.values[index] = res.source.sampleCompareLevel(res.comparison, new Vec3f(point.x, point.y, point.z), point.w);
}

const cubeCompare = computePipeline2(compareKernel, { name: "cubeCompare", workgroupSize: [1, 1, 1] });

function vertex(res: CubeLayout, value: CubeVertex, ctx: VertexInvocation): CubeVaryings {
  return new CubeVaryings(new Vec4f(value.point.x, value.point.y, 0.0, 1.0));
}

function fragment(res: CubeLayout, value: CubeVaryings, ctx: FragmentInvocation): Vec4f {
  const result = res.source.sampleCompare(res.comparison, new Vec3f(1.0, 0.0, 0.0), 0.5);
  return new Vec4f(result, result, result, 1.0);
}

const cubeRender = renderPipelineL(vertex, fragment, { format: "rgba8unorm" });

function printLayout(name: string, layout: BindGroupLayoutSpec): void {
  const source = layout.entries[0];
  const comparison = layout.entries[1];
  print(`cube:${name}.source kind=${source.kind} sampleType=${source.sampleType} viewDimension=${source.viewDimension}`);
  print(`cube:${name}.comparison kind=${comparison.kind} samplerType=${comparison.samplerType}`);
}

function depthAt(face: u32, px: f32, py: f32): f32 {
  return 0.125 * ((face + 1) as f32) + 0.004 * px + 0.008 * py;
}

function faceDirection(face: u32, sc: f32, tc: f32): Vec3f {
  if (face == 0) return new Vec3f(1.0, -tc, -sc);
  if (face == 1) return new Vec3f(-1.0, -tc, sc);
  if (face == 2) return new Vec3f(sc, 1.0, tc);
  if (face == 3) return new Vec3f(sc, -1.0, -tc);
  if (face == 4) return new Vec3f(sc, -tc, 1.0);
  return new Vec3f(-sc, -tc, -1.0);
}

function comparisonCases(): Vec4f[] {
  const points: Vec4f[] = [];
  for (let face: u32 = 0; face < FACE_COUNT; face += 1) {
    const center = faceDirection(face, 0.0, 0.0);
    for (let j: u32 = 0; j < CENTER_REFERENCES; j += 1) {
      const reference: f32 = 0.125 * (j as f32) + 0.0625;
      points.push(new Vec4f(center.x, center.y, center.z, reference));
    }
    for (let texel: u32 = 0; texel < 2; texel += 1) {
      const px: f32 = texel == 0 ? 0.0 : 3.0;
      const py: f32 = texel == 0 ? 1.0 : 2.0;
      const sc: f32 = 2.0 * (px + 0.5) / (SIZE as f32) - 1.0;
      const tc: f32 = 2.0 * (py + 0.5) / (SIZE as f32) - 1.0;
      const direction = faceDirection(face, sc, tc);
      const depth = depthAt(face, px, py);
      points.push(new Vec4f(direction.x, direction.y, direction.z, depth - 0.002));
      points.push(new Vec4f(direction.x, direction.y, direction.z, depth + 0.002));
    }
  }
  points.push(new Vec4f(1.0, -1.0, 0.0, 0.5));
  points.push(new Vec4f(0.0, 1.0, -1.0, 0.5));
  points.push(new Vec4f(0.0, 0.0, 0.0, 0.0));
  return points;
}

export function main(): void {
  printLayout("cubeCompare", cubeCompare_LAYOUT0);
  printLayout("cubeRender", cubeRender_LAYOUT0);
  const depths: f32[] = [];
  for (let face: u32 = 0; face < FACE_COUNT; face += 1) {
    for (let py: u32 = 0; py < SIZE; py += 1) {
      for (let px: u32 = 0; px < SIZE; px += 1) {
        depths.push(depthAt(face, px as f32, py as f32));
      }
    }
  }
  const cube = new TextureDepthCube(depths, SIZE);
  const sampler = new ComparisonSampler("less-equal", "nearest", "repeat", "repeat");
  const points = comparisonCases();
  const resultCount = points.length as u32;
  const output: f32[] = [];
  for (let index: u32 = 0; index < resultCount; index += 1) output.push(-1.0);
  const values = new MutStorage<f32>(output);
  simulateCompute2(
    compareKernel, new CubeLayout(cube, sampler), new CompareLayout(new Storage<Vec4f>(points), values),
    cubeCompare, [resultCount, 1, 1], cubeCompare_HOST_RUNNABLE,
  );

  const size = cube.dimensions();
  print(`cube:dimensions=${size.x},${size.y}`);
  const faceNames: string[] = ["+x", "-x", "+y", "-y", "+z", "-z"];
  const faceSums: f32[] = [];
  let orientedTexels: u32 = 0;
  for (let face: u32 = 0; face < FACE_COUNT; face += 1) {
    const offset: u32 = face * CASES_PER_FACE;
    let sum: f32 = 0.0;
    for (let j: u32 = 0; j < CENTER_REFERENCES; j += 1) sum += values[offset + j];
    faceSums.push(sum);
    const first = offset + CENTER_REFERENCES;
    const aBelow = values[first];
    const aAbove = values[first + 1];
    const bBelow = values[first + 2];
    const bAbove = values[first + 3];
    if (aBelow == 1.0 && aAbove == 0.0) orientedTexels += 1;
    if (bBelow == 1.0 && bAbove == 0.0) orientedTexels += 1;
    print(`cube:texels ${faceNames[face as i32]} (0,1)=${aBelow},${aAbove} (3,2)=${bBelow},${bAbove}`);
  }
  const sums = faceSums.join(",");
  const tieOffset: u32 = FACE_COUNT * CASES_PER_FACE;
  print(`cube:faces (+x,-x,+y,-y,+z,-z)=${sums}`);
  print(`cube:ties (x/y,y/z)=${values[tieOffset]},${values[tieOffset + 1]}`);
  print(`cube:zero=${values[tieOffset + 2]}`);
  print(`host:cubeCompare faces=${sums} orientation=${orientedTexels}/${FACE_COUNT * 2}`);
  print("PASS");
}
