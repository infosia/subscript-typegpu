// expected-rule: K14
// expected-message: specialized helper `g_x_y_z` collides with another WGSL declaration
import { computePipeline2, Storage } from "./typegpu";
class Left { constructor(public x_y: Storage<u32>, public z: Storage<u32>) {} }
class Right { constructor(public x: Storage<u32>, public y_z: Storage<u32>) {} }
function g(a: Storage<u32>, b: Storage<u32>): u32 { return a[0] + b[0]; }
function kernel(left: Left, right: Right): void {
  g(left.x_y, left.z);
  g(right.x, right.y_z);
}
const pipeline = computePipeline2<Left, Right>(kernel, { name: "pipeline", workgroupSize: [1, 1, 1] });
