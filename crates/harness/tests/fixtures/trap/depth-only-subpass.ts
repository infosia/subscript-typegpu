// expected-rule: RN27

import { createSubpassRenderPipeline } from "./typegpu";
import { gpu } from "./webgpu";

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  using layout = device.createSubpassPassLayout({
    colorAttachments: [{ format: "rgba8unorm" }],
    subpasses: [{ colorAttachmentIndices: [0] }],
  });
  using pipeline = createSubpassRenderPipeline(device, layout, 0, "", "vs", "", [], [], {
    format: "rgba8unorm",
    depthOnly: true,
    depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
  });
}
