// expected-rule: RN25
// expected-message: use the Vec4f result

import { InputAttachment, renderPipelineL } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Point { constructor(public position: Vec4f) {} }
class Inputs { constructor(public source: InputAttachment<f32>) {} }

function vert(res: Inputs, value: Vertex): Point { return new Point(value.point); }
function frag(res: Inputs): Vec4f { res.source.load(); return new Vec4f(0.0, 0.0, 0.0, 1.0); }
const pipeline = renderPipelineL(vert, frag, { format: "rgba8unorm" });
