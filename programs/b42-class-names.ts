// program: b42-class-names
// purpose: create three pipelines whose modules share class names
// exercises: LB5, LB6, RN13, PI14
// questions: none

import { Buffer, createBuffer, createRenderPipeline, FragmentInvocation, renderPipeline, RenderPipelineSpec, VertexInvocation } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
import { gpu, GPUAdapter, GPUBufferUsage, GPUDevice, GPUTextureUsage } from "./webgpu";
import { createRedPipeline } from "./m42-class-names";
import { createGreenPipeline } from "./m42/other";
import { Point_STRIDE as redStride } from "./m42-class-names.typegpu";
import { Point_STRIDE as greenStride } from "./m42/other.typegpu";
import { Point_STRIDE, tri_FRAGMENT_ENTRY, tri_VERTEX_ENTRY, tri_VERTEX_LAYOUT0, tri_WGSL } from "./b42-class-names.typegpu";

@ValueType
class Point {
  constructor(public position: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

function vertex(value: Point, ctx: VertexInvocation): Varyings {
  return new Varyings(new Vec4f(value.position.x, value.position.y, 0.0, 1.0));
}

function fragment(value: Varyings, ctx: FragmentInvocation): Vec4f {
  return new Vec4f(0.0, 0.0, 1.0, 1.0);
}

const tri: RenderPipelineSpec = renderPipeline(vertex, fragment, { format: "rgba8unorm" });

export async function main(): Promise<void> {
  const adapterResult: GPUAdapter | null = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); gpu.dispose(); return; }
  const deviceResult: GPUDevice | null = await adapterResult.requestDevice();
  if (deviceResult == null) { print("FAIL device"); adapterResult.dispose(); gpu.dispose(); return; }
  {
    using adapter = adapterResult;
    using device = deviceResult;
    device.pushErrorScope("validation");
    using blue = createRenderPipeline(device, tri_WGSL, tri_VERTEX_ENTRY, tri_FRAGMENT_ENTRY, [], [tri_VERTEX_LAYOUT0], tri);
    using red = createRedPipeline(device);
    using green = createGreenPipeline(device);
    if (await device.popErrorScope() != null) { print("pipeline:invalid"); print("FAIL"); return; }
    print("pipeline:created");
    print(`entry.Point_STRIDE=${Point_STRIDE}`);
    print(`red.Point_STRIDE=${redStride}`);
    print(`green.Point_STRIDE=${greenStride}`);
    print(`tri_VERTEX_LAYOUT0.arrayStride=${tri_VERTEX_LAYOUT0.arrayStride}`);
    print(`tri_WGSL_LINES=${tri_WGSL.split("\n").length}`);
    const points: FixedArray<Point, 3> = [
      new Point(new Vec2f(-1.0, -1.0)), new Point(new Vec2f(1.0, -1.0)), new Point(new Vec2f(0.0, 1.0)),
    ];
    using vertices: Buffer<Point> = createBuffer(device, Point_STRIDE, 3, GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "points");
    vertices.write(device.queue, 0, Context.bytesOf<FixedArray<Point, 3>>(points));
    using target = device.createTexture({ size: { width: 8, height: 8 }, format: "rgba8unorm", usage: GPUTextureUsage.RENDER_ATTACHMENT });
    using view = target.createView();
    using encoder = device.createCommandEncoderDefault();
    using pass = encoder.beginRenderPass({ colorAttachments: [{
      view, clearValue: { r: 0, g: 0, b: 0, a: 1 }, loadOp: "clear", storeOp: "store",
    }] });
    blue.bind(pass, [], [vertices.handle()]);
    pass.draw(3);
    pass.end();
    using command = encoder.finishDefault();
    device.queue.submit([command]);
    print("render:submitted");
  }
  gpu.dispose();
  print("PASS");
}
