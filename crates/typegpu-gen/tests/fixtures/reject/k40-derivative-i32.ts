// expected-rule: K40
// expected-message: `fwidth` does not accept `i32`
import { fwidth, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f) {} }

function vertex(value: Vertex): Varyings { return new Varyings(value.point); }

function fragment(): Vec4f {
  const value: i32 = 1;
  return new Vec4f(fwidth(value) as f32, 0.0, 0.0, 1.0);
}

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });
