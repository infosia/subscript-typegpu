// program: discard-on-host
// purpose: prove that calling a fragment function on the host traps at discard
// exercises: K38
// questions: none
// expected-rule: K38

import { discard, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f) {} }

function vertex(value: Vertex): Varyings { return new Varyings(value.point); }

function fragment(): Vec4f {
  discard();
  return new Vec4f(1.0, 0.0, 0.0, 1.0);
}

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });

export function main(): void {
  fragment();
}
