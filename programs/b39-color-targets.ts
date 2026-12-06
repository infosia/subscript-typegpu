// program: b39-color-targets
// purpose: draw one triangle and print its target formats and shader line count
// exercises: PI14, RN10, RN13, RN23
// questions: none

import { createRenderPipeline, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";
import { gpu } from "./webgpu";
import { Colors, submitTriangle, vert } from "./m39-color-targets";
import {
  tri_FRAGMENT_ENTRY, tri_TARGET_FORMATS, tri_VERTEX_ENTRY, tri_VERTEX_LAYOUT0, tri_WGSL, Vertex_STRIDE,
} from "./b39-color-targets.typegpu";

function frag(): Colors {
  return new Colors(new Vec4f(1.0, 0.0, 0.0, 1.0), new Vec4f(0.0, 1.0, 0.0, 1.0));
}

const tri = renderPipeline(vert, frag, {
  format: "rgba8unorm", targets: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }],
});

export async function main(): Promise<void> {
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); gpu.dispose(); return; }
  const deviceResult = await adapterResult.requestDevice();
  if (deviceResult == null) { print("FAIL device"); adapterResult.dispose(); gpu.dispose(); return; }
  {
    using adapter = adapterResult;
    using device = deviceResult;
    device.pushErrorScope("validation");
    using pipeline = createRenderPipeline(device, tri_WGSL, tri_VERTEX_ENTRY, tri_FRAGMENT_ENTRY, [], [tri_VERTEX_LAYOUT0], tri);
    const error = await device.popErrorScope();
    if (error != null) {
      print("pipeline:invalid");
      print("FAIL");
      return;
    }
    print("pipeline:created");
    print(`tri_TARGET_FORMATS=${tri_TARGET_FORMATS[0]},${tri_TARGET_FORMATS[1]}`);
    print(`tri_WGSL_LINES=${tri_WGSL.split("\n").length}`);
    submitTriangle(device, pipeline, Vertex_STRIDE, tri_TARGET_FORMATS, null);
    const submitError = device.nextUncapturedError();
    if (submitError != null) {
      print(`FAIL ${submitError.message.split("\n")[0]}`);
      return;
    }
    print("render:submitted");
  }
  gpu.dispose();
  print("PASS");
}
