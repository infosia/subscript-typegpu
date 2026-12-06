// module: m39-color-targets
// purpose: draw one triangle into two attachments and support live pixel comparison
// exercises: RN11, RN14, RN23
// questions: none

import { RenderPipeline } from "./typegpu";
import { Vec2f, Vec4f } from "./typegpu-types";
import { GPUBuffer, GPUBufferUsage, GPUDevice, GPUExtent3D, GPUMapMode, GPUTextureUsage } from "./webgpu";

@ValueType
export class Vertex {
  constructor(public point: Vec2f) {}
}

@ValueType
class Varyings {
  constructor(public position: Vec4f) {}
}

@ValueType
export class Colors {
  constructor(public albedo: Vec4f, public normal: Vec4f) {}
}

export function vert(vertex: Vertex): Varyings {
  return new Varyings(new Vec4f(vertex.point.x, vertex.point.y, 0.0, 1.0));
}

export const vertices: FixedArray<Vertex, 3> = [
  new Vertex(new Vec2f(-0.6, -0.6)),
  new Vertex(new Vec2f(0.6, -0.6)),
  new Vertex(new Vec2f(0.0, 0.7)),
];

export const SIZE: i32 = 64;
export const ROW_BYTES: i32 = 256;
export const IMAGE_BYTES: i32 = ROW_BYTES * SIZE;

export function submitTriangle(
  device: GPUDevice, pipeline: RenderPipeline, stride: u32, formats: GPUTextureFormat[],
  readback: GPUBuffer | null,
): void {
  using buffer = device.createBuffer({
    size: (stride * 3) as u64,
    usage: GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST,
  });
  device.queue.writeBuffer(buffer, 0, Context.bytesOf<FixedArray<Vertex, 3>>(vertices));
  const extent: GPUExtent3D = { width: SIZE as u32, height: SIZE as u32 };
  const usage = GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC;
  using albedo = device.createTexture({ size: extent, format: formats[0], usage });
  using normal = device.createTexture({ size: extent, format: formats[1], usage });
  using albedoView = albedo.createView();
  using normalView = normal.createView();
  using encoder = device.createCommandEncoderDefault();
  using pass = encoder.beginRenderPass({
    colorAttachments: [
      { view: albedoView, clearValue: { r: 0, g: 0, b: 0, a: 1 }, loadOp: "clear", storeOp: "store" },
      { view: normalView, clearValue: { r: 0, g: 0, b: 0, a: 1 }, loadOp: "clear", storeOp: "store" },
    ],
  });
  pipeline.bind(pass, [], [buffer]);
  pass.draw(3);
  pass.end();
  if (readback != null) {
    encoder.copyTextureToBuffer({ texture: albedo }, {
      buffer: readback, bytesPerRow: ROW_BYTES as u32, rowsPerImage: SIZE as u32,
    }, extent);
    encoder.copyTextureToBuffer({ texture: normal }, {
      buffer: readback, offset: IMAGE_BYTES as u64, bytesPerRow: ROW_BYTES as u32, rowsPerImage: SIZE as u32,
    }, extent);
  }
  using command = encoder.finishDefault();
  device.queue.submit([command]);
}

export async function draw(
  device: GPUDevice, pipeline: RenderPipeline, stride: u32, formats: GPUTextureFormat[],
): Promise<u8[]> {
  const byteCount = (2 * IMAGE_BYTES) as u64;
  using readback = device.createBuffer({ size: byteCount, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST });
  submitTriangle(device, pipeline, stride, formats, readback);
  if (!await readback.mapAsync(GPUMapMode.READ, 0, byteCount)) {
    print("FAIL map");
    return [];
  }
  const pixels = readback.readMappedRange(0, byteCount);
  readback.unmap();
  const error = device.nextUncapturedError();
  if (error != null) {
    print(`FAIL ${error.message.split("\n")[0]}`);
    return [];
  }
  if (pixels.length != 2 * IMAGE_BYTES) {
    print("FAIL readback length");
    return [];
  }
  return pixels;
}
