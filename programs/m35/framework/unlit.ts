// module: m35/framework/unlit
// purpose: build a red unlit material from a clip-space vertex
// exercises: LB6, RN1, RN10
// questions: none

import { createRenderPipeline, FragmentInvocation, RenderPipeline, renderPipeline, RenderPipelineSpec, VertexInvocation } from "../../typegpu";
import { Vec4f } from "../../typegpu-types";
import { GPUDevice } from "../../webgpu";
import { surface_FRAGMENT_ENTRY, surface_VERTEX_ENTRY, surface_VERTEX_LAYOUT0, surface_WGSL } from "./unlit.typegpu";

@ValueType
export class Vertex {
  constructor(public position: Vec4f) {}
}

@ValueType
export class Varyings {
  constructor(public position: Vec4f) {}
}

function unlitVertex(value: Vertex, ctx: VertexInvocation): Varyings {
  return new Varyings(value.position);
}

function unlitColor(value: Varyings, ctx: FragmentInvocation): Vec4f {
  return new Vec4f(1.0, 0.0, 0.0, 1.0);
}

const surface: RenderPipelineSpec = renderPipeline(unlitVertex, unlitColor, { format: "rgba8unorm" });

export function createUnlitPipeline(device: GPUDevice): RenderPipeline {
  return createRenderPipeline(device, surface_WGSL, surface_VERTEX_ENTRY, surface_FRAGMENT_ENTRY, [], [surface_VERTEX_LAYOUT0], surface);
}
