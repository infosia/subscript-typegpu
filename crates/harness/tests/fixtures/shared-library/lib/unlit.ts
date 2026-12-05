import { Buffer, createBuffer, createRenderPipeline, FragmentInvocation, renderPipeline, RenderPipelineSpec, VertexInvocation } from "../typegpu";
import { Vec4f } from "../typegpu-types";
import { GPUBufferUsage, GPUDevice, GPUTexture } from "../webgpu";
import { Color_STRIDE, surface_FRAGMENT_ENTRY, surface_VERTEX_ENTRY, surface_VERTEX_LAYOUT0, surface_WGSL } from "./unlit.typegpu";

@ValueType
class Color {
  constructor(public rgba: Vec4f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f, public color: Vec4f) {}
}

function unlitVertex(color: Color, ctx: VertexInvocation): Varyings {
  const x = ((ctx.vertexIndex % 2) as f32) * 2.0 - 1.0;
  const y = ((ctx.vertexIndex / 2) as f32) * 2.0 - 1.0;
  return new Varyings(new Vec4f(x, y, 0.0, 1.0), color.rgba);
}

function unlitFragment(vertex: Varyings, ctx: FragmentInvocation): Vec4f {
  return vertex.color;
}

const surface: RenderPipelineSpec = renderPipeline(unlitVertex, unlitFragment, {
  format: "rgba8unorm", topology: "triangle-strip",
});

export function drawUnlit(device: GPUDevice, target: GPUTexture): void {
  using pipeline = createRenderPipeline(device, surface_WGSL, surface_VERTEX_ENTRY, surface_FRAGMENT_ENTRY, [], [surface_VERTEX_LAYOUT0], surface);
  const green = new Color(new Vec4f(0.0, 1.0, 0.0, 1.0));
  const quad: FixedArray<Color, 4> = [green, green, green, green];
  using vertices: Buffer<Color> = createBuffer(device, Color_STRIDE, 4, GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "quad");
  vertices.write(device.queue, 0, Context.bytesOf<FixedArray<Color, 4>>(quad));
  using view = target.createView();
  using encoder = device.createCommandEncoderDefault();
  using pass = encoder.beginRenderPass({ colorAttachments: [{
    view, clearValue: { r: 0, g: 0, b: 0, a: 0 }, loadOp: "clear", storeOp: "store",
  }] });
  pipeline.bind(pass, [], [vertices.handle()]);
  pass.draw(4);
  pass.end();
  using command = encoder.finishDefault();
  device.queue.submit([command]);
}
