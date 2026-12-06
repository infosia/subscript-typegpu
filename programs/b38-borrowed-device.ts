// program: b38-borrowed-device
// purpose: pass a host device to a library that takes GPUDevice and verify its lifetime
// exercises: J16, J17
// questions: none

import { gpu, GPUBuffer, GPUBufferUsage, GPUDevice, GPUMapMode } from "./webgpu";

class Renderer {
  constructor(readonly device: GPUDevice) {}
}

async function checkReadback(buffer: GPUBuffer, expected: u8[]): Promise<string> {
  if (!await buffer.mapAsync(GPUMapMode.READ, 0, 4)) return "FAIL map";
  const bytes = buffer.readMappedRange(0, 4);
  buffer.unmap();
  const expectedBytes = expected.join(",");
  return bytes.join(",") == expectedBytes ? expectedBytes : "FAIL readback";
}

function printUsage(): void {
  const error = gpu.nextUsageError();
  print(error == null ? "usage=null" : error);
}

function checkBufferScope(device: GPUDevice, usage: u64): void {
  device.pushErrorScope("validation");
  using buffer = device.createBuffer({ size: 4, usage });
  const error = device.popErrorScopeSync();
  print(error == null ? "null" : error.type);
}

export async function main(): Promise<void> {
  using instance = gpu;
  const result = await gpu.requestAdapter();
  if (result == null) { print("FAIL adapter"); return; }
  using adapter = result;

  // Both wrappers share the same device handle.
  const future = subscript_typegpu_adapter_request_device_with_descriptor(gpu.instance, adapter.adapter, null);
  let status = subscript_typegpu_future_status(gpu.instance, future);
  while (status == 0) {
    subscript_typegpu_instance_process_events(gpu.instance);
    status = subscript_typegpu_future_status(gpu.instance, future);
    if (status == 0) await Context.suspend();
  }
  if (status != 1) {
    subscript_typegpu_future_drop(gpu.instance, future);
    print("FAIL device");
    return;
  }
  const handle = subscript_typegpu_request_device_take(gpu.instance, future);
  using owned = new GPUDevice(gpu.instance, handle);
  const renderer = new Renderer(GPUDevice.borrow(gpu.instance, handle));
  const borrowed = renderer.device;
  const usage = GPUBufferUsage.COPY_DST + GPUBufferUsage.MAP_READ;
  checkBufferScope(borrowed, GPUBufferUsage.MAP_READ + GPUBufferUsage.STORAGE);
  checkBufferScope(borrowed, usage);
  {
    using buffer = borrowed.createBuffer({ size: 4, usage });
    const written: u8[] = [1, 2, 3, 4];
    borrowed.queue.writeBuffer(buffer, 0, written);
    const bytes = await checkReadback(buffer, written);
    print(`borrowed=${bytes}`);
  }
  borrowed.dispose();
  borrowed.dispose();
  print(`disposed=${borrowed.disposed},queue=${borrowed.queue.disposed}`);
  printUsage();

  using second = GPUDevice.borrow(gpu.instance, handle);
  second.destroy();
  printUsage();

  owned.pushErrorScope("validation");
  using buffer = owned.createBuffer({ size: 4, usage });
  const written: u8[] = [5, 6, 7, 8];
  owned.queue.writeBuffer(buffer, 0, written);
  const bytes = await checkReadback(buffer, written);
  print(`owned=${bytes}`);
  const validation = owned.popErrorScopeSync();
  print(validation == null ? "validation=null" : "FAIL validation");

  borrowed.destroy();
  printUsage();
  printUsage();
}
