// program: a07-subpass-api
// purpose: exercise tiled commands, device validation, and disposed wrapper guards
// exercises: J16, J20, L17, PI14
// questions: none

import { gpu, GPUBufferUsage, GPUShaderStage, GPUTextureUsage } from "./webgpu";
import { createLayout, drawSubpasses, passDescriptor } from "./m07-subpass-api";

const writeCode = `
@group(0) @binding(0) var<storage, read> fillColor: vec4f;
@vertex fn vs(@location(0) position: vec2f) -> @builtin(position) vec4f {
  return vec4f(position, 0, 1);
}
@fragment fn fs() -> @location(0) vec4f { return fillColor; }
`;
const readCode = `
enable chromium_internal_input_attachments;
@group(0) @binding(0) @input_attachment_index(0) var source: input_attachment<f32>;
@fragment fn fs() -> @location(1) vec4f { return inputAttachmentLoad(source); }
`;

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  device.pushErrorScope("validation");
  using write = device.createShaderModule({ code: writeCode });
  using read = device.createShaderModule({ code: readCode });
  using layout = createLayout(device);
  const transient = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TRANSIENT_ATTACHMENT;
  using color = device.createTexture({ size: { width: 1 }, format: "rgba8unorm", usage: transient });
  using depth = device.createTexture({ size: { width: 1 }, format: "depth32float", usage: transient });
  using output = device.createTexture({ size: { width: 1 }, format: "rgba8unorm", usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC });
  using colorView = color.createView();
  using outputView = output.createView();
  using depthView = depth.createView();
  const descriptor = passDescriptor(layout, colorView, outputView, depthView);
  using inputs = device.createBindGroupLayout({
    entries: [{ binding: 0, visibility: GPUShaderStage.FRAGMENT, inputAttachment: {} }],
  });
  using encoder = device.createCommandEncoder();
  using pass = encoder.beginSubpassRenderPass(descriptor);
  drawSubpasses(device, layout, inputs, pass, write, read);
  using command = encoder.finish();
  device.queue.submit([command]);
  const error = await device.popErrorScope();
  if (error != null) {
    print("pipeline:invalid");
    print("FAIL");
    return;
  }
  print("validation=null");

  using source = device.createBuffer({ size: 4, usage: GPUBufferUsage.COPY_SRC });
  using destination = device.createBuffer({ size: 4, usage: GPUBufferUsage.COPY_DST });
  using late = device.createCommandEncoder();
  late.copyBufferToBuffer(source, 0, destination, 0, 4);
  using rejected = late.beginSubpassRenderPass(descriptor);
  // yawgpu reports the encoder's first recorded error at finish.
  using rejectedCommand = late.finish();
  const orderError = device.nextUncapturedError();
  if (orderError == null) { print("FAIL missing encoder error"); return; }
  if (!orderError.message.includes("first command encoder operation")) {
    print("FAIL unexpected encoder error");
    return;
  }
  print(`afterCopy=${orderError.type}`);

  layout.dispose();
  using disposedResult = late.beginSubpassRenderPass(descriptor);
  print(gpu.nextUsageError() ?? "FAIL missing usage error");
  pass.dispose();
  pass.draw(3);
  print(gpu.nextUsageError() ?? "FAIL missing usage error");
}
