// expected-rule: K40
// expected-message: call to helper `mip` that reaches `dpdx()` at k40-divergent-helper.ts:15:10 is under non-uniform control from parameter `value`
import { dpdx, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f, public ramp: f32) {} }

function vertex(value: Vertex): Varyings { return new Varyings(value.point, value.point.x); }

function slope(ramp: f32): f32 {
  return dpdx(ramp);
}

function mip(ramp: f32): f32 {
  return slope(ramp);
}

function fragment(value: Varyings): Vec4f {
  if (value.ramp < 0.5) {
    return new Vec4f(mip(value.ramp), 0.0, 0.0, 1.0);
  }
  return new Vec4f(0.0, 0.0, 0.0, 1.0);
}

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });
