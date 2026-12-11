@group(0u) @binding(0u) var<storage, read> samples_0: array<u32>;
@group(0u) @binding(1u) var<storage, read_write> result: array<u32>;
@group(1u) @binding(0u) var<storage, read> samples_1: array<u32>;

fn readFirst_u32_samples_0() -> u32 {
  return samples_0[0u];
}

fn readFirst_u32_samples_1() -> u32 {
  return samples_1[0u];
}

fn firstOr_samples_0(fallback: u32) -> u32 {
  if (arrayLength(&samples_0) == 0u) {
    return fallback;
  }
  return readFirst_u32_samples_0();
}

fn firstOr_samples_1(fallback: u32) -> u32 {
  if (arrayLength(&samples_1) == 0u) {
    return fallback;
  }
  return readFirst_u32_samples_1();
}

@compute @workgroup_size(1u, 1u, 1u)
fn samplesKernel() {
  result[0u] = firstOr_samples_0(0u) + firstOr_samples_1(0u);
}
