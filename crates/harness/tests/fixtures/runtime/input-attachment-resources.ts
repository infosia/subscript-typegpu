import { BindGroupLayoutSpec, bufferResource, createBindGroup, FRAGMENT_VISIBILITY } from "./typegpu";
import { gpu, GPUBufferUsage } from "./webgpu";

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  device.pushErrorScope("validation");
  using buffer = device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM });
  using native = device.createBindGroupLayout({ entries: [
    { binding: 0, visibility: FRAGMENT_VISIBILITY, inputAttachment: {} },
    { binding: 1, visibility: FRAGMENT_VISIBILITY, buffer: { type: "uniform", minBindingSize: 16 } },
    { binding: 2, visibility: FRAGMENT_VISIBILITY, inputAttachment: {} },
  ] });
  const spec: BindGroupLayoutSpec = { entries: [
    { binding: 0, visibility: FRAGMENT_VISIBILITY, kind: "inputAttachment", minBindingSize: 0 },
    { binding: 1, visibility: FRAGMENT_VISIBILITY, kind: "uniform", minBindingSize: 16 },
    { binding: 2, visibility: FRAGMENT_VISIBILITY, kind: "inputAttachment", minBindingSize: 0 },
  ] };
  using group = createBindGroup(device, native, spec, [bufferResource(buffer)]);
  const error = await device.popErrorScope();
  if (error != null) { print(error.message); return; }
  print(gpu.nextUsageError() ?? "PASS");
}
