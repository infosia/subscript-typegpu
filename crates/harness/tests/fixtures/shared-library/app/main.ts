import { drawUnlit } from "../lib/unlit";
import { targetSize } from "../lib/a/n";
import { Buffer, createBuffer, readBuffer } from "../typegpu";
import { gpu, GPUAdapter, GPUBufferUsage, GPUDevice, GPUMapMode, GPUTextureUsage } from "../webgpu";

async function checkQuad(device: GPUDevice): Promise<boolean> {
  const extent = targetSize();
  const width = extent.x;
  const height = extent.y;
  const rowBytes: u32 = 256;
  const size = rowBytes * height;
  using target = device.createTexture({
    size: { width, height }, format: "rgba8unorm",
    usage: GPUTextureUsage.RENDER_ATTACHMENT + GPUTextureUsage.COPY_SRC,
  });
  drawUnlit(device, target);
  using readback: Buffer<u8> = createBuffer(device, 1, size, GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST, "pixels");
  using encoder = device.createCommandEncoderDefault();
  encoder.copyTextureToBuffer(
    { texture: target },
    { buffer: readback.handle(), bytesPerRow: rowBytes, rowsPerImage: height },
    { width, height },
  );
  using command = encoder.finishDefault();
  device.queue.submit([command]);
  if (!await readback.handle().mapAsync(GPUMapMode.READ, 0, size as u64)) { print("map failed"); return false; }
  const pixels = readBuffer(readback, 0, size);
  readback.handle().unmap();
  for (let y: u32 = 0; y < height; y += 1) {
    for (let x: u32 = 0; x < width; x += 1) {
      const i = (y * rowBytes + x * 4) as i32;
      if (pixels[i] != 0 || pixels[i + 1] != 255 || pixels[i + 2] != 0 || pixels[i + 3] != 255) {
        print(`pixel (${x}, ${y}) = ${pixels[i]},${pixels[i + 1]},${pixels[i + 2]},${pixels[i + 3]}`);
        return false;
      }
    }
  }
  return true;
}

export async function main(): Promise<void> {
  const adapterResult: GPUAdapter | null = await gpu.requestAdapter();
  if (adapterResult == null) { gpu.dispose(); print("FAIL"); return; }
  const deviceResult: GPUDevice | null = await adapterResult.requestDevice();
  if (deviceResult == null) { adapterResult.dispose(); gpu.dispose(); print("FAIL"); return; }
  {
    using adapter = adapterResult;
    using device = deviceResult;
    print(await checkQuad(device) ? "PASS" : "FAIL");
  }
  gpu.dispose();
}
