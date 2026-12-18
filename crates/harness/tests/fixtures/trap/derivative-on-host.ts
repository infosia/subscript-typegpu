// program: derivative-on-host
// purpose: check the trap from a fragment derivative on the host
// exercises: K40
// questions: none
// expected-rule: K40

import { dpdx, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType
class Vertex { constructor(public point: Vec4f) {} }

@ValueType
class Varyings { constructor(public position: Vec4f) {} }

function vertex(value: Vertex): Varyings { return new Varyings(value.point); }

function fragment(value: Varyings): Vec4f {
  return dpdx(value.position);
}

const pipeline = renderPipeline(vertex, fragment, { format: "rgba8unorm" });

export function main(): void {
  fragment(new Varyings(new Vec4f(0.0, 0.0, 0.0, 1.0)));
}
