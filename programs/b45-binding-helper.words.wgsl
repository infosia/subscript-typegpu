@group(0u) @binding(0u) var<storage, read> words: array<u32>;
@group(0u) @binding(1u) var<storage, read_write> result: array<u32>;

fn readFirst_u32_words() -> u32 {
  return words[0u];
}

fn firstOr_words(fallback: u32) -> u32 {
  if (arrayLength(&words) == 0u) {
    return fallback;
  }
  return readFirst_u32_words();
}

@compute @workgroup_size(1u, 1u, 1u)
fn wordsKernel() {
  result[0u] = firstOr_words(0u);
}
