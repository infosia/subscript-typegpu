// program: b50-depth-fragment
// purpose: create depth pipelines with fragment kernels and no color targets
// exercises: K38, PI14, RN9, RN13, RN29, RN30
// questions: none

import {
  Buffer, RenderPipelineSpec, Sampler, Texture2d,
  createBuffer, createRenderPipeline, discard, renderPipelineDepthFragment,
  renderPipelineDepthFragmentL, writeTexturePixels,
} from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
import { GPUBufferUsage, GPUTextureUsage, gpu } from "./webgpu";
import {
  Vertex_STRIDE, createCutBindGroup0, createOpacityLayoutResources,
  cut_FRAGMENT_ENTRY, cut_LAYOUT0, cut_VERTEX_ENTRY, cut_VERTEX_LAYOUT0, cut_WGSL,
  plain_FRAGMENT_ENTRY, plain_VERTEX_ENTRY, plain_VERTEX_LAYOUT0, plain_WGSL,
} from "./b50-depth-fragment.typegpu";

@ValueType
class Vertex {
  constructor(public point: Vec4f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

class OpacityLayout {
  constructor(public opacity: Texture2d<f32>, public nearest: Sampler) {}
}

function vertex(value: Vertex): Varyings {
  return new Varyings(value.point);
}

function cutVertex(res: OpacityLayout, value: Vertex): Varyings {
  return new Varyings(value.point);
}

function fragment(): void {}

function cutFragment(res: OpacityLayout): void {
  if (res.opacity.sampleLevel(res.nearest, new Vec2f(0.5, 0.5), 0.0).x < 0.5) {
    discard();
  }
}

const plain: RenderPipelineSpec = renderPipelineDepthFragment(vertex, fragment, {
  format: "rgba8unorm",
  depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
});

const cut: RenderPipelineSpec = renderPipelineDepthFragmentL(cutVertex, cutFragment, {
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
  const queue = device.queue;

  using vertices: Buffer<Vertex> = createBuffer(
    device, Vertex_STRIDE, 3, GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "b50-vertices",
  );
  const triangle: FixedArray<Vertex, 3> = [
    new Vertex(new Vec4f(-0.75, -0.75, 0.5, 1.0)),
    new Vertex(new Vec4f(0.75, -0.75, 0.5, 1.0)),
    new Vertex(new Vec4f(0.0, 0.75, 0.5, 1.0)),
  ];
  vertices.write(queue, 0, Context.bytesOf<FixedArray<Vertex, 3>>(triangle));
  using opacity = device.createTexture({
    size: { width: 1, height: 1 }, format: "rgba8unorm",
    usage: GPUTextureUsage.TEXTURE_BINDING + GPUTextureUsage.COPY_DST,
  });
  writeTexturePixels(queue, opacity, [new Vec4f(0.0, 0.0, 0.0, 1.0)], 1, 1);
  using opacityView = opacity.createView();
  using nearest = device.createSampler({ minFilter: "nearest", magFilter: "nearest" });
  using depth = device.createTexture({
    size: { width: 8, height: 8 }, format: "depth32float", usage: GPUTextureUsage.RENDER_ATTACHMENT,
  });
  using depthView = depth.createView();

  device.pushErrorScope("validation");
  using plainPipeline = createRenderPipeline(
    device, plain_WGSL, plain_VERTEX_ENTRY, plain_FRAGMENT_ENTRY, [], [plain_VERTEX_LAYOUT0], plain,
  );
  using cutPipeline = createRenderPipeline(
    device, cut_WGSL, cut_VERTEX_ENTRY, cut_FRAGMENT_ENTRY, [cut_LAYOUT0], [cut_VERTEX_LAYOUT0], cut,
  );
  using group = createCutBindGroup0(device, cutPipeline, createOpacityLayoutResources(opacityView, nearest));
  const error = await device.popErrorScope();
  if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }
  print("pipeline:created");
  print(`plain.depthOnly=${plain.depthOnly}`);
  print(`cut.depthOnly=${cut.depthOnly}`);
  print(`plain_FRAGMENT_ENTRY=${plain_FRAGMENT_ENTRY}`);
  print(`cut_FRAGMENT_ENTRY=${cut_FRAGMENT_ENTRY}`);
  print(`cut_LAYOUT0.opacity.visibility=${cut_LAYOUT0.entries[0].visibility}`);
  print(`cut_LAYOUT0.nearest.visibility=${cut_LAYOUT0.entries[1].visibility}`);
  print(`plain_VERTEX_LAYOUT0.arrayStride=${plain_VERTEX_LAYOUT0.arrayStride}`);
  print(`cut_VERTEX_LAYOUT0.arrayStride=${cut_VERTEX_LAYOUT0.arrayStride}`);
  print(`plain_WGSL_LINES=${plain_WGSL.split("\n").length}`);
  print(`cut_WGSL_LINES=${cut_WGSL.split("\n").length}`);

  using encoder = device.createCommandEncoderDefault();
  using pass = encoder.beginRenderPass({
    colorAttachments: [],
    depthStencilAttachment: {
      view: depthView, depthClearValue: 1.0, depthLoadOp: "clear", depthStoreOp: "store",
    },
  });
  cutPipeline.bind(pass, [group], [vertices.handle()]);
  pass.draw(3);
  plainPipeline.bind(pass, [], [vertices.handle()]);
  pass.draw(3);
  pass.end();
  using command = encoder.finishDefault();
  queue.submit([command]);
  const submitError = device.nextUncapturedError();
  if (submitError != null) { print(`FAIL ${submitError.message.split("\n")[0]}`); return; }
  print("render:submitted");
  print("PASS");
}
