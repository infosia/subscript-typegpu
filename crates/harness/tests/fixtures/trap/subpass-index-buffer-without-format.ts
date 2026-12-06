// program: subpass-index-buffer-without-format
// purpose: prove RenderPipeline.setIndexBufferSubpass requires an index format
// exercises: PI14, RN18, RN26
// questions: none
// expected-rule: RN18

import { createSubpassRenderPipeline } from "./typegpu";
import { gpu, GPUBufferUsage, GPUTextureUsage } from "./webgpu";

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  device.pushErrorScope("validation");
  using layout = device.createSubpassPassLayout({
    colorAttachments: [{ format: "rgba8unorm" }],
    subpasses: [{ colorAttachmentIndices: [0] }],
  });
  const source = `
@vertex fn vs() -> @builtin(position) vec4f { return vec4f(0.0, 0.0, 0.0, 1.0); }
@fragment fn fs() -> @location(0) vec4f { return vec4f(1.0); }
`;
  using pipeline = createSubpassRenderPipeline(device, layout, 0, source, "vs", "fs", [], [], { format: "rgba8unorm" });
  const error = await device.popErrorScope();
  if (error != null) { print("pipeline:invalid"); print("FAIL"); return; }
  using indices = device.createBuffer({ size: 6, usage: GPUBufferUsage.INDEX });
  using target = device.createTexture({ size: { width: 1 }, format: "rgba8unorm", usage: GPUTextureUsage.RENDER_ATTACHMENT });
  using view = target.createView();
  using encoder = device.createCommandEncoder();
  using pass = encoder.beginSubpassRenderPass({
    passLayout: layout, extent: { width: 1 },
    colorAttachments: [{ view, loadOp: "clear", storeOp: "store" }],
  });
  pipeline.setIndexBufferSubpass(pass, indices);
}
