// program: x36-live-subpass-api
// purpose: read the color copied between subpasses on Metal
// exercises: J16, J20, L17, PI14
// questions: none

import { gpu, GPUBufferUsage, GPUMapMode, GPUShaderStage, GPUTextureUsage } from "./webgpu";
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
  using readback = device.createBuffer({ size: 4, usage: GPUBufferUsage.COPY_DST + GPUBufferUsage.MAP_READ });
  encoder.copyTextureToBuffer({ texture: output }, { buffer: readback, bytesPerRow: 256, rowsPerImage: 1 }, { width: 1 });
  using command = encoder.finish();
  device.queue.submit([command]);
  const error = await device.popErrorScope();
  if (error != null) {
    print("pipeline:invalid");
    print("FAIL");
    return;
  }
  if (!await readback.mapAsync(GPUMapMode.READ, 0, 4)) { print("FAIL map"); return; }
  const bytes = readback.readMappedRange(0, 4);
  readback.unmap();
  if (bytes.length != 4) { print("FAIL readback length"); return; }
  print(`color=${bytes[0]},${bytes[1]},${bytes[2]},${bytes[3]}`);
  if (bytes[0] != 255 || bytes[1] != 0 || bytes[2] != 255 || bytes[3] != 255) {
    print("FAIL subpass color");
    return;
  }
  print("PASS");
}
