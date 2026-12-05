@group(0u) @binding(0u) var<storage, read> source: array<u32>;
@group(0u) @binding(1u) var<storage, read_write> result: array<u32>;

@compute @workgroup_size(4u, 1u, 1u)
fn copyWords(@builtin(global_invocation_id) globalId: vec3<u32>) {
  let i = globalId.x;
  result[i] = source[i];
}
