@group(0u) @binding(0u) var source: texture_depth_2d;
@group(0u) @binding(1u) var<storage, read_write> values: array<f32>;

const WIDTH: u32 = 4u;

@compute @workgroup_size(1u, 1u, 1u)
fn loadDepth(@builtin(global_invocation_id) globalId: vec3<u32>) {
  let x = globalId.x;
  let y = globalId.y;
  values[y * WIDTH + x] = textureLoad(source, vec2<i32>(i32(x), i32(y)), 0u);
}
