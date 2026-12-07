// module: m42/other
// purpose: build the green material with its own vertex schema and bindings
// exercises: LB5, LB6, RN9, RN10
// questions: none

import { createRenderPipeline, FragmentInvocation, RenderPipeline, renderPipelineL, RenderPipelineSpec, Uniform, VertexInvocation } from "../typegpu";
import { Vec4f } from "../typegpu-types";
import { GPUDevice } from "../webgpu";
import { surface_FRAGMENT_ENTRY, surface_LAYOUT0, surface_VERTEX_ENTRY, surface_VERTEX_LAYOUT0, surface_WGSL } from "./other.typegpu";

@ValueType
export class Point {
  constructor(public position: Vec4f, public color: Vec4f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f, public color: Vec4f) {}
}

class Inputs {
  constructor(public green: Uniform<Vec4f>) {}
}

function vertex(res: Inputs, value: Point, ctx: VertexInvocation): Varyings {
  return new Varyings(value.position, value.color);
}

function fragment(res: Inputs, value: Varyings, ctx: FragmentInvocation): Vec4f {
  return new Vec4f(0.0, value.color.y * res.green.$.y, 0.0, 1.0);
}

const surface: RenderPipelineSpec = renderPipelineL(vertex, fragment, { format: "rgba8unorm" });

export function createGreenPipeline(device: GPUDevice): RenderPipeline {
  return createRenderPipeline(device, surface_WGSL, surface_VERTEX_ENTRY, surface_FRAGMENT_ENTRY, [surface_LAYOUT0], [surface_VERTEX_LAYOUT0], surface);
}
