# P33 — a disposed wrapper never reaches the backend

Contract: `specs/blocks/api-layer.md` J16 and
`specs/blocks/facade-generator.md` A7. Plan:
`specs/subscript-typegpu-project-plan.md` P33.

## Source

A defect report of 2026-12-05 from a downstream renderer (pins
subscript-typegpu `d5af1dc`). A disposed `GPUBuffer` passed to
`GPURenderPassEncoder.setVertexBuffer` ended the dev-tier process with
`SIGABRT` on yawgpu Noop. `GPUBuffer.dispose()` released the handle
and kept it, and the facade forwarded it.

## Decisions

- The guard is in the API layer. Two wrappers can hold one handle, so
  a facade record of released handles is not correct.
- The error form is a no-op with a usage error that
  `gpu.nextUsageError()` returns. The API layer throws nothing.
- A second `dispose()` records nothing.

## Red

The reproducer of the report ran under the dev harness binary on
yawgpu Noop, with `lib/webgpu.ts` and
`lib/wire-enum-aliases.generated.d.ts` at `d5af1dc` and the facade of
this phase. The process ended with exit status 139 (`SIGSEGV`) and
printed nothing. With the J16 API layer, the same program printed
`disposed`, `set`, and `ended` and exited with status 0.
b37 uses the `disposed` accessor, so b37 does not type-check against
the API layer without J16. The red is the reproducer.

## Green

- b37 under dev and ship through the harness binary: 997 bytes, equal
  to the golden on both tiers.
- `differential::`: 3 tests over 44 programs, green, 202.6 s. Each
  other golden is byte-identical to `d5af1dc`.
- `specs/tracking/coverage.md`: 179 exports, 179 reached. The 21 A7
  exports are new.
- First gate: red, 625 s, 318 passed, 2 failed. `FACADE_EXPORT_COUNT`
  was 158, and b37 had no PI14 validation scope. Both fixed.
- Gate (`tools/gate.sh --require-backend`, yawgpu Noop): green, 632 s,
  498 passed, 1 ignored.
- Live (`tools/live.sh`, Metal): green, 252 s.

## Cost of the guard

The dev harness ran 250,000 calls of `draw(3)` per batch in a render
pass with a valid pipeline on yawgpu Noop. The timer covered only the
loop. Nine pairs alternated the order of the old and the new body,
after one warm-up pair. The median paired difference was +1 ms per
batch, about 4 ns for each draw. The differences were 0 ms to 3 ms.
The timer resolution was 1 ms.

## Review

A fresh Opus review of the cumulative diff found 0 CRITICAL, 4 MAJOR,
and 7 MINOR. Fix round 2 closed each finding.

| Id | Finding | Resolution |
| --- | --- | --- |
| M1 | The enum aliases of `GPUBufferMapState` and `GPUQueryType` gained `"undefined"`, which let `createQuerySet` send wire value 0. | Reverted. J16 rule 5: an enum returns its first IDL member. |
| M2 | The mini snapshot test patched its expectations in memory. | The committed `.expected` files are regenerated, and the helper is deleted. |
| M3 | The A7 mirror checks and the guard emitter had no direct test. | Two red fixtures and one guard emitter test. |
| M4 | The plan asked for a b37 red, and the record gave a reproducer red. | J16 Tests and the plan exit name the reproducer red. |
| m1 | The A7 Tests text said that b37 reaches the null receiver check. | A7 Tests names the two red fixtures. |
| m2 | `writeBuffer` returned `false`, and rule 5 said "the null receiver value". | Rule 5 lists each result type, `writeBuffer` included. |
| m3 | Rule 7 stated webgpu.h behaviour with no evidence. | Marked *(docs)*. Use after `gpu.dispose()` is outside the rule. |
| m4 | The usage error queue had no bound. | 64 errors, and a new error replaces the oldest. b37 shows it. |
| m5 | "Per process" was not verified. | Rule 4: one queue for each instance of the API layer module. |
| m6 | `render_value` emitted a wrong check for `X[] \| null`. | Null test before the element checks, covered by the emitter test. |
| m7 | The `GPUHostOwnedDevice.dispose()` doc comment was lost. | Restored. |
