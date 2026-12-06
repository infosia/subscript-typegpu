// program: x38-live-subpass-outputs
// purpose: compare two current-pixel inputs and their sum with the host color calculation
// exercises: PI14, RN14, RN23-RN26
// questions: none

import { createSubpassRenderPipeline, InputAttachment, renderPipeline, renderPipelineL } from "./typegpu";
import { Vec4f } from "./typegpu-types";
import { gpu, GPUBufferUsage, GPUExtent3D, GPUMapMode, GPUTextureUsage } from "./webgpu";
import { CopyPoint, trianglePoints, Vertex, vertexBuffer } from "./m41-subpass-scene";
import {
  pair_FRAGMENT_ENTRY, pair_VERTEX_ENTRY, pair_VERTEX_LAYOUT0, pair_WGSL,
  sum_FRAGMENT_ENTRY, sum_LAYOUT0, sum_VERTEX_ENTRY, sum_VERTEX_LAYOUT0, sum_WGSL,
} from "./x38-live-subpass-outputs.typegpu";

@ValueType
class Colors {
  constructor(public base: Vec4f, public light: Vec4f) {}
}

class Inputs {
  constructor(public base: InputAttachment<f32>, public light: InputAttachment<f32>) {}
}

function vert(vertex: Vertex): CopyPoint {
  return new CopyPoint(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

function pairFrag(input: CopyPoint): Colors {
  const red: f32 = input.position.x < 2.0 ? 0.2 : 0.4;
  return new Colors(new Vec4f(red, 0.2, 0.0, 1.0), new Vec4f(0.2, 0.0, 0.6, 0.0));
}

function sumVert(res: Inputs, vertex: Vertex): CopyPoint {
  return vert(vertex);
}

function sumFrag(res: Inputs): Vec4f {
  return res.base.load().add(res.light.load());
}

const pair = renderPipeline(vert, pairFrag, {
  format: "rgba8unorm", targets: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }],
});
const sum = renderPipelineL(sumVert, sumFrag, { format: "rgba8unorm", location: 2 });

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  if (!gpu.tiled || !device.hasMultiSubpass()) { print("FAIL tiled support"); return; }
  device.pushErrorScope("validation");
  using layout = device.createSubpassPassLayout({
    colorAttachments: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }, { format: "rgba8unorm" }],
    subpasses: [
      { colorAttachmentIndices: [0, 1] },
      { colorAttachmentIndices: [2], inputAttachments: [
        { group: 0, binding: 0, sourceSubpass: 0, sourceAttachment: 0 },
        { group: 0, binding: 1, sourceSubpass: 0, sourceAttachment: 1 },
      ] },
    ],
    dependencies: [{ srcSubpass: 0, dstSubpass: 1, dependencyType: "color-to-input", byRegion: true }],
  });
  using write = createSubpassRenderPipeline(
    device, layout, 0, pair_WGSL, pair_VERTEX_ENTRY, pair_FRAGMENT_ENTRY,
    [], [pair_VERTEX_LAYOUT0], pair,
  );
  using resolve = createSubpassRenderPipeline(
    device, layout, 1, sum_WGSL, sum_VERTEX_ENTRY, sum_FRAGMENT_ENTRY,
    [sum_LAYOUT0], [sum_VERTEX_LAYOUT0], sum,
  );
  using triangle = vertexBuffer(device, trianglePoints);
  const extent: GPUExtent3D = { width: 4 };
  const transient = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TRANSIENT_ATTACHMENT;
  using base = device.createTexture({ size: extent, format: "rgba8unorm", usage: transient });
  using light = device.createTexture({ size: extent, format: "rgba8unorm", usage: transient });
  using output = device.createTexture({ size: extent, format: "rgba8unorm", usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC });
  using baseView = base.createView();
  using lightView = light.createView();
  using outputView = output.createView();
  using encoder = device.createCommandEncoder();
  using pass = encoder.beginSubpassRenderPass({
    passLayout: layout, extent,
    colorAttachments: [
      { view: baseView, loadOp: "clear", storeOp: "discard" },
      { view: lightView, loadOp: "clear", storeOp: "discard" },
      { view: outputView, loadOp: "clear", storeOp: "store" },
    ],
  });
  write.bindSubpass(pass, [], [triangle]);
  pass.draw(3);
  pass.nextSubpass();
  resolve.bindSubpass(pass, [], [triangle]);
  pass.draw(3);
  pass.end();
  using readback = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_DST + GPUBufferUsage.MAP_READ });
  encoder.copyTextureToBuffer({ texture: output }, { buffer: readback, bytesPerRow: 256, rowsPerImage: 1 }, extent);
  using command = encoder.finish();
  device.queue.submit([command]);
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }
  if (!await readback.mapAsync(GPUMapMode.READ, 0, 16)) { print("FAIL map"); return; }
  const bytes = readback.readMappedRange(0, 16);
  readback.unmap();
  if (bytes.length != 16) { print("FAIL readback length"); return; }
  for (let x: i32 = 0; x < 4; x++) {
    const baseRed: u8 = x < 2 ? 51 : 102;
    const red: u8 = baseRed + 51;
    const i = 4 * x;
    if (bytes[i] != red || bytes[i + 1] != 51 || bytes[i + 2] != 153 || bytes[i + 3] != 255) {
      print(`FAIL x=${x} expected=${red},51,153,255 got=${bytes[i]},${bytes[i + 1]},${bytes[i + 2]},${bytes[i + 3]}`);
      return;
    }
  }
  print("PASS");
}
