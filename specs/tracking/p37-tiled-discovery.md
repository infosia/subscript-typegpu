# P37 — tiled discovery

Contract: `specs/blocks/facade.md` L16 and `specs/blocks/api-layer.md`
J19. Plan: `specs/subscript-typegpu-project-plan.md` P36–P39.

## Source

A request of 2026-12-06 from a downstream renderer (pins
subscript-typegpu `6be24da`), items 1 and 2.

## Decisions

- The feature value `0x70010001` is outside the pinned
  `GPUFeatureName`, so the API layer names it with `hasMultiSubpass`.
- The facade adds the feature to each device request when the adapter
  has it. A program and a host need no change.
- subscript at `b7d6e788` rejects a `@ValueType` source class in a
  `T | null` result (S011). `GPUTiledCapabilities` is a type alias of
  the boundary value class `SubscriptTypegpuTiledCapabilities`.
- The L16 unit test builds a temporary library with the webgpu.h
  names and 17 of the 18 tiled names, and checks the no-table values
  in a child process.
- The gate loads a release yawgpu library with `metal,tiled` (owner
  decision 2026-12-06). b40 prints `tiled=true`, so a library with no
  tiled symbols makes b40 red.

## Red

b40 ran against the API layer before J19. The checker rejected it
with S018 for each of the four J19 members (recorded by the coding
agent).

## Green

- b40 under dev and ship through the harness binary: equal to the
  golden on both tiers. The record starts at `0xFFFFFFFF` in each
  field, so the Noop zeros show that the facade writes back.
- `specs/tracking/coverage.md`: 183 exports, 183 reached.
- Each other `.expected` and `.wgsl` golden is byte-identical to
  `87d7d53`.
- First gate: red on hygiene only, 676 s, 502 passed, 1 ignored.
  `crates/facade/src/tiled_tests.rs` held the text of two parent
  segments in an `include_str!` path. Fixed.
- Final gate, after the fix round: green, 683 s, 508 passed,
  1 ignored.
- Live (`tools/live.sh`, Metal, Apple M2): green, 316 s. x35 printed
  its golden: the adapter and the device have `MultiSubpass`, and
  `maxSubpasses>=2`. The previous row is 258 s (P36).

## Review

A fresh Opus review found 0 CRITICAL, 1 MAJOR, and 5 MINOR. Fix
round 2 closed each code finding.

| Id | Finding | Resolution |
| --- | --- | --- |
| M1 | Only tracking stated that the gate needs a yawgpu library with `tiled`. | `README.md` and `docs/windowed-program.md` give the build command. `tools/gate.sh --require-backend` stops with one line if the library has no tiled symbol. |
| m2 | b40 could not show a lost capabilities write. | The record starts at `0xFFFFFFFF`. |
| m3 | The new generator rejections had no red. | Six tests in `crates/webgpu-gen/tests/cases/tiled_discovery_red.rs`. |
| m4 | The alias exposes the substrate class name. | Accepted as a deviation row. `language-request.md` records an unsent request. |
| m5 | The unit test left its temp directory on failure. | A guard value removes it. |
| m6 | A SAFETY comment said "the adapter is live". | "the caller guarantees a live adapter". |
