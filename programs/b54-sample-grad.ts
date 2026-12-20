// program: b54-sample-grad
// purpose: validate explicit texture gradients in a varying branch and a helper
// exercises: K37, PI14, TX22, TX23
// questions: none

import { Sampler, Texture2d, createRenderPipeline, renderPipelineL } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
import { gpu } from "./webgpu";
import {
  gradients_FRAGMENT_ENTRY, gradients_LAYOUT0, gradients_VERTEX_ENTRY,
  gradients_VERTEX_LAYOUT0, gradients_WGSL,
} from "./b54-sample-grad.typegpu";

@ValueType
class Vertex {
  constructor(public point: Vec4f, public uv: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f, public uv: Vec2f) {}
}

class Material {
  constructor(public color: Texture2d<f32>, public filter: Sampler) {}
}

function sampleColor(color: Texture2d<f32>, filter: Sampler, uv: Vec2f, dx: Vec2f, dy: Vec2f): Vec4f {
  return color.sampleGrad(filter, uv, dx, dy);
}

function vertex(res: Material, value: Vertex): Varyings {
  return new Varyings(value.point, value.uv);
}

function fragment(res: Material, value: Varyings): Vec4f {
  const dx = new Vec2f(0.25, 0.0);
  const dy = new Vec2f(0.0, 0.25);
  if (value.uv.x > 0.5) {
    return res.color.sampleGrad(res.filter, value.uv, dx, dy);
  }
  return sampleColor(res.color, res.filter, value.uv, dx, dy);
}

const gradients = renderPipelineL(vertex, fragment, { format: "rgba8unorm" });

export async function main(): Promise<void> {
  const pixels: Vec4f[] = [new Vec4f(0.0, 0.0, 0.0, 1.0), new Vec4f(1.0, 0.5, 0.25, 1.0)];
  const color = new Texture2d<f32>(pixels, 2, 1);
  const filter = new Sampler("nearest");
  const uv = new Vec2f(0.75, 0.5);
  const grad = color.sampleGrad(filter, uv, new Vec2f(2.0, 0.0), new Vec2f(0.0, 2.0));
  const level = color.sampleLevel(filter, uv, 0.0);
  const equal = grad.x == level.x && grad.y == level.y && grad.z == level.z && grad.w == level.w;
  print(`equal=${equal}`);
  if (!equal) { print("FAIL host sample"); return; }

  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;

  device.pushErrorScope("validation");
  using pipeline = createRenderPipeline(
    device, gradients_WGSL, gradients_VERTEX_ENTRY, gradients_FRAGMENT_ENTRY,
    [gradients_LAYOUT0], [gradients_VERTEX_LAYOUT0], gradients,
  );
  if (await device.popErrorScope() != null) {
    print("pipeline:invalid");
    print("FAIL");
    return;
  }
  print("validation=null");
  print("PASS");
}
