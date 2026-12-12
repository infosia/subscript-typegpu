// program: b47-depth-only
// purpose: create depth-only pipelines with and without vertex bindings
// exercises: PI14, RN9, RN13, RN27, RN28
// questions: none

import {
  Buffer,
  RenderPipelineSpec,
  Uniform,
  VertexInvocation,
  createBuffer,
  createRenderPipeline,
  renderPipelineDepth,
  renderPipelineDepthL,
} from "./typegpu";
import { Vec4f } from "./typegpu-types";
import { GPUBufferUsage, GPUTextureUsage, gpu } from "./webgpu";
import {
  Offset_SIZE,
  Vertex_STRIDE,
  createDepthLayoutResources,
  createShiftedBindGroup0,
  plain_FRAGMENT_ENTRY,
  plain_VERTEX_ENTRY,
  plain_VERTEX_LAYOUT0,
  plain_WGSL,
  shifted_FRAGMENT_ENTRY,
  shifted_LAYOUT0,
  shifted_VERTEX_ENTRY,
  shifted_VERTEX_LAYOUT0,
  shifted_WGSL,
} from "./b47-depth-only.typegpu";

@ValueType
class Vertex {
  constructor(public point: Vec4f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

@ValueType
class Offset {
  constructor(public value: Vec4f) {}
}

class DepthLayout {
  constructor(public offset: Uniform<Offset>) {}
}

function vertex(value: Vertex, ctx: VertexInvocation): Varyings {
  return new Varyings(value.point);
}

function shiftedVertex(res: DepthLayout, value: Vertex, ctx: VertexInvocation): Varyings {
  return new Varyings(value.point.add(res.offset.$.value));
}

const plain: RenderPipelineSpec = renderPipelineDepth(vertex, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});

const shifted: RenderPipelineSpec = renderPipelineDepthL(shiftedVertex, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
  targets: [],
});

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;

  using vertices: Buffer<Vertex> = createBuffer(
    device, Vertex_STRIDE, 3, GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "b47-vertices",
  );
  const triangle: FixedArray<Vertex, 3> = [
    new Vertex(new Vec4f(-0.75, -0.75, 0.5, 1.0)),
    new Vertex(new Vec4f(0.75, -0.75, 0.5, 1.0)),
    new Vertex(new Vec4f(0.0, 0.75, 0.5, 1.0)),
  ];
  vertices.write(device.queue, 0, Context.bytesOf<FixedArray<Vertex, 3>>(triangle));
  using offset = device.createBuffer({
    size: Offset_SIZE as u64, usage: GPUBufferUsage.UNIFORM + GPUBufferUsage.COPY_DST,
  });
  device.queue.writeBuffer(offset, 0, Context.bytesOf<Offset>(new Offset(new Vec4f(0.125, 0.0, 0.0, 0.0))));
  using depth = device.createTexture({
    size: { width: 8, height: 8 }, format: "depth32float", usage: GPUTextureUsage.RENDER_ATTACHMENT,
  });
  using depthView = depth.createView();
  device.pushErrorScope("validation");
  using plainPipeline = createRenderPipeline(
    device, plain_WGSL, plain_VERTEX_ENTRY, plain_FRAGMENT_ENTRY, [], [plain_VERTEX_LAYOUT0], plain,
  );
  using shiftedPipeline = createRenderPipeline(
    device, shifted_WGSL, shifted_VERTEX_ENTRY, shifted_FRAGMENT_ENTRY,
    [shifted_LAYOUT0], [shifted_VERTEX_LAYOUT0], shifted,
  );
  using group = createShiftedBindGroup0(device, shiftedPipeline, createDepthLayoutResources(offset));
  using encoder = device.createCommandEncoderDefault();
  using pass = encoder.beginRenderPass({
    colorAttachments: [],
    depthStencilAttachment: {
      view: depthView, depthClearValue: 1.0, depthLoadOp: "clear", depthStoreOp: "store",
    },
  });
  plainPipeline.bind(pass, [], [vertices.handle()]);
  pass.draw(3);
  shiftedPipeline.bind(pass, [group], [vertices.handle()]);
  pass.draw(3);
  pass.end();
  using command = encoder.finishDefault();
  device.queue.submit([command]);

  const validationError = await device.popErrorScope();
  if (validationError != null) {
    print(`FAIL validation ${validationError.message.split("\n")[0]}`);
    return;
  }
  print("pipeline:created");
  print(`plain.depthOnly=${plain.depthOnly}`);
  print(`shifted.depthOnly=${shifted.depthOnly}`);
  print(`plain_FRAGMENT_ENTRY.length=${plain_FRAGMENT_ENTRY.length}`);
  print(`shifted_FRAGMENT_ENTRY.length=${shifted_FRAGMENT_ENTRY.length}`);
  print(`shifted_LAYOUT0.offset.visibility=${shifted_LAYOUT0.entries[0].visibility}`);
  print(`plain_VERTEX_LAYOUT0.arrayStride=${plain_VERTEX_LAYOUT0.arrayStride}`);
  print(`shifted_VERTEX_LAYOUT0.arrayStride=${shifted_VERTEX_LAYOUT0.arrayStride}`);
  print(`plain_WGSL_LINES=${plain_WGSL.split("\n").length}`);
  print(`shifted_WGSL_LINES=${shifted_WGSL.split("\n").length}`);
  print("render:submitted");
  print("PASS");
}
