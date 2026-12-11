// program: b44-borrowed-adapter
// purpose: compare adapter queries and verify that the owned adapter outlives a borrowed wrapper
// exercises: J16, J22
// questions: none

import { gpu, GPUAdapter, GPUAdapterInfo, GPUTiledCapabilities } from "./webgpu";

function sameInfo(left: GPUAdapterInfo | null, right: GPUAdapterInfo | null): boolean {
  if (left == null) return right == null;
  if (right == null) return false;
  return left.vendor == right.vendor && left.architecture == right.architecture &&
    left.device == right.device && left.description == right.description &&
    left.backendType == right.backendType;
}

function sameCapabilities(left: GPUTiledCapabilities | null, right: GPUTiledCapabilities | null): boolean {
  if (left == null) return right == null;
  if (right == null) return false;
  return left.maxSubpasses == right.maxSubpasses &&
    left.maxSubpassColorAttachments == right.maxSubpassColorAttachments &&
    left.maxInputAttachments == right.maxInputAttachments &&
    left.estimatedTileMemoryBytes == right.estimatedTileMemoryBytes;
}

export async function main(): Promise<void> {
  using instance = gpu;
  const result = await gpu.requestAdapter();
  if (result == null) { print("FAIL adapter"); return; }
  using owned = result;
  const borrowed = GPUAdapter.borrow(gpu.instance, owned.adapter);

  print(`info.equal=${sameInfo(borrowed.info(), owned.info())}`);
  print(`hasMultiSubpass.equal=${borrowed.hasMultiSubpass() == owned.hasMultiSubpass()}`);
  print(`tiledCapabilities.equal=${sameCapabilities(borrowed.tiledCapabilities(), owned.tiledCapabilities())}`);

  borrowed.dispose();
  borrowed.dispose();
  borrowed.info();
  const error = gpu.nextUsageError();
  print(error == null ? "usage=null" : error);

  print(`owned.info=${owned.info() != null}`);
  const deviceResult = await owned.requestDevice();
  print(`owned.device=${deviceResult != null}`);
  if (deviceResult == null) return;
  using device = deviceResult;
}
