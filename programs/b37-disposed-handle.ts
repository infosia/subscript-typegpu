// program: b37-disposed-handle
// purpose: check wrapper lifetime, usage error order, and submitted copy ownership
// exercises: A7, J16, PI14
// questions: none

import { gpu, GPUAdapter, GPUBufferUsage, GPUDevice, GPUMapMode, GPUTextureUsage } from "./webgpu";

function printError(): void {
  const error = gpu.nextUsageError();
  print(error == null ? "null" : error);
}

export async function main(): Promise<void> {
  const adapter: GPUAdapter | null = await gpu.requestAdapter();
  if (adapter == null) { print("FAIL adapter"); gpu.dispose(); return; }
  const device: GPUDevice | null = await adapter.requestDevice();
  if (device == null) { print("FAIL device"); adapter.dispose(); gpu.dispose(); return; }
  {
    using ownedAdapter = adapter;
    using ownedDevice = device;
    const queue = device.queue;
    using buffer = device.createBuffer({
      size: 16, usage: GPUBufferUsage.VERTEX + GPUBufferUsage.INDEX + GPUBufferUsage.UNIFORM,
    });
    print(`new.disposed=${buffer.disposed}`);
    buffer.dispose();
    print(`disposed=${buffer.disposed}`);

    using target = device.createTexture({
      size: { width: 4, height: 4 }, format: "rgba8unorm", usage: GPUTextureUsage.RENDER_ATTACHMENT,
    });
    using view = target.createView();
    using encoder = device.createCommandEncoder();
    using pass = encoder.beginRenderPass({
      colorAttachments: [{ view, loadOp: "clear", storeOp: "store", clearValue: { r: 0, g: 0, b: 0, a: 1 } }],
    });
    pass.setVertexBuffer(0, buffer, 0, 16);
    print("pass.setVertexBuffer returned");
    pass.setIndexBuffer(buffer, "uint16", 0, 16);
    print("pass.setIndexBuffer returned");
    printError();
    printError();
    print(`size=${buffer.size}`);
    printError();
    print(`mapState=${buffer.mapState}`);
    printError();
    const mapped = await buffer.mapAsync(GPUMapMode.READ, 0, 16);
    print(`mapAsync=${mapped}`);
    printError();

    using layout = device.createBindGroupLayout({ entries: [] });
    using group = device.createBindGroup({ layout, entries: [] });
    using failedGroup = device.createBindGroup({ layout, entries: [{ binding: 0, buffer }] });
    print(`failedGroup.disposed=${failedGroup.disposed}`);
    printError();

    device.pushErrorScope("validation");
    using shader = device.createShaderModule({
      code: "@vertex fn vs() -> @builtin(position) vec4f { return vec4f(0,0,0,1); } @fragment fn fs() -> @location(0) vec4f { return vec4f(1); }",
    });
    using pipeline = device.createRenderPipeline({
      vertex: { module: shader, entryPoint: "vs", buffers: [] },
      fragment: { module: shader, entryPoint: "fs", targets: [{ format: "rgba8unorm" }] },
    });
    const validationError = await device.popErrorScope();
    if (validationError != null) {
      print("pipeline:invalid");
      print("FAIL");
      return;
    }
    pipeline.dispose();
    group.dispose();
    pass.setPipeline(pipeline);
    print("pass.setPipeline returned");
    printError();
    pass.setBindGroup(0, group);
    print("pass.setBindGroup returned");
    printError();
    pass.end();

    using secondView = target.createView();
    secondView.dispose();
    using failedPass = encoder.beginRenderPass({
      colorAttachments: [
        { view, loadOp: "load", storeOp: "store" },
        { view: secondView, loadOp: "load", storeOp: "store" },
      ],
    });
    print(`failedPass.disposed=${failedPass.disposed}`);
    printError();
    failedPass.setPipeline(pipeline);
    print("failedPass.setPipeline returned");
    printError();

    using source = device.createBuffer({ size: 4, usage: GPUBufferUsage.COPY_SRC + GPUBufferUsage.COPY_DST });
    using readback = device.createBuffer({ size: 4, usage: GPUBufferUsage.COPY_DST + GPUBufferUsage.MAP_READ });
    queue.writeBuffer(source, 0, [17, 34, 51, 68]);
    encoder.copyBufferToBuffer(source, 0, readback, 0, 4);
    using copy = encoder.finish();

    using emptyEncoder = device.createCommandEncoder();
    using discarded = emptyEncoder.finish();
    discarded.dispose();
    queue.submit([copy, discarded]);
    print("queue.submit returned");
    printError();
    buffer.dispose();
    print(`secondDispose=${buffer.disposed}`);
    printError();

    queue.submit([copy]);
    source.dispose();
    const done = await queue.onSubmittedWorkDone();
    print(`submitted=${done}`);
    if (!await readback.mapAsync(GPUMapMode.READ, 0, 4)) { print("FAIL readback map"); return; }
    const bytes = readback.readMappedRange(0, 4);
    print(`copy=${bytes.join(",")}`);
    readback.unmap();

    buffer.destroy();
    buffer.label("second");
    for (let i: i32 = 0; i < 63; i += 1) buffer.unmap();
    const first = gpu.nextUsageError();
    let count: i32 = first == null ? 0 : 1;
    while (gpu.nextUsageError() != null) count += 1;
    print(`overflow.count=${count}`);
    print(first == null ? "null" : first);
  }
  printError();
  gpu.dispose();
}
