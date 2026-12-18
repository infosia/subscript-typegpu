# P53 — a depth pipeline with a fragment kernel

Rules: `render.md` RN29, RN30, RN27 Rev 1, RN28 Rev 1. Pins: subscript
`48ec01ea`, yawgpu `3cea057` (`metal,tiled`).

## Decisions

- Two new declaration functions, `renderPipelineDepthFragment` and
  `renderPipelineDepthFragmentL`, take the arguments of
  `renderPipeline` and `renderPipelineL`. The vertex-only forms
  `renderPipelineDepth` and `renderPipelineDepthL` do not change.
- The runtime selects a fragment state with an empty target list by
  `depthOnly` and a non-empty fragment entry. The RN27 trap for that
  case is retired. A `depthOnly` member in a spec literal is now a
  generator diagnostic (RN29 rule 7), so a color declaration cannot
  reach the depth descriptor.
- A depth-only pipeline in a subpass stays out of scope
  (`createSubpassRenderPipeline` traps with RN27). The request names a
  tiled frame plan with a depth-only pass. In the requester's rules
  (subscript-render `shadow.md` SH2 rules 1 and 3, read at its commit
  `a69e280`), a depth pass with no earlier color pass is a leading
  pass, and a leading pass runs as an ordinary render pass before the
  subpass pass. A depth pass after a subpass pass is a plan error
  there. So `createRenderPipeline` serves the tiled path, and x46
  covers that pass form.

## Red

Before the implementation, the generator CLI gave:

```text
b50-depth-fragment.ts
error[S016]: `renderPipelineDepthFragment` is not exported by `./typegpu`
rn23-target-void-result.ts
error[S100]: RN23: fragment result must be Vec4f or a @ValueType class of Vec4f fields (author)
rn29-spec-depth-only.ts
exit=0
rn27-depth-fragment-missing-depth-stencil.ts
error[S016]: `renderPipelineDepthFragment` is not exported by `./typegpu`
```

`cargo test -p subscript-typegpu-gen` failed (231 passed, 2 failed,
114.02 s). The RN23 fixture gave the old message with no fix, and the
`depthOnly` fixture gave no diagnostic.

## Live

- Run 1: `tools/live.sh` on Metal (Apple M2), green, 1 passed,
  530.38 s. x46 passed.

## Gate

- `tools/gate.sh --require-backend` with yawgpu `3cea057`, green,
  898 s, 546 passed, 1 ignored. The review fixes after this run
  change comments only.

## Review

A no-context phase review found no CRITICAL, no MAJOR, and three
MINOR findings.

- MINOR: the `RenderPipelineSpec` doc comment said that the runtime
  omits the fragment state for each depth-only spec. Fixed: the
  comment names the fragment entry condition.
- MINOR: RN29 rule 3 did not state the K1 rule for a kernel that
  omits the layout parameter, and a `render.rs` comment named color
  pipelines only. Fixed in the rule and in the comment.
- MINOR, recorded: the `depthOnly` member check returns early on an
  internal error and drops the other collected diagnostics. The
  `location` read uses the same form.
