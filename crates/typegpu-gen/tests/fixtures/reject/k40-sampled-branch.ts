// expected-rule: K40
// expected-message: `dpdxFine()` is under non-uniform control from binding `source`
import { Sampler, Texture2d, dpdxFine, renderPipelineL } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f) {} }

class Layout {
  constructor(public source: Texture2d<f32>, public nearest: Sampler) {}
}

function vertex(res: Layout, value: Vertex): Varyings { return new Varyings(value.point); }

function fragment(res: Layout, value: Varyings): Vec4f {
  const sample = res.source.sample(res.nearest, new Vec2f(0.5, 0.5));
  if (sample.x < 0.5) {
    return new Vec4f(dpdxFine(value.position.x), 0.0, 0.0, 1.0);
  }
  return new Vec4f(0.0, 0.0, 0.0, 1.0);
}

const pipeline = renderPipelineL(vertex, fragment, { format: "rgba8unorm" });
