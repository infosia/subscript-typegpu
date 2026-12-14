// program: depth-cube-linear-sampler
// purpose: prove host cube depth comparison requires the nearest filter
// exercises: TX20
// questions: none
// expected-rule: TX20

import { ComparisonSampler, TextureDepthCube } from "./typegpu";
import { Vec3f } from "./typegpu-types";

export function main(): void {
  const cube = new TextureDepthCube([0.5, 0.5, 0.5, 0.5, 0.5, 0.5], 1);
  const sampler = new ComparisonSampler("less-equal", "linear");
  cube.sampleCompareLevel(sampler, new Vec3f(1.0, 0.0, 0.0), 0.5);
}
