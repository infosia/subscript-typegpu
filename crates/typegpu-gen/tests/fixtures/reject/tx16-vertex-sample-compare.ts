// expected-rule: TX16
// expected-message: TextureDepth2d.sampleCompare is legal only in a fragment kernel
import { ComparisonSampler, FragmentInvocation, RenderPipelineSpec, TextureDepth2d, VertexInvocation, renderPipelineL } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";

class Layout {
  constructor(public source: TextureDepth2d, public comparison: ComparisonSampler) {}
}

@ValueType
class Vertex {
  constructor(public position: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

function vertex(res: Layout, value: Vertex, ctx: VertexInvocation): Varyings {
  const result = res.source.sampleCompare(res.comparison, new Vec2f(0.5, 0.5), 0.5);
  return new Varyings(new Vec4f(value.position.x, value.position.y, result, 1.0));
}

function fragment(res: Layout, value: Varyings, ctx: FragmentInvocation): Vec4f {
  return new Vec4f(0.0, 0.0, 0.0, 1.0);
}

const pipeline: RenderPipelineSpec = renderPipelineL(vertex, fragment, { format: "rgba8unorm" });
