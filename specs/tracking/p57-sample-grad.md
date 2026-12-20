# P57 — explicit sample gradients

Rules: `texture.md` TX22, TX23. Pins: subscript `48ec01ea`, yawgpu
`3cea057` (`metal,tiled`).

## Decisions

- `Texture2dArray<T>` gets no `sampleGrad` (TX22 rule 5). Its
  `sampleLevel` and `sample` trap on the host and have no GPU form,
  so the request's condition for an array form is not met.
- x49 accepts a difference of 4 of 255 between `sample` and
  `sampleGrad` with the same derivatives (TX23 rule 2 Rev 1). The
  filter result of a GPU is not specified bit for bit. The first live
  run on Metal measured a largest difference of 2 of 255 against the
  Rev 0 limit of 1, and failed. A mip level step is 16 of 255, and the
  draw with four times the derivatives differed by up to 34 of 255
  and changed all 65536 pixels. A limit of 4 is a quarter of a mip
  level step and well below 34.

- x49 keeps each `Vec4f` literal away from a half-integer product
  with 255 (RN14). The first gate failed the pixel color check on the
  clip-space `z` values 0.5 and 3.5. They are now 0.25 and 3.0. The
  pass has no depth attachment, so the image does not change.
- The first x49 draft used the generic `createBuffer` of
  `typegpu.ts` for the mode and vertex buffers. Codex reported a
  build failure from duplicate specializations in the compiler
  lowering, and the program uses `GPUDevice.createBuffer` instead.
  This report is not reproduced here.

## Red

Before the change, the draft `b54-sample-grad.ts` gave
`` error[S018]: `Texture2d<f32>` has no method `sampleGrad` `` three
times. The x49 draw with four times the derivatives is the red of the
draw with the plain derivatives: it differs from `sample` by up to 34
of 255 and changes all 65536 pixels.

## Live

`tools/live.sh` on Metal, yawgpu `3cea057` (`metal,tiled`):

1. Red, 524 s: x49 printed `largestDifference=2`, against the Rev 0
   limit of 1.
2. Green, 544 s, with the TX23 rule 2 Rev 1 limit of 4.
3. Green, 543 s, after the `z` literal change. A direct dev run of
   x49 printed `largestDifference=2`, `largestScaledDifference=34`,
   `changedPixels=65536`, and `PASS`.

## Gate

`tools/gate.sh --require-backend` with yawgpu `3cea057`:

1. Red, 911 s: `pixel_colors::every_pixel_oracle_color_literal_has_stable_unorm_conversion`
   failed on the x49 `z` literals.
2. Green, 548 passed, 0 failed, 1 ignored, 930 s.

## Review

A no-context Opus review found no CRITICAL and no MAJOR. It checked
the emission, the absence of a stage and a K40 check, the K37 sampler
argument, the host trap message, the uniform derivatives before the
branch in x49, and the record of the tolerance change.

- MINOR, fixed: the TX23 rule 2 Rev 1 note broke a paragraph, and
  the tracking text named the margin to the red imprecisely.
- MINOR, recorded: no program calls `sampleGrad` in a vertex or a
  compute kernel. The code applies no stage check, and WGSL allows
  the call in each stage *(docs)*.
- MINOR, recorded: each x49 mip level is one solid color, so the
  `uv + (1, 0)` branch shows only that the call is legal in
  non-uniform control flow, not the `repeat` address mode.
- MINOR, recorded: the b54 host equality holds by construction,
  because the host body calls `sampleLevel`. It pins TX22 rule 4.
- MINOR, recorded: a coverage failure in x49 prints two `FAIL` lines.
