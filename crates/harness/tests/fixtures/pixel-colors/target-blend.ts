import { RenderPipelineSpec } from "./typegpu";
import { Vec4f } from "./typegpu-types";

const spec: RenderPipelineSpec = {
  format: "rgba8unorm",
  targets: [
    { format: "rgba8unorm" },
    { format: "rgba8unorm", blend: { color: {}, alpha: {} } },
  ],
};
const color = new Vec4f(0.25, 0.0, 0.0, 1.0);
export function main(): void {}
