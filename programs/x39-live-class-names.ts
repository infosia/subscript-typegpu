// program: x39-live-class-names
// purpose: compare two module-owned materials with triangle coverage at each pixel center
// exercises: LB5, LB6, RN14, PI14
// questions: none

import { Buffer, createBuffer } from "./typegpu";
import { Vec4f } from "./typegpu-types";
import { gpu, GPUAdapter, GPUBufferUsage, GPUDevice, GPUMapMode, GPUTextureUsage } from "./webgpu";
import { createRedPipeline, Point as RedPoint } from "./m42-class-names";
import { createGreenPipeline, Point as GreenPoint } from "./m42/other";
import { createInputsResources as redResources, createSurfaceBindGroup0 as redGroup, Point_STRIDE as redStride } from "./m42-class-names.typegpu";
import { createInputsResources as greenResources, createSurfaceBindGroup0 as greenGroup, Point_STRIDE as greenStride } from "./m42/other.typegpu";

// Each 32 by 64 viewport has a right triangle. No pixel center lies on its diagonal.
function covered(x: i32, y: i32): boolean {
  const px: f32 = ((x as f32) + 0.5) / 16.0 - 1.0;
  const py: f32 = 1.0 - ((y as f32) + 0.5) / 32.0;
  return px > -0.75 && py > -0.75 && px + py < 0.0;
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
    using red = createRedPipeline(device);
    using green = createGreenPipeline(device);
    const error = await device.popErrorScope();
    if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }

    const a = new Vec4f(-0.75, -0.75, 0.0, 1.0);
    const b = new Vec4f(0.75, -0.75, 0.0, 1.0);
    const c = new Vec4f(-0.75, 0.75, 0.0, 1.0);
    const redColor = new Vec4f(1.0, 0.0, 0.0, 1.0);
    const greenColor = new Vec4f(0.0, 1.0, 0.0, 1.0);
    const redPoints: FixedArray<RedPoint, 3> = [new RedPoint(a), new RedPoint(b), new RedPoint(c)];
    const greenPoints: FixedArray<GreenPoint, 3> = [new GreenPoint(a, greenColor), new GreenPoint(b, greenColor), new GreenPoint(c, greenColor)];
    const vertexUsage = GPUBufferUsage.VERTEX + GPUBufferUsage.COPY_DST;
    using redVertices: Buffer<RedPoint> = createBuffer(device, redStride, 3, vertexUsage, "red points");
    using greenVertices: Buffer<GreenPoint> = createBuffer(device, greenStride, 3, vertexUsage, "green points");
    redVertices.write(device.queue, 0, Context.bytesOf<FixedArray<RedPoint, 3>>(redPoints));
    greenVertices.write(device.queue, 0, Context.bytesOf<FixedArray<GreenPoint, 3>>(greenPoints));

    const colorUsage = GPUBufferUsage.UNIFORM + GPUBufferUsage.COPY_DST;
    using redUniform = device.createBuffer({ size: 16, usage: colorUsage });
    using greenUniform = device.createBuffer({ size: 16, usage: colorUsage });
    device.queue.writeBuffer(redUniform, 0, Context.bytesOf<Vec4f>(redColor));
    device.queue.writeBuffer(greenUniform, 0, Context.bytesOf<Vec4f>(greenColor));
    using redBindings = redGroup(device, red, redResources(redUniform));
    using greenBindings = greenGroup(device, green, greenResources(greenUniform));

    using target = device.createTexture({
      size: { width: 64, height: 64 }, format: "rgba8unorm",
      usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC,
    });
    using view = target.createView();
    using readback = device.createBuffer({ size: 16384, usage: GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST });
    using encoder = device.createCommandEncoderDefault();
    using pass = encoder.beginRenderPass({ colorAttachments: [{
      view, clearValue: { r: 0, g: 0, b: 0, a: 1 }, loadOp: "clear", storeOp: "store",
    }] });
    pass.setViewport(0, 0, 32, 64, 0, 1);
    red.bind(pass, [redBindings], [redVertices.handle()]);
    pass.draw(3);
    pass.setViewport(32, 0, 32, 64, 0, 1);
    green.bind(pass, [greenBindings], [greenVertices.handle()]);
    pass.draw(3);
    pass.end();
    encoder.copyTextureToBuffer({ texture: target }, { buffer: readback, bytesPerRow: 256, rowsPerImage: 64 }, { width: 64, height: 64 });
    using command = encoder.finishDefault();
    device.queue.submit([command]);
    if (!await readback.mapAsync(GPUMapMode.READ, 0, 16384)) { print("FAIL map"); return; }
    const pixels = readback.readMappedRange(0, 16384);
    readback.unmap();
    for (let y: i32 = 0; y < 64; y += 1) {
      for (let x: i32 = 0; x < 64; x += 1) {
        const inside = covered(x % 32, y);
        const r: u8 = inside && x < 32 ? 255 : 0;
        const g: u8 = inside && x >= 32 ? 255 : 0;
        const i: i32 = (64 * y + x) * 4;
        if (pixels[i] != r || pixels[i + 1] != g || pixels[i + 2] != 0 || pixels[i + 3] != 255) {
          print(`FAIL x=${x} y=${y} expected=${r},${g},0,255 got=${pixels[i]},${pixels[i + 1]},${pixels[i + 2]},${pixels[i + 3]}`);
          return;
        }
      }
    }
  }
  gpu.dispose();
  print("PASS");
}
