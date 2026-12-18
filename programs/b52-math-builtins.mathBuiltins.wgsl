@group(0u) @binding(0u) var<storage, read_write> output: array<f32>;

@compute @workgroup_size(1u, 1u, 1u)
fn mathKernel() {
  let positive = 2.0f;
  let negative = -2.75f;
  let fraction = 0.5f;
  output[0u] = log2(positive);
  output[1u] = trunc(negative);
  output[2u] = sign(negative);
  output[3u] = atan2(fraction, positive);
  output[4u] = asin(fraction);
  output[5u] = acos(fraction);
  output[6u] = atan(fraction);
  output[7u] = asinh(fraction);
  output[8u] = acosh(positive);
  output[9u] = atanh(fraction);
  output[10u] = sinh(fraction);
  output[11u] = cosh(fraction);
  output[12u] = tanh(fraction);
}
