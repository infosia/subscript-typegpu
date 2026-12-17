// program: b49-fragment-discard
// purpose: create pipelines that discard directly, through a helper, and with two color outputs
// exercises: K38, K39, PI14, RN23
// questions: none

import { createRenderPipeline, discard, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";
import { gpu } from "./webgpu";
import { Colors } from "./m39-color-targets";
import {
  direct_FRAGMENT_ENTRY, direct_TARGET_FORMATS, direct_VERTEX_ENTRY, direct_VERTEX_LAYOUT0, direct_WGSL,
  helper_FRAGMENT_ENTRY, helper_TARGET_FORMATS, helper_VERTEX_ENTRY, helper_VERTEX_LAYOUT0, helper_WGSL,
  pair_FRAGMENT_ENTRY, pair_TARGET_FORMATS, pair_VERTEX_ENTRY, pair_VERTEX_LAYOUT0, pair_WGSL,
} from "./b49-fragment-discard.typegpu";

@ValueType
class Vertex {
  constructor(public point: Vec4f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

function vertex(value: Vertex): Varyings {
  return new Varyings(value.point);
}

function directFragment(value: Varyings): Vec4f {
  if (value.position.x < 1.0) {
    discard();
  }
  return new Vec4f(1.0, 0.0, 0.0, 1.0);
}

function discardLeft(x: f32): void {
  if (x < 1.0) {
    discard();
  }
}

function helperFragment(value: Varyings): Vec4f {
  discardLeft(value.position.x);
  return new Vec4f(0.0, 1.0, 0.0, 1.0);
}

function pairFragment(value: Varyings): Colors {
  if (value.position.x < 1.0) {
    discard();
  }
  return new Colors(new Vec4f(1.0, 0.0, 0.0, 1.0), new Vec4f(0.0, 1.0, 0.0, 1.0));
}

const direct = renderPipeline(vertex, directFragment, { format: "rgba8unorm" });
const helper = renderPipeline(vertex, helperFragment, { format: "rgba8unorm" });
const pair = renderPipeline(vertex, pairFragment, {
  format: "rgba8unorm", targets: [{ format: "rgba8unorm" }, { format: "rgba16float" }],
});

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;

  device.pushErrorScope("validation");
  using directPipeline = createRenderPipeline(
    device, direct_WGSL, direct_VERTEX_ENTRY, direct_FRAGMENT_ENTRY, [], [direct_VERTEX_LAYOUT0], direct,
  );
  using helperPipeline = createRenderPipeline(
    device, helper_WGSL, helper_VERTEX_ENTRY, helper_FRAGMENT_ENTRY, [], [helper_VERTEX_LAYOUT0], helper,
  );
  using pairPipeline = createRenderPipeline(
    device, pair_WGSL, pair_VERTEX_ENTRY, pair_FRAGMENT_ENTRY, [], [pair_VERTEX_LAYOUT0], pair,
  );
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }

  print(`direct: ${direct_VERTEX_ENTRY},${direct_FRAGMENT_ENTRY} ${direct_TARGET_FORMATS[0]}`);
  print(`helper: ${helper_VERTEX_ENTRY},${helper_FRAGMENT_ENTRY} ${helper_TARGET_FORMATS[0]}`);
  print(`pair: ${pair_VERTEX_ENTRY},${pair_FRAGMENT_ENTRY} ${pair_TARGET_FORMATS[0]},${pair_TARGET_FORMATS[1]}`);
  print("validation=null");
  print("PASS");
}
