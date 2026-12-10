// program: b43-backend-type
// purpose: report the adapter and device backend types on Noop
// exercises: J21
// questions: none

import { gpu } from "./webgpu";

export async function main(): Promise<void> {
  using instance = gpu;
  const adapterResult = await gpu.requestAdapter();
  if (adapterResult == null) { print("FAIL adapter"); return; }
  using adapter = adapterResult;
  const deviceResult = await adapter.requestDevice();
  if (deviceResult == null) { print("FAIL device"); return; }
  using device = deviceResult;
  const adapterInfo = adapter.info();
  if (adapterInfo == null) { print("FAIL adapter info"); return; }
  const deviceInfo = device.adapterInfo();
  if (deviceInfo == null) { print("FAIL device info"); return; }
  print(`adapter.backendType=${adapterInfo.backendType}`);
  print(`device.backendType=${deviceInfo.backendType}`);
}
