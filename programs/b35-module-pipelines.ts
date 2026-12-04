// program: b35-module-pipelines
// purpose: create two module-owned materials and print their generated entry points
// exercises: LB6, RN10, T2
// questions: none

import { gpu, GPUAdapter, GPUDevice } from "./webgpu";
import { createUnlitPipeline } from "./m35/framework/unlit";
import { createHighlightPipeline } from "./m35/app/unlit";
import { surface_FRAGMENT_ENTRY as unlitEntry, surface_WGSL as unlitWgsl } from "./m35/framework/unlit.typegpu";
import { surface_FRAGMENT_ENTRY as highlightEntry, surface_WGSL as highlightWgsl } from "./m35/app/unlit.typegpu";

export async function main(): Promise<void> {
  const adapterResult: GPUAdapter | null = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); gpu.dispose(); return; }
  const deviceResult: GPUDevice | null = await adapterResult.requestDevice();
  if (deviceResult == null) { print("FAIL device"); adapterResult.dispose(); gpu.dispose(); return; }
  {
    using adapter = adapterResult;
    using device = deviceResult;
    device.pushErrorScope("validation");
    using unlit = createUnlitPipeline(device);
    using highlight = createHighlightPipeline(device);
    if (await device.popErrorScope() != null) { print("pipeline:invalid"); print("FAIL"); return; }
    print(`unlit.surface_FRAGMENT_ENTRY=${unlitEntry}`);
    print(`unlit.surface_WGSL_LINES=${unlitWgsl.split("\n").length}`);
    print(`highlight.surface_FRAGMENT_ENTRY=${highlightEntry}`);
    print(`highlight.surface_WGSL_LINES=${highlightWgsl.split("\n").length}`);
  }
  gpu.dispose();
  print("PASS");
}
