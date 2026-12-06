// program: x34-live-color-targets
// purpose: compare both color attachments with triangle coverage at each pixel center
// exercises: PI14, RN10, RN14, RN23
// questions: none

import { createRenderPipeline, renderPipeline } from "./typegpu";
import { Vec4f } from "./typegpu-types";
import { gpu } from "./webgpu";
import { Colors, draw, IMAGE_BYTES, ROW_BYTES, SIZE, vertices, vert } from "./m39-color-targets";
import {
  tri_FRAGMENT_ENTRY, tri_TARGET_FORMATS, tri_VERTEX_ENTRY, tri_VERTEX_LAYOUT0, tri_WGSL, Vertex_STRIDE,
} from "./x34-live-color-targets.typegpu";

function frag(): Colors {
  return new Colors(new Vec4f(1.0, 0.0, 0.0, 1.0), new Vec4f(0.0, 1.0, 0.0, 1.0));
}

const tri = renderPipeline(vert, frag, {
  format: "rgba8unorm", targets: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }],
});

function edge(a: i32, b: i32, x: f32, y: f32): f32 {
  const p = vertices[a].point;
  const q = vertices[b].point;
  return (q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x);
}

function checkPixels(pixels: u8[]): boolean {
  for (let y: i32 = 0; y < SIZE; y++) {
    const py = 1.0 - ((y as f32) + 0.5) * (2.0 / (SIZE as f32));
    for (let x: i32 = 0; x < SIZE; x++) {
      const px = ((x as f32) + 0.5) * (2.0 / (SIZE as f32)) - 1.0;
      const inside = edge(0, 1, px, py) > 0.0 && edge(1, 2, px, py) > 0.0 && edge(2, 0, px, py) > 0.0;
      for (let target: i32 = 0; target < 2; target++) {
        const r: u8 = inside && target == 0 ? 255 : 0;
        const g: u8 = inside && target == 1 ? 255 : 0;
        const i = target * IMAGE_BYTES + y * ROW_BYTES + x * 4;
        if (pixels[i] != r || pixels[i + 1] != g || pixels[i + 2] != 0 || pixels[i + 3] != 255) {
          print(`FAIL target=${target} x=${x} y=${y} expected=${r},${g},0,255 got=${pixels[i]},${pixels[i + 1]},${pixels[i + 2]},${pixels[i + 3]}`);
          return false;
        }
      }
    }
  }
  return true;
}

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
      print(`FAIL validation ${error.message.split("\n")[0]}`);
      return;
    }
    const pixels = await draw(device, pipeline, Vertex_STRIDE, tri_TARGET_FORMATS);
    if (pixels.length == 0) return;
    if (!checkPixels(pixels)) return;
  }
  gpu.dispose();
  print("PASS");
}
