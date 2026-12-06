// module: m41-subpass-scene
// purpose: share the indexed scene and its tiled pass with the pixel comparison
// exercises: RN14, RN24-RN26
// questions: none

import { InputAttachment, RenderPipeline, Storage, VertexInvocation } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
import { GPUBindGroup, GPUBuffer, GPUBufferUsage, GPUDevice, GPUExtent3D, GPUSubpassPassLayout, GPUTextureUsage, GPUTextureView } from "./webgpu";

@ValueType
export class Vertex {
  constructor(public point: Vec2f) {}
}

@ValueType
export class ColorPoint {
  constructor(public position: Vec4f, public color: Vec4f) {}
}

@ValueType
export class CopyPoint {
  constructor(public position: Vec4f) {}
}

export class Scene {
  constructor(public colors: Storage<Vec4f>) {}
}

export class CopyInputs {
  constructor(public source: InputAttachment<f32>) {}
}

export function sceneVert(res: Scene, vertex: Vertex, ctx: VertexInvocation): ColorPoint {
  const instance = ctx.instanceIndex as f32;
  return new ColorPoint(
    new Vec4f(vertex.point.x + instance * 0.5, vertex.point.y, 0.25 + instance * 0.5, 1.0),
    res.colors[ctx.instanceIndex],
  );
}

export function sceneFrag(res: Scene, input: ColorPoint): Vec4f {
  return input.color;
}

export function copyVert(res: CopyInputs, vertex: Vertex): CopyPoint {
  return new CopyPoint(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

export function copyFrag(res: CopyInputs): Vec4f {
  return res.source.load();
}

export const extent: GPUExtent3D = { width: 64, height: 4 };

export function createLayout(device: GPUDevice): GPUSubpassPassLayout {
  return device.createSubpassPassLayout({
    colorAttachments: [{ format: "rgba8unorm" }, { format: "rgba8unorm" }],
    depthStencilAttachment: { format: "depth32float" },
    subpasses: [
      { colorAttachmentIndices: [0], usesDepthStencil: true },
      { colorAttachmentIndices: [1], inputAttachments: [{ group: 0, binding: 0, sourceSubpass: 0, sourceAttachment: 0 }] },
    ],
    dependencies: [{ srcSubpass: 0, dstSubpass: 1, dependencyType: "color-to-input", byRegion: true }],
  });
}

export const quadPoints: f32[] = [-0.75, -1.0, 0.0, -1.0, -0.75, 1.0, 0.0, 1.0];

export const trianglePoints: f32[] = [-1.0, -3.0, -1.0, 1.0, 3.0, 1.0];

export const sceneColors: f32[] = [1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0];

export function vertexBuffer(device: GPUDevice, points: f32[]): GPUBuffer {
  const buffer = device.createBuffer({ size: (points.length * 4) as u64, usage: GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST });
  device.queue.writeBufferF32(buffer, 0, points);
  return buffer;
}

export function indexBuffer(device: GPUDevice): GPUBuffer {
  const buffer = device.createBuffer({ size: 12, usage: GPUBufferUsage.INDEX + GPUBufferUsage.COPY_DST });
  const indices: FixedArray<u16, 6> = [0, 1, 2, 2, 1, 3];
  device.queue.writeBuffer(buffer, 0, Context.bytesOf<FixedArray<u16, 6>>(indices));
  return buffer;
}

export function drawTiled(
  device: GPUDevice, layout: GPUSubpassPassLayout, forward: RenderPipeline, resolve: RenderPipeline,
  sceneGroup: GPUBindGroup, quad: GPUBuffer, indices: GPUBuffer, triangle: GPUBuffer, output: GPUTextureView,
): void {
  const transient = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.TRANSIENT_ATTACHMENT;
  using color = device.createTexture({ size: extent, format: "rgba8unorm", usage: transient });
  using depth = device.createTexture({ size: extent, format: "depth32float", usage: transient });
  using colorView = color.createView();
  using depthView = depth.createView();
  using encoder = device.createCommandEncoder();
  using pass = encoder.beginSubpassRenderPass({
    passLayout: layout, extent,
    colorAttachments: [
      { view: colorView, loadOp: "clear", storeOp: "discard" },
      { view: output, loadOp: "clear", storeOp: "store" },
    ],
    depthStencilAttachment: { view: depthView, depthLoadOp: "clear", depthStoreOp: "discard", depthClearValue: 1 },
  });
  forward.bindSubpass(pass, [sceneGroup], [quad]);
  forward.setIndexBufferSubpass(pass, indices);
  pass.drawIndexed(6, 2);
  pass.nextSubpass();
  resolve.bindSubpass(pass, [], [triangle]);
  pass.draw(3);
  pass.end();
  using command = encoder.finish();
  device.queue.submit([command]);
}
