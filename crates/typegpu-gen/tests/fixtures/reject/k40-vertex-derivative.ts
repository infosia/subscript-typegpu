// expected-rule: K40
// expected-message: vertex entry `vertex` reaches `dpdx()`
import { dpdx, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f) {} }

function vertex(value: Vertex): Varyings {
  return new Varyings(dpdx(value.point));
}

function fragment(): Vec4f { return new Vec4f(1.0, 0.0, 0.0, 1.0); }

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });
