# P50 — a cube depth texture binding

Rules: `texture.md` TX19 to TX21. Pins: subscript `48ec01ea`, yawgpu
`3cea057` (`metal,tiled`).

## Decisions

- The host supports the `nearest` filter only (TX20 rule 4). The
  request accepts this. A GPU `linear` compare filters across the face
  edges.
- The wrapper has no `load`. WGSL has no `textureLoad` for a cube
  texture.
- x44 writes a plane, not a constant, into each face (TX21 rule 2).
  The constant part checks the face selection. The slope checks the
  `u` and `v` orientation of the face table, which is *(docs)* until
  x44 runs.
- `TextureDepth2dArray` is not in this phase. The request excludes it.

## Red

A draft `b48-depth-cube.ts` against the P49 library failed the
typegpu-gen test suite (231 passed, 2 failed, 106.54 s):

```text
error[S016]: `TextureDepthCube` is not exported by `./typegpu`
 --> b48-depth-cube.ts:13:3
```

After the implementation, each rejection gave its diagnostic:

- `tx19-compute-sample-compare-cube.ts`: `TX19:
  TextureDepthCube.sampleCompare is legal only in a fragment kernel`.
- `tx19-depth-cube-helper-parameter.ts`: `K5: reference class
  TextureDepthCube is not a kernel value type`.
- `tx19-vertex-sample-compare-cube.ts`: `TX19:
  TextureDepthCube.sampleCompare is legal only in a fragment kernel`.
- The trap fixture `depth-cube-linear-sampler.ts`: `TX20
  TextureDepthCube.sampleCompareLevel filter=linear is not supported`.

x44 red (TX21 rule 3), `tools/live.sh` with
`SUBSCRIPT_TYPEGPU_BACKEND=metal`, layers 0 and 1 swapped in the
depth passes: red, 481.81 s, 0 passed, 1 failed. The dev tier
printed:

```text
face sums: 2,1,3,4,5,6
texel orientation: 8/12
host parity: 60/66
FAIL
```

## Gate

Run 1, `tools/gate.sh --require-backend` with yawgpu `3cea057`
(`target-metal-tiled`), with the review fixes: green, 858 s, 541
passed, 1 ignored.

## Live

`tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=metal` on the
reference machine:

- Run 1: green, 521.86 s, 1 passed. x44 passes on the dev and the
  ship tier. The face sums are `1,2,3,4,5,6`, and 12 of 12 texels
  have the TX20 orientation. The TX20 face table, which was *(docs)*,
  holds on Metal.
- Run 2, with the review fixes: green, 494.31 s, 1 passed.

The Vulkan run is the owner's.

## Review

A no-context Opus review gave no CRITICAL finding. Fixes:

- MAJOR: the b48 faces were near constants. A face swap that kept the
  parity, or a flipped u, passed the headless gate. b48 now uses the
  x44 planes on a 4x4 cube with the x44 center and texel cases (TX21
  rule 1). Its tie cases use the new image, and each tie result
  changes if the other axis wins.
- MINOR: no vertex rejection for TX19. Added
  `tx19-vertex-sample-compare-cube.ts`.
- MINOR: TX21 rule 4 claimed a neighbor texel. Corrected to "another
  texel of the face".
- MINOR: TX20 rule 1 did not state that a GPU tie is not defined.
  Added.
- MINOR: a `linear` sampler in `sampleCompare` trapped with the name
  `sampleCompareLevel`. `sampleCompare` now checks the filter first.
