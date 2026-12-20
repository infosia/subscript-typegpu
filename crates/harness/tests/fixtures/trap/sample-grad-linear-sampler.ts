// program: sample-grad-linear-sampler
// purpose: check the host trap from sampleGrad with a linear sampler
// exercises: TX22, TX23
// questions: none
// expected-rule: TX3

import { Sampler, Texture2d } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";

export function main(): void {
  const texture = new Texture2d<f32>([new Vec4f(1.0, 0.0, 0.0, 1.0)], 1, 1);
  const sampler = new Sampler("linear");
  texture.sampleGrad(sampler, new Vec2f(0.5, 0.5), new Vec2f(1.0, 0.0), new Vec2f(0.0, 1.0));
}
