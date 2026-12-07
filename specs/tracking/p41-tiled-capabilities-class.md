# P41 — a value class for the tiled capabilities

Rule: `api-layer.md` J19 Rev 1 rule 3a. Pin: subscript `a92010d2`
(§409).

## Red

`cargo test --offline -p subscript-typegpu-webgpu-gen
tiled_capabilities_value_class` against the P40 `lib/webgpu.ts`
exited 101:

```text
expected @ValueType directly above export class GPUTiledCapabilities
```

After the generator change, the test passes. The regenerated diff in
`lib/webgpu.ts` is the class declaration and the success return of
`GPUAdapter.tiledCapabilities()`. b40 matches its golden on both
tiers with the `readonly` fields.

## Gate

`tools/gate.sh --require-backend` green, 745 s, 518 passed, 1
ignored (live). The previous row is 759 s (the re-pin to
`a92010d2`).

## Live

`tools/live.sh` on Metal green, 309 s. x35 matches its golden on
both tiers.

## Phase review

A no-context Opus review found no CRITICAL and no MAJOR finding.

| Severity | Finding | Resolution |
| --- | --- | --- |
| MINOR | J19 heading paragraph wraps past the line width | Rewrapped |
| MINOR | J19 Tests: "Red: the test against …" is a fragment | Rewritten as a sentence |
| MINOR | Gate, Live, and Phase review sections pending | Filled |
| Note | The test does not check the copy into a new value | Accepted: a `return caps;` fails the type check through b40 |
