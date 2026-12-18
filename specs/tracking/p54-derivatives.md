# P54 — derivative builtins

Rules: `kernel.md` K40, K41. Pins: subscript `48ec01ea`, yawgpu
`3cea057` (`metal,tiled`).

## Decisions

- The nine functions are generic free functions `<T>(value: T): T`
  (K40 rule 1). The float vectors carry their math as methods (K10),
  but the request writes `dpdx(uv)`, and one free function serves the
  scalar and the vector forms.
- The host body traps (K40 rule 6). A host value of 0 is false, and
  the host runs one invocation at a time.
- The generator checks uniformity (K40 rule 4) with the K22 taint
  analysis. The requester measured that a shell call under a
  non-uniform branch reaches the backend without a source position.
- `sample` (TX3) keeps its current rule. A new uniformity check for it
  can reject programs that pass today. No request asks for it.

- `x47` and `b51` share `leafMip` through `programs/m51-derivatives.ts`.
  `Math.log2` is outside K11, so the module uses a K29 shell `log2f`
  with a `Math.log2` host body.

## Red

A draft `b51-derivatives.ts` against the P53 library failed the
typegpu-gen test suite (231 passed, 2 failed, 107.51 s):

```text
error[S016]: `dpdx` is not exported by `./typegpu`
 --> b51-derivatives.ts:6:10
```

After the implementation, each K41 rule 3 rejection gave its
diagnostic, for example:

```text
error[S100]: K40: call to helper `mip` that reaches `dpdx()` at k40-divergent-helper.ts:15:10 is under non-uniform control from parameter `value` (author)
error[S100]: K40: `dpdxFine()` is under non-uniform control from binding `source` (author)
error[S100]: K40: vertex entry `vertex` reaches `dpdx()` (author)
```

## Live

`tools/live.sh` on Metal, yawgpu `3cea057` (`metal,tiled`): green,
1 passed, 573 s. `x47-live-derivatives` reads `dpdx` 0.125, `dpdy`
0, `fwidth` 0.125, and `leafMip` 1 at each of the 16 pixels.

Rerun after the review fixes: green, 1 passed, 526 s. `x47` reads
`dpdx` 0.125, `dpdy` 0.5, `fwidth` 0.625, and `leafMip` 2 at each of
the 16 pixels.

## Gate

`tools/gate.sh --require-backend` with yawgpu `3cea057`: green,
547 passed, 0 failed, 1 ignored, 1000 s. The wall time is 102 s above
P53 (898 s), below the 2x red line.

Rerun after the review fixes: green, 547 passed, 0 failed, 1 ignored,
913 s.

## Review

A no-context Opus review of the round 1 tree found no CRITICAL.

- MAJOR, fixed: most K40 rule 4 cases had no red fixture. K41 rule 3
  now names one fixture per case. Round 2 added eleven fixtures
  (`k40-divergent-while`, `-for`, `-do-while`, `-conditional`,
  `-loop-return`, `-loop-break`, `-loop-continue`, `-switch-break`,
  `-and`, `-or`, `-method`). Each gives one K40 diagnostic at the
  derivative or the helper call. The generator needed no change.
- MINOR, fixed: x47 checked only `dpdx`. K41 rule 2 now uses a
  `Vec2f` ramp and checks `dpdx` 0.125, `dpdy` 0.5, `fwidth` 0.625,
  and `leafMip` 2.
- MINOR, fixed: the K22 analysis doc comment was lost, and new items
  had no doc comments. The nine library functions had no doc comments.
  `m51-derivatives.ts` had no module header.
- MINOR, partly fixed: the extra `derivative_builtin` condition is
  removed from `declared_call`. It stays in `dependencies`: a
  specialized generic derivative carries a call-site position, and
  without the condition the generator walks the host trap body and
  reports K5 in `typegpu.ts`.
