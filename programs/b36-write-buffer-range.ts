// program: b36-write-buffer-range
// purpose: upload changed records and distinguish source and destination range errors
// exercises: A6, J15
// questions: none

import { Buffer, createBuffer } from "./typegpu";
import { gpu, GPUAdapter, GPUBufferUsage, GPUDevice } from "./webgpu";

function printRecords(bytes: u8[]): void {
  if (bytes.length != 48) { print("FAIL readback"); return; }
  const words = Context.fromBytes<FixedArray<u32, 12>>(bytes, 0);
  for (let i: i32 = 0; i < 12; i += 4) {
    print(`(${words[i]}, ${words[i + 1]}, ${words[i + 2]}, ${words[i + 3]})`);
  }
}

export async function main(): Promise<void> {
  const adapterResult: GPUAdapter | null = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); gpu.dispose(); return; }
  const deviceResult: GPUDevice | null = await adapterResult.requestDevice();
  if (deviceResult == null) { print("FAIL device"); adapterResult.dispose(); gpu.dispose(); return; }
  {
    using adapter = adapterResult;
    using device = deviceResult;
    using records: Buffer<u32> = createBuffer(device, 4, 12,
      GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_SRC + GPUBufferUsage.COPY_DST, "b36-records");
    const buffer = records.handle();
    const queue = device.queue;
    const initial: FixedArray<u32, 12> = [9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9];
    const source: FixedArray<u32, 12> = [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13];
    const bytes = Context.bytesOf<FixedArray<u32, 12>>(source);
    queue.writeBuffer(buffer, 0, Context.bytesOf<FixedArray<u32, 12>>(initial));
    const range = queue.writeBuffer(buffer, 16, bytes, 16, 32);
    print(`range=${range}`);
    printRecords(await records.read(device, 0, 12));

    const tail = queue.writeBuffer(buffer, 0, bytes, 32);
    print(`tail=${tail}`);
    const outside = queue.writeBuffer(buffer, 16, bytes, 32, 32);
    print(`outsideSource=${outside}`);
    printRecords(await records.read(device, 0, 12));

    const pastEnd = queue.writeBuffer(buffer, 0, bytes, 64);
    print(`pastEnd=${pastEnd}`);
    const overflow = queue.writeBuffer(buffer, 0, bytes, 16, 0xFFFFFFFFFFFFFFFE);
    print(`overflow=${overflow}`);
    const maxSize = queue.writeBuffer(buffer, 0, bytes, 16, 0xFFFFFFFFFFFFFFFF);
    print(`maxSize=${maxSize}`);
    const empty = queue.writeBuffer(buffer, 0, bytes, 16, 0);
    print(`empty=${empty}`);
    printRecords(await records.read(device, 0, 12));

    device.pushErrorScope("validation");
    queue.writeBuffer(buffer, 48, bytes, 0, 4);
    const error = await device.popErrorScope();
    if (error == null) { print("FAIL missing validation error"); return; }
    print(`outsideBuffer=${error.type}`);
  }
  gpu.dispose();
  print("PASS");
}
