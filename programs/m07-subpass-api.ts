// module: m07-subpass-api
// purpose: create the shared pass layout and draw the two-subpass scene
// exercises: J20, L17
// questions: none

import { GPUBindGroupLayout, GPUBufferUsage, GPUDevice, GPURenderPipelineDescriptor, GPUShaderModule, GPUShaderStage, GPUVertexState, GPUSubpassPassLayout, GPUSubpassRenderPassDescriptor, GPUSubpassRenderPassEncoder, GPUTextureView } from "./webgpu";

export function createLayout(device: GPUDevice): GPUSubpassPassLayout {
  return device.createSubpassPassLayout({
    colorAttachments: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }],
    depthStencilAttachment: { format: "depth32float" },
    subpasses: [
      { colorAttachmentIndices: [0], usesDepthStencil: true },
      { colorAttachmentIndices: [1], inputAttachments: [{ group: 0, binding: 0, sourceSubpass: 0, sourceAttachment: 0 }] },
    ],
    dependencies: [{ srcSubpass: 0, dstSubpass: 1, dependencyType: "color-to-input" }],
  });
}

export function passDescriptor(layout: GPUSubpassPassLayout, color: GPUTextureView, output: GPUTextureView, depth: GPUTextureView): GPUSubpassRenderPassDescriptor {
  return {
    passLayout: layout, extent: { width: 1 },
    colorAttachments: [
      { view: color, loadOp: "clear", storeOp: "discard" },
      { view: output, loadOp: "clear", storeOp: "store" },
    ],
    depthStencilAttachment: { view: depth, depthLoadOp: "clear", depthStoreOp: "discard", depthClearValue: 1 },
  };
}

export function drawSubpasses(device: GPUDevice, layout: GPUSubpassPassLayout, inputs: GPUBindGroupLayout, pass: GPUSubpassRenderPassEncoder, write: GPUShaderModule, read: GPUShaderModule): void {
  using colors = device.createBuffer({ size: 16, usage: GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_DST });
  device.queue.writeBufferF32(colors, 0, [1.0, 0.0, 1.0, 1.0]);
  using colorLayout = device.createBindGroupLayout({
    entries: [{ binding: 0, visibility: GPUShaderStage.FRAGMENT, buffer: { type: "read-only-storage" } }],
  });
  using colorGroup = device.createBindGroup({ layout: colorLayout, entries: [{ binding: 0, buffer: colors }] });
  using writeLayout = device.createPipelineLayout({ bindGroupLayouts: [colorLayout] });
  using readLayout = device.createPipelineLayout({ bindGroupLayouts: [inputs] });
  using vertices = device.createBuffer({ size: 24, usage: GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST });
  device.queue.writeBufferF32(vertices, 0, [-1.0, -3.0, -1.0, 1.0, 3.0, 1.0]);
  const vertex: GPUVertexState = {
    module: write, entryPoint: "vs",
    buffers: [{ arrayStride: 8, attributes: [{ format: "float32x2", offset: 0, shaderLocation: 0 }] }],
  };
  const first: GPURenderPipelineDescriptor = {
    layout: writeLayout,
    vertex: vertex,
    fragment: { module: write, entryPoint: "fs", targets: [{ format: "rgba8unorm" }] },
    depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
  };
  using forward = device.createSubpassRenderPipeline(first, layout, 0);
  using resolve = device.createSubpassRenderPipeline({
    layout: readLayout, vertex: vertex,
    fragment: { module: read, entryPoint: "fs", targets: [{ format: "rgba8unorm" }] },
  }, layout, 1);
  using indices = device.createBuffer({ size: 8, usage: GPUBufferUsage.INDEX + GPUBufferUsage.COPY_DST });
  device.queue.writeBuffer(indices, 0, [0, 0, 1, 0, 2, 0, 0, 0]);
  pass.setPipeline(forward);
  pass.setBindGroup(0, colorGroup);
  pass.setVertexBuffer(0, vertices, 0, 24);
  pass.setIndexBuffer(indices, "uint16", 0, 6);
  pass.setViewport(0, 0, 1, 1, 0, 1);
  pass.setScissorRect(0, 0, 1, 1);
  pass.drawIndexed(3);
  pass.nextSubpass();
  pass.setPipeline(resolve);
  pass.setVertexBuffer(0, vertices, 0, 24);
  pass.draw(3);
  pass.end();
}
