// program: x32-live-module-pipelines
// purpose: compare an interior pixel from each material with its host color
// exercises: LB6, RN10, RN14, T2
// questions: none

import { Buffer, createBuffer } from "./typegpu";
import { Vec4f } from "./typegpu-types";
import { gpu, GPUAdapter, GPUBufferUsage, GPUDevice, GPUMapMode, GPUTextureUsage } from "./webgpu";
import { createUnlitPipeline, Vertex } from "./m35/framework/unlit";
import { surface_TARGET_FORMAT, Vertex_STRIDE } from "./m35/framework/unlit.typegpu";
import { createHighlightPipeline, Tint } from "./m35/app/unlit";
import { createHighlightLayoutResources, createSurfaceBindGroup0, Tint_SIZE } from "./m35/app/unlit.typegpu";

function matchesColor(pixels: u8[], offset: i32, color: Vec4f): boolean {
  return pixels[offset] == ((color.x * 255.0) as u8)
    && pixels[offset + 1] == ((color.y * 255.0) as u8)
    && pixels[offset + 2] == ((color.z * 255.0) as u8)
    && pixels[offset + 3] == ((color.w * 255.0) as u8);
}

export async function main(): Promise<void> {
  const adapterResult: GPUAdapter | null = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); gpu.dispose(); return; }
  const deviceResult: GPUDevice | null = await adapterResult.requestDevice();
  if (deviceResult == null) { print("FAIL device"); adapterResult.dispose(); gpu.dispose(); return; }
  {
    using adapter = adapterResult;
    using device = deviceResult;
    device.pushErrorScope("validation");
    using unlit = createUnlitPipeline(device);
    using highlight = createHighlightPipeline(device);
    if (await device.popErrorScope() != null) { print("FAIL validation"); return; }

    // Clipping this triangle fills each 8 by 8 viewport.
    const values: FixedArray<Vertex, 3> = [
      new Vertex(new Vec4f(-1.0, -1.0, 0.0, 1.0)),
      new Vertex(new Vec4f(3.0, -1.0, 0.0, 1.0)),
      new Vertex(new Vec4f(-1.0, 3.0, 0.0, 1.0)),
    ];
    using vertices: Buffer<Vertex> = createBuffer(device, Vertex_STRIDE, 3, GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST, "x32-vertices");
    vertices.write(device.queue, 0, Context.bytesOf<FixedArray<Vertex, 3>>(values));
    const green = new Vec4f(0.0, 1.0, 0.0, 1.0);
    using tint = device.createBuffer({ size: Tint_SIZE as u64, usage: GPUBufferUsage.UNIFORM + GPUBufferUsage.COPY_DST });
    device.queue.writeBuffer(tint, 0, Context.bytesOf<Tint>(new Tint(green)));
    using group = createSurfaceBindGroup0(device, highlight, createHighlightLayoutResources(tint));
    using target = device.createTexture({
      size: { width: 16, height: 8 },
      format: surface_TARGET_FORMAT,
      usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC,
    });
    using view = target.createView();
    using readback = device.createBuffer({ size: 8, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST });
    using encoder = device.createCommandEncoderDefault();
    using pass = encoder.beginRenderPass({ colorAttachments: [{
      view, clearValue: { r: 0, g: 0, b: 0, a: 0 }, loadOp: "clear", storeOp: "store",
    }] });
    pass.setViewport(0, 0, 8, 8, 0, 1);
    unlit.bind(pass, [], [vertices.handle()]);
    pass.draw(3);
    pass.setViewport(8, 0, 8, 8, 0, 1);
    highlight.bind(pass, [group], [vertices.handle()]);
    pass.draw(3);
    pass.end();
    encoder.copyTextureToBuffer(
      { texture: target, origin: { x: 4, y: 4 } },
      { buffer: readback, offset: 0, bytesPerRow: 256, rowsPerImage: 1 },
      { width: 1, height: 1 },
    );
    encoder.copyTextureToBuffer(
      { texture: target, origin: { x: 12, y: 4 } },
      { buffer: readback, offset: 4, bytesPerRow: 256, rowsPerImage: 1 },
      { width: 1, height: 1 },
    );
    using command = encoder.finishDefault();
    device.queue.submit([command]);
    if (!await readback.mapAsync(GPUMapMode.READ, 0, 8)) { print("FAIL map"); return; }
    const pixels: u8[] = readback.readMappedRange(0, 8);
    readback.unmap();
    if (!matchesColor(pixels, 0, new Vec4f(1.0, 0.0, 0.0, 1.0))) { print("FAIL unlit"); return; }
    if (!matchesColor(pixels, 4, green)) { print("FAIL highlight"); return; }
  }
  gpu.dispose();
  print("PASS");
}
