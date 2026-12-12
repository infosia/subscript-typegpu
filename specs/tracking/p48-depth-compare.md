# P48 — depth comparison in kernels

Rules: `texture.md` TX1 Rev 2, TX15 to TX18. Pins: subscript
`48ec01ea`, yawgpu `3cea057` (`metal,tiled`).

## Decisions

- The usage example of the request calls `inputs.shadow.value` inside
  a helper that takes the layout class. A texture wrapper has no
  `value`, and a helper cannot take a layout class or a texture
  wrapper (K37 covers `Storage<T>` and `Uniform<T>` only). The kernel
  calls `res.shadow.sampleCompareLevel(res.compare, uv, reference)`.
- The host filter follows `magFilter` (TX17). A host body runs at
  level 0, so the minification filter has no effect there.
- `tx1-comparison-sampler.ts` is deleted. It checked the TX1 Rev 1
  diagnostic that Rev 2 removes.

- A `TextureDepth2d` or `ComparisonSampler` helper parameter gives
  `K5: reference class ... is not a kernel value type` (TX15 rule 6).
  Fixtures: `tx15-depth-texture-helper-parameter.ts`,
  `tx15-comparison-sampler-helper-parameter.ts`.

## Red

A draft `b46-depth-compare.ts` against the P47 library failed the
typegpu-gen test suite (231 passed, 2 failed, 92.10 s):

```text
error[S016]: `ComparisonSampler` is not exported by `./typegpu`
error[S016]: `TextureDepth2d` is not exported by `./typegpu`
```

After the implementation, each new rejection gave its diagnostic:

- `tx16-compute-sample-compare.ts` and `tx16-vertex-sample-compare.ts`:
  `TX16: TextureDepth2d.sampleCompare is legal only in a fragment
  kernel`.
- The trap fixture `comparison-sampler-missing-compare.ts`:
  `TX17 comparisonSamplerFromDescriptor descriptor is missing
  compare`.

## Gate

Run 1, `tools/gate.sh --require-backend` with yawgpu `3cea057`
(`target-metal-tiled`): red, 786 s. One failure:
`simulate::every_host_runnable_b_pipeline_prints_a_host_golden`
(`b46-depth-compare.ts prints 52 host lines for 1 host-runnable
pipelines`). b46 now prints one `host:` line for the compute pipeline
and gives the other result lines the prefix `compare:`.

Run 2: green, 798 s, 539 passed, 1 ignored.

## Live

`tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=metal` on the
reference machine:

- Run 1: green, 471 s, 1 passed.
- Run 2, with the review fixes: green, 465 s, 1 passed.

x42 passes on the dev and the ship tier. The Vulkan run is the
owner's.

## Review

A no-context Opus review gave no CRITICAL finding. Fixes:

- MAJOR: each b46 `linear` point had the weight 0 or 0.5, so a swap
  of `wx` and `1 - wx` did not change the output. b46 now uses a 2x2
  image with one point at weight 0.25 on each axis (result 0.25).
- MAJOR: x42 had no case with the reference equal to the texel depth,
  so a `less-equal` sampler that the backend maps to `less` passed. x42
  adds the case `uv (0.375, 0.5)`, reference 0.375, result 1, for both
  samplers.
- MINOR: no reject fixture for a wrapper as a helper parameter. Two
  fixtures added (see Decisions).
- MINOR: the TX1 heading kept "Rev 1". Fixed.
- MINOR, open: no comparison-sampler program uses `repeat` or
  `mirror-repeat`. `addressTexel` is the TX3 routine and `Texture2d`
  programs cover it.
- MINOR, open: TX15 rule 3 names `depth24plus`, and no program uses
  it. The backend validates the format.

A per-program Rust test that Codex added for b46 was removed. The
data-driven differential suite runs b46.
