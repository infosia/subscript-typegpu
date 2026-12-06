// expected-rule: RN25
// expected-message: in a vertex kernel

import { InputAttachment, renderPipelineL } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Point { constructor(public position: Vec4f) {} }
class Inputs { constructor(public source: InputAttachment<f32>) {} }

function vert(res: Inputs, value: Vertex): Point { return new Point(res.source.load()); }
function frag(res: Inputs): Vec4f { return res.source.load(); }
const pipeline = renderPipelineL(vert, frag, { format: "rgba8unorm" });
