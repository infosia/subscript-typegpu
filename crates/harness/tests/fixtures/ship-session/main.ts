import { GPUBufferUsage } from "./webgpu";

let hostDevice: SubscriptTypegpuDevice = subscript_typegpu_device_null();

export function init(device: SubscriptTypegpuDevice): void {
  hostDevice = device;
  print("init");
}

export function frame(index: u32): void {
  const descriptor = new SubscriptTypegpuBufferDescriptor("frame", GPUBufferUsage.COPY_DST, 4, false);
  const buffer = subscript_typegpu_device_create_buffer(hostDevice, descriptor);
  const queue = subscript_typegpu_device_get_queue(hostDevice);
  const bytes = Context.bytesOf<u32>(index);
  const written = subscript_typegpu_queue_write_buffer_range(queue, buffer, 0, 0, 4, bytes);
  const size = subscript_typegpu_buffer_get_size(buffer);
  subscript_typegpu_buffer_release(buffer);
  subscript_typegpu_queue_release(queue);
  print(`frame=${index} size=${size} written=${written}`);
}

export function shutdown(): void {
  hostDevice = subscript_typegpu_device_null();
  print("shutdown");
}

async function index(): Promise<i32> {
  return 0;
}

export async function warmup(): Promise<void> {
  print("async start");
  const value = await index();
  print(`async end=${value}`);
}

function readEmpty(offset: i32): void {
  const values: i32[] = [];
  print(`${values[offset]}`);
}

export function fail(): void {
  print("before trap");
  readEmpty(0);
}

export async function failAsync(): Promise<void> {
  print("before await");
  const offset = await index();
  print("after await");
  readEmpty(offset);
}

export function printI8(value: i8): void {
  print(`i8=${value}`);
}

export function printI16(value: i16): void {
  print(`i16=${value}`);
}

export function printU64(value: u64): void {
  print(`u64=${value}`);
}

export function printF16(value: f16): void {
  print(`f16=${value}`);
}

export function printF32(value: f32): void {
  print(`f32=${value}`);
}

export function printF64(value: f64): void {
  print(`f64=${value}`);
}

export function printBool(value: boolean): void {
  print(`boolean=${value}`);
}

