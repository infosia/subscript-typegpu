// expected-rule: RN27

import { createRenderPipeline, RenderPipelineSpec } from "./typegpu";
import { gpu } from "./webgpu";

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  const spec: RenderPipelineSpec = {
    format: "rgba8unorm",
    depthOnly: true,
    depthStencil: null,
  };
  using pipeline = createRenderPipeline(device, "", "vs", "", [], [], spec);
}
