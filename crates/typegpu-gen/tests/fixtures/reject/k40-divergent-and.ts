// expected-rule: K40
// expected-message: `dpdx()` is under non-uniform control from parameter `value`
import { dpdx, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f, public ramp: f32) {} }

function vertex(value: Vertex): Varyings { return new Varyings(value.point, value.point.x); }

function fragment(value: Varyings): Vec4f {
  const visible = value.ramp < 0.5 && dpdx(value.ramp) > 0.0;
  return new Vec4f(visible ? 1.0 : 0.0, 0.0, 0.0, 1.0);
}

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });
