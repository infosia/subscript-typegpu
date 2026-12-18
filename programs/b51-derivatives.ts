// program: b51-derivatives
// purpose: create pipelines that use fragment derivatives
// exercises: K29, K40, K41, PI14
// questions: none

import {
  Uniform, createRenderPipeline, dpdx, dpdxCoarse, dpdxFine, dpdy, dpdyCoarse, dpdyFine,
  fwidth, fwidthCoarse, fwidthFine, renderPipeline, renderPipelineL,
} from "./typegpu";
import { Vec4f } from "./typegpu-types";
import { gpu } from "./webgpu";
import { leafMip } from "./m51-derivatives";
import {
  derivatives_FRAGMENT_ENTRY, derivatives_VERTEX_ENTRY, derivatives_VERTEX_LAYOUT0, derivatives_WGSL,
  uniformBranch_FRAGMENT_ENTRY, uniformBranch_LAYOUT0,
  uniformBranch_VERTEX_ENTRY, uniformBranch_VERTEX_LAYOUT0, uniformBranch_WGSL,
} from "./b51-derivatives.typegpu";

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

function fragment(value: Varyings): Vec4f {
  const scalar = value.position.x;
  const pair = value.position.xy;
  const triple = value.position.xyz;
  const quad = value.position;
  return new Vec4f(
    dpdx(scalar) + dpdxCoarse(scalar) + dpdxFine(scalar) +
      dpdy(scalar) + dpdyCoarse(scalar) + dpdyFine(scalar) +
      fwidth(scalar) + fwidthCoarse(scalar) + fwidthFine(scalar),
    dpdx(pair).x + dpdxCoarse(pair).x + dpdxFine(pair).x +
      dpdy(pair).y + dpdyCoarse(pair).y + dpdyFine(pair).y +
      fwidth(pair).x + fwidthCoarse(pair).x + fwidthFine(pair).x,
    dpdx(triple).x + dpdxCoarse(triple).x + dpdxFine(triple).x +
      dpdy(triple).y + dpdyCoarse(triple).y + dpdyFine(triple).y +
      fwidth(triple).z + fwidthCoarse(triple).z + fwidthFine(triple).z,
    dpdx(quad).x + dpdxCoarse(quad).x + dpdxFine(quad).x +
      dpdy(quad).y + dpdyCoarse(quad).y + dpdyFine(quad).y +
      fwidth(quad).w + fwidthCoarse(quad).w + fwidthFine(quad).w,
  );
}

class MaterialLayout {
  constructor(public size: Uniform<f32>) {}
}

function materialVertex(res: MaterialLayout, value: Vertex): Varyings {
  return vertex(value);
}

function materialFragment(res: MaterialLayout, value: Varyings): Vec4f {
  const mip = leafMip(value.position.xy, res.size.$);
  let slope: f32 = 0.0;
  if (res.size.$ > 1.0) {
    slope = dpdx(value.position.x);
  }
  return new Vec4f(mip, slope, 0.0, 1.0);
}

const derivatives = renderPipeline(vertex, fragment, { format: "rgba8unorm" });
const uniformBranch = renderPipelineL(materialVertex, materialFragment, { format: "rgba8unorm" });

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;

  device.pushErrorScope("validation");
  using derivativesPipeline = createRenderPipeline(
    device, derivatives_WGSL, derivatives_VERTEX_ENTRY, derivatives_FRAGMENT_ENTRY,
    [], [derivatives_VERTEX_LAYOUT0], derivatives,
  );
  using uniformBranchPipeline = createRenderPipeline(
    device, uniformBranch_WGSL, uniformBranch_VERTEX_ENTRY, uniformBranch_FRAGMENT_ENTRY,
    [uniformBranch_LAYOUT0], [uniformBranch_VERTEX_LAYOUT0], uniformBranch,
  );
  if (await device.popErrorScope() != null) {
    print("pipeline:invalid");
    print("FAIL");
    return;
  }
  print("validation=null");
  print("PASS");
}
