// expected-rule: K38
// expected-message: vertex entry `vertex` reaches `discard()`
import { discard, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f) {} }

function stopFragment(): void {
  discard();
}

function vertex(value: Vertex): Varyings {
  stopFragment();
  return new Varyings(value.point);
}

function fragment(): Vec4f {
  stopFragment();
  return new Vec4f(1.0, 0.0, 0.0, 1.0);
}

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });
