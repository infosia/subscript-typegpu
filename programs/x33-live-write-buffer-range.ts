// program: x33-live-write-buffer-range
// purpose: read partially uploaded records through a device compute kernel
// exercises: A6, J15, PI14
// questions: none

import {
  Buffer, ComputeInvocation, ComputePipelineSpec, MutStorage, Storage,
  bufferResource, computePipeline, createBindGroup, createBuffer, createComputePipeline,
} from "./typegpu";
import { gpu, GPUAdapter, GPUBufferUsage, GPUDevice } from "./webgpu";
import {
  copyRecords_ENTRY, copyRecords_LAYOUT0, copyRecords_WGSL,
  copyRecords_WORKGROUP_X, copyRecords_WORKGROUP_Y, copyRecords_WORKGROUP_Z,
} from "./x33-live-write-buffer-range.typegpu";

class RecordsLayout {
  constructor(public source: Storage<u32>, public result: MutStorage<u32>) {}
}

function copyWords(res: RecordsLayout, ctx: ComputeInvocation): void {
  const i = ctx.globalId.x;
  res.result[i] = res.source[i];
}

const copyRecords: ComputePipelineSpec = computePipeline(copyWords, {
  name: "copyRecords", workgroupSize: [4, 1, 1],
});

export async function main(): Promise<void> {
  const adapterResult: GPUAdapter | null = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); gpu.dispose(); return; }
  const deviceResult: GPUDevice | null = await adapterResult.requestDevice();
  if (deviceResult == null) { print("FAIL device"); adapterResult.dispose(); gpu.dispose(); return; }
  {
    using adapter = adapterResult;
    using device = deviceResult;
    using source: Buffer<u32> = createBuffer(device, 4, 12,
      GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_DST, "x33-source");
    using result: Buffer<u32> = createBuffer(device, 4, 12,
      GPUBufferUsage.STORAGE + GPUBufferUsage.COPY_SRC, "x33-result");
    const initial: FixedArray<u32, 12> = [9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9];
    const changed: FixedArray<u32, 12> = [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13];
    const bytes = Context.bytesOf<FixedArray<u32, 12>>(changed);
    device.queue.writeBuffer(source.handle(), 0, Context.bytesOf<FixedArray<u32, 12>>(initial));
    if (!device.queue.writeBuffer(source.handle(), 16, bytes, 16, 32)) {
      print("FAIL range");
      return;
    }

    device.pushErrorScope("validation");
    using pipeline = createComputePipeline(device, copyRecords_WGSL, copyRecords_ENTRY,
      [copyRecords_LAYOUT0], [copyRecords_WORKGROUP_X, copyRecords_WORKGROUP_Y, copyRecords_WORKGROUP_Z]);
    const error = await device.popErrorScope();
    if (error != null) { print(`FAIL validation ${error.message.split("\n")[0]}`); return; }
    using layout = pipeline.bindGroupLayout(0);
    using group = createBindGroup(device, layout, copyRecords_LAYOUT0,
      [bufferResource(source.handle()), bufferResource(result.handle())]);
    using encoder = device.createCommandEncoderDefault();
    pipeline.dispatch(encoder, [group], 3, 1, 1);
    using command = encoder.finishDefault();
    device.queue.submit([command]);

    const readback = await result.read(device, 0, 12);
    if (readback.length != 48) { print("FAIL readback"); return; }
    const words = Context.fromBytes<FixedArray<u32, 12>>(readback, 0);
    for (let i: i32 = 0; i < 12; i += 4) {
      print(`(${words[i]}, ${words[i + 1]}, ${words[i + 2]}, ${words[i + 3]})`);
    }
    for (let i: i32 = 0; i < 12; i++) {
      const expected = i < 4 ? initial[i] : changed[i];
      if (words[i] != expected) { print(`FAIL word ${i}`); return; }
    }
  }
  gpu.dispose();
  print("PASS");
}
