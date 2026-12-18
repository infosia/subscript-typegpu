struct Vertex {
  @location(0u) point: vec4<f32>,
}

struct Varyings {
  @builtin(position) position: vec4<f32>,
}

@vertex
fn vertex(value: Vertex) -> Varyings {
  return Varyings(value.point);
}

@fragment
fn fragment(value: Varyings) -> @location(0u) vec4<f32> {
  let scalar = value.position.x;
  var pair = value.position.xy;
  var triple = value.position.xyz;
  var quad = value.position;
  return vec4<f32>(dpdx(scalar) + dpdxCoarse(scalar) + dpdxFine(scalar) + dpdy(scalar) + dpdyCoarse(scalar) + dpdyFine(scalar) + fwidth(scalar) + fwidthCoarse(scalar) + fwidthFine(scalar), dpdx(pair).x + dpdxCoarse(pair).x + dpdxFine(pair).x + dpdy(pair).y + dpdyCoarse(pair).y + dpdyFine(pair).y + fwidth(pair).x + fwidthCoarse(pair).x + fwidthFine(pair).x, dpdx(triple).x + dpdxCoarse(triple).x + dpdxFine(triple).x + dpdy(triple).y + dpdyCoarse(triple).y + dpdyFine(triple).y + fwidth(triple).z + fwidthCoarse(triple).z + fwidthFine(triple).z, dpdx(quad).x + dpdxCoarse(quad).x + dpdxFine(quad).x + dpdy(quad).y + dpdyCoarse(quad).y + dpdyFine(quad).y + fwidth(quad).w + fwidthCoarse(quad).w + fwidthFine(quad).w);
}
