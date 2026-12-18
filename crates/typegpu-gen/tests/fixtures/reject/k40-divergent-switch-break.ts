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
  const choice: i32 = 0;
  let slope: f32 = 0.0;
  switch (choice) {
    case 0:
      if (value.ramp < 0.5) {
        break;
      }
      slope += dpdx(value.ramp);
      break;
    default:
      break;
  }
  return new Vec4f(slope, 0.0, 0.0, 1.0);
}

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });
