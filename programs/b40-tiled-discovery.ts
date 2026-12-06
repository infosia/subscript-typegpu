// program: b40-tiled-discovery
// purpose: report tiled feature support and adapter capabilities on Noop
// exercises: J19, L16
// questions: none

import { gpu, GPUTiledCapabilities } from "./webgpu";

export async function main(): Promise<void> {
  using instance = gpu;
  print(`tiled=${gpu.tiled}`);
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  print(`adapter.hasMultiSubpass=${adapter.hasMultiSubpass()}`);
  print(`device.hasMultiSubpass=${device.hasMultiSubpass()}`);
  const caps: GPUTiledCapabilities | null = adapter.tiledCapabilities();
  if (caps == null) { print("FAIL capabilities"); return; }
  print(`maxSubpasses=${caps.maxSubpasses}`);
  print(`maxSubpassColorAttachments=${caps.maxSubpassColorAttachments}`);
  print(`maxInputAttachments=${caps.maxInputAttachments}`);
  print(`estimatedTileMemoryBytes=${caps.estimatedTileMemoryBytes}`);
}
