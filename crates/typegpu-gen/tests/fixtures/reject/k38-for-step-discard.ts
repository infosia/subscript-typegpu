// expected-rule: K38
// expected-message: `discard()` is legal only as a statement in a body
import { discard, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f) {} }

function vertex(value: Vertex): Varyings { return new Varyings(value.point); }

function fragment(input: Varyings): Vec4f {
  for (let i: f32 = 0.0; i < input.position.x; discard()) {
    i += 1.0;
  }
  return new Vec4f(1.0, 0.0, 0.0, 1.0);
}

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });
