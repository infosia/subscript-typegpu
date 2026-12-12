// program: comparison-sampler-missing-compare
// purpose: prove a comparison sampler descriptor requires a compare function
// exercises: TX17
// questions: none
// expected-rule: TX17

import { comparisonSamplerFromDescriptor } from "./typegpu";

export function main(): void {
  comparisonSamplerFromDescriptor({ magFilter: "linear" });
}
