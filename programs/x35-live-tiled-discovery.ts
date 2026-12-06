// program: x35-live-tiled-discovery
// purpose: report tiled feature support and adapter capabilities on Metal
// exercises: J19, L16
// questions: none

import { gpu } from "./webgpu";

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  const adapterFeature = adapter.hasMultiSubpass();
  print(`adapter.hasMultiSubpass=${adapterFeature}`);
  const deviceFeature = device.hasMultiSubpass();
  print(`device.hasMultiSubpass=${deviceFeature}`);
  const caps = adapter.tiledCapabilities();
  if (caps == null) { print("FAIL capabilities"); return; }
  const multiple = caps.maxSubpasses >= 2;
  print(`maxSubpasses>=2=${multiple}`);
  print(adapterFeature && deviceFeature && multiple ? "PASS" : "FAIL tiled discovery");
}
