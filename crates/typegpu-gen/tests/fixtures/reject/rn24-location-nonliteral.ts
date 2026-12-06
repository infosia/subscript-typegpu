// expected-rule: RN24
// expected-message: location must be a u32 literal

import { InputAttachment, renderPipelineL } from "./typegpu";
import { Vec4f } from "./typegpu-types";

@ValueType class Vertex { constructor(public point: Vec4f) {} }
@ValueType class Point { constructor(public position: Vec4f) {} }
class Inputs { constructor(public source: InputAttachment<f32>) {} }

function vert(res: Inputs, value: Vertex): Point { return new Point(value.point); }
function frag(res: Inputs): Vec4f { return res.source.load(); }
const slot: u32 = 1;
const pipeline = renderPipelineL(vert, frag, { format: "rgba8unorm", location: slot });
