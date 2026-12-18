// module: m51-derivatives
// purpose: compute a mip level from texture coordinate derivatives
// exercises: K29, K40, K41

import { WgslShellSpec, dpdx, dpdy, wgslShell } from "./typegpu";
import { Vec2f } from "./typegpu-types";

function log2f(value: f32): f32 {
  return Math.log2(value as f64) as f32;
}

const log2Shell: WgslShellSpec = wgslShell(log2f, { body: "return log2(value);" });

export function leafMip(uv: Vec2f, size: f32): f32 {
  const footprint = Math.max(dpdx(uv).length() as f64, dpdy(uv).length() as f64) as f32;
  const scaled = size * footprint;
  return log2f(Math.max(1.0, scaled as f64) as f32);
}
