// expected-rule: K40
// expected-message: `dpdy()` is under non-uniform control from parameter `value`
import { dpdy, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f) {} }

function vertex(value: Vertex): Varyings { return new Varyings(value.point); }

function fragment(value: Varyings): Vec4f {
  if (value.position.x < 0.5) {
    return new Vec4f(0.0, 0.0, 0.0, 1.0);
  }
  return new Vec4f(dpdy(value.position.y), 0.0, 0.0, 1.0);
}

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });
