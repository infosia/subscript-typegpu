// expected-rule: RN5
import { FragmentInvocation, renderPipeline, RenderPipelineSpec, VertexInvocation } from "./typegpu";
import { Vec3h, Vec4f } from "./typegpu-types";
@ValueType class Vertex { value: Vec3h; constructor(value: Vec3h) { this.value = value; } }
@ValueType class Varyings { position: Vec4f; constructor(position: Vec4f) { this.position = position; } }
function vert(value: Vertex, ctx: VertexInvocation): Varyings { return new Varyings(new Vec4f(0.0, 0.0, 0.0, 1.0)); }
function frag(input: Varyings, ctx: FragmentInvocation): Vec4f { return input.position; }
const pipeline: RenderPipelineSpec = renderPipeline<Vertex, Varyings, Vec4f>(vert, frag, { format: "rgba8unorm" });
