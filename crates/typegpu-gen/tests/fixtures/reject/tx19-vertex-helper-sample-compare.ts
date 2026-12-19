// expected-rule: TX19
// expected-message: TextureDepthCube.sampleCompare is legal only in a fragment kernel
import { ComparisonSampler, renderPipelineL, TextureDepthCube } from "./typegpu";
import { Vec2f, Vec3f, Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec2f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f) {} }

class Layout { constructor(public source: TextureDepthCube, public filter: ComparisonSampler) {} }
function compare(source: TextureDepthCube, filter: ComparisonSampler): f32 {
  return source.sampleCompare(filter, new Vec3f(1.0, 0.0, 0.0), 0.5);
}
function vertex(res: Layout, input: Vertex): Varyings {
  return new Varyings(new Vec4f(input.point.x, input.point.y, compare(res.source, res.filter), 1.0));
}
function fragment(res: Layout): Vec4f {
  const value = compare(res.source, res.filter);
  return new Vec4f(value, value, value, 1.0);
}
const pipeline = renderPipelineL(vertex, fragment, { format: "rgba16float" });
