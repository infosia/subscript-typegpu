// module: m35/app/unlit
// purpose: build a highlight material with a uniform color
// exercises: LB6, RN9, RN10
// questions: none

import { createRenderPipeline, FragmentInvocation, RenderPipeline, renderPipelineL, RenderPipelineSpec, Uniform, VertexInvocation } from "../../typegpu";
import { Vec4f } from "../../typegpu-types";
import { GPUDevice } from "../../webgpu";
import { Varyings, Vertex } from "../framework/unlit";
import { surface_FRAGMENT_ENTRY, surface_LAYOUT0, surface_VERTEX_ENTRY, surface_VERTEX_LAYOUT0, surface_WGSL } from "./unlit.typegpu";

@ValueType
export class Tint {
  constructor(public color: Vec4f) {}
}

class HighlightLayout {
  constructor(public tint: Uniform<Tint>) {}
}

function highlightVertex(res: HighlightLayout, value: Vertex, ctx: VertexInvocation): Varyings {
  return new Varyings(value.position);
}

function highlightColor(res: HighlightLayout, value: Varyings, ctx: FragmentInvocation): Vec4f {
  return res.tint.$.color;
}

const surface: RenderPipelineSpec = renderPipelineL(highlightVertex, highlightColor, { format: "rgba8unorm" });

export function createHighlightPipeline(device: GPUDevice): RenderPipeline {
  return createRenderPipeline(device, surface_WGSL, surface_VERTEX_ENTRY, surface_FRAGMENT_ENTRY, [surface_LAYOUT0], [surface_VERTEX_LAYOUT0], surface);
}
