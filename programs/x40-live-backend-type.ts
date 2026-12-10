// program: x40-live-backend-type
// purpose: check that the adapter and device report the same hardware backend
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
  const backendType = adapterInfo.backendType;
  const sameBackend = backendType == deviceInfo.backendType;
  const hardwareBackend = backendType == "metal" || backendType == "vulkan" || backendType == "d3d12";
  print(`sameBackend=${sameBackend}`);
  print(`hardwareBackend=${hardwareBackend}`);
  print(sameBackend && hardwareBackend ? "PASS" : "FAIL backend type");
}
