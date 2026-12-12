# P49 — a depth-only render pipeline

Rules: `render.md` RN27, RN28. Pins: subscript `48ec01ea`, yawgpu
`3cea057` (`metal,tiled`).

## Decisions

- The declaration sets `depthOnly: true` in the spec. The runtime
  reads that member, not the fragment entry name, to select the
  depth-only descriptor.
- `<name>_FRAGMENT_ENTRY` is `""`, so a program calls
  `createRenderPipeline` with the RN11 arguments for both forms.
- `format` stays a required member of `RenderPipelineSpec`. A
  depth-only pipeline does not use it.
- No instanced depth-only form. The request marks it optional.
- The `depthBias` members already reach the native pipeline through
  the API layer (`GPUDepthStencilState`). x43 checks them on a real
  adapter.

## Red

A draft `b47-depth-only.ts` against the P48 library failed the
typegpu-gen test suite (231 passed, 2 failed):

```text
error[S016]: `renderPipelineDepth` is not exported by `./typegpu`
 --> b47-depth-only.ts:6:30
```

After the implementation, each rejection gave its diagnostic:

- `rn27-missing-depth-stencil.ts`, `rn27-null-depth-stencil.ts`, and
  `rn27-targets.ts`: an RN27 author diagnostic each.
- `rn27-unreached-binding.ts`: `RN9: binding `offset` is not reached
  by the vertex kernel`.
- Trap fixtures `depth-only-fragment-entry.ts`,
  `depth-only-null-depth-stencil.ts`, and `depth-only-subpass.ts`:
  the three RN27 rule 7 traps, checked in
  `traps::depth_only_pipeline_traps_are_named`.

## Gate

Run 1, `tools/gate.sh --require-backend` with yawgpu `3cea057`
(`target-metal-tiled`): red, 811 s. One failure:
`scopes::every_program_scopes_exactly_its_shader_and_pipeline_creation_calls`
(`b47-depth-only.ts: expected one validation scope around 2 creation
call(s), found [Push, BufferWrite, Creation, Creation, Pop]`). The
b47 scope now starts after the buffer writes.

Run 2: green, 840 s, 540 passed, 1 ignored.

## Live

`tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=metal` on the
reference machine:

- Run 1: green, 485 s, 1 passed.
- Run 2, with the lower bias bound: green, 480 s, 1 passed.

x43 passes on the dev and the ship tier: the ramp is exact, and the
bias delta is in `1e-5 < delta < 0.001` (expected `1000 * 2^-24`,
about 5.96e-5, at depth 0.5). The Vulkan run is the owner's.

## Review

A no-context Opus review gave no CRITICAL finding. Fixes:

- MAJOR: the Red, Gate, Live, and Review sections were empty. Filled.
- MINOR: the null `depthStencil` and the subpass traps of RN27 rule 7
  had no fixture. Two trap fixtures added. RN28 rule 3 now lists them.
- MINOR: no fixture for an unreached binding of a depth-only
  pipeline. `rn27-unreached-binding.ts` added.
- MINOR: x43 had no lower bound for the bias, so one unit of bias
  passed. The bound is now `1e-5`.
- MINOR: the `RenderPipelineSpec` doc comment lost which members the
  generator and the runtime read. Restored.
- MINOR: RN27 rule 5 did not list `<name>_LOCATION`, and rule 2
  overstated who sets `depthOnly`. Both rules corrected.
