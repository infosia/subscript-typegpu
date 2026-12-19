# P56 — texture and sampler helper arguments

Rules: `kernel.md` K37 Rev 1. Pins: subscript `48ec01ea`, yawgpu
`3cea057` (`metal,tiled`).

## Decisions

- The rule admits every read-only sampled texture wrapper and both
  sampler wrappers (K37 rule 8). The request names five. A
  `Texture2dArray<T>` and a `Texture2d<T>` with a non-`f32` item have
  the same binding shape, and one rule for the set is simpler than an
  exception list.
- A `Sampler` parameter is needed for a `sample` call in a shared
  helper, so the rule admits it with the textures.
- Storage textures and `InputAttachment<T>` stay out (rule 8). The
  request excludes them, and a write through a helper parameter is
  outside K37 rule 6.
- TX15 rule 6 and TX19 rule 4 (Rev 0) kept the depth wrappers out of
  K37. Both get Rev 1, and the three K5 fixtures
  `tx15-comparison-sampler-helper-parameter.ts`,
  `tx15-depth-texture-helper-parameter.ts`, and
  `tx19-depth-cube-helper-parameter.ts` are removed.
- A helper can now call `sample` or `sampleCompare` on a parameter.
  The fragment-only check of TX3 and TX19 follows the helper calls
  from a compute or a vertex entry. `tx3-compute-helper-sample.ts`
  and `tx19-vertex-helper-sample-compare.ts` show it.

## Red

Before the change, the draft `b53-texture-helper.ts` gave:

```text
error[S100]: K5: reference class `TextureDepth2d` is not a kernel value type (author)
 --> b53-texture-helper.ts:27:18
```

After the change, each new fixture gave one diagnostic: K37 for
`k37-texture-local-initializer.ts`, `k37-texture-return.ts`, and
`k37-sampler-comparison.ts`, K5 for
`k5-storage-texture-helper-parameter.ts`, TX3 for
`tx3-compute-helper-sample.ts`, and TX19 for
`tx19-vertex-helper-sample-compare.ts`.

## Live

`tools/live.sh` on Metal, yawgpu `3cea057` (`metal,tiled`): green,
1 passed, 535 s. `x48-live-texture-helper` renders both pipelines
under dev and ship, and the two targets are equal and equal to the
expected pixels.

## Gate

`tools/gate.sh --require-backend` with yawgpu `3cea057`: green,
547 passed, 0 failed, 1 ignored, 928 s.

Rerun after the review fixes: green, 547 passed, 0 failed, 1 ignored,
920 s. Round 2 changed programs and fixtures only, so the live run
did not run again.

## Review

A no-context Opus review found no CRITICAL. It checked the rule 9 use
check (a local, an assignment, a return, a comparison, a ternary, a
value class argument, a non-binding argument, and a builtin argument
give K37, and K9 rejects a capture), the stage reach through helpers,
and the `pipeline.rs` refactor, and found no defect.

- MAJOR, fixed: `Texture2dArray<T>`, `TextureDepthCube`, and
  `ComparisonSampler` had no accepted program. K37 rule 10 adds a
  third b53 pipeline. Its golden holds `colorAt_colorA`,
  `colorAt_colorB`, `layerAt_layer_layers`, and
  `compareCube_cube_comparison`. The generator needed no change.
- MINOR, fixed: no module held two specializations of one helper,
  and no helper mixed a `Uniform<T>` and a texture parameter. The
  third pipeline covers both.
- MINOR, fixed: the K5 fixture had a `k37-` name. It is now
  `k5-storage-texture-helper-parameter.ts`.
- MINOR, fixed: a blank line in Decisions and a long line in
  `texture.md` TX21.
- MINOR, recorded: a `sample` call in a helper under non-uniform
  control reaches the backend, the same as in an entry (K40 rule 7).
- b53 had no PI14 scope. Round 2 added one around the three pipeline
  creations.
