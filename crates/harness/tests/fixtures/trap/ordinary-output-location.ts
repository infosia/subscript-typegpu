// expected-rule: RN24

import { createRenderPipeline } from "./typegpu";
import { gpu } from "./webgpu";

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  device.pushErrorScope("validation");
  using pipeline = createRenderPipeline(device, "", "vs", "fs", [], [], { format: "rgba8unorm", location: 1 });
  const error = await device.popErrorScope();
  if (error != null) print("FAIL validation");
}
