# P31 — `writeBuffer` takes optional parameters

## The change (2026-12-05, base revision `85dea43`)

subscript §406, at the pin `525f516d`, accepts `name?: T` for a value
type `T`, with the presence test `name == undefined`. J15 Rev 1
replaces the sentinel default `size: u64 = WRITE_BUFFER_WHOLE_SIZE`
with `dataOffset?: u64, size?: u64`. A passed `size` of the largest
`u64` now goes to A6 unchanged. A6 returns 2 for it, because
`dataOffset + size` overflows.

## Evidence

Red, before the change: b36 with the two new calls and the new golden,
against the Rev 0 method. The harness differential test exited 101.
Both tiers printed `maxSize=true` where the golden has
`maxSize=false` (dev and ship, byte 168).

Green: `tools/gate.sh --require-backend` green, 533 s, 480 passed,
1 ignored (live). The previous row is 527 s / 480 (the re-pin). The
count does not change, because b36 already runs in the differential
suite. The gate compiles `dataOffset?: u64` under dev and ship, and
the regeneration golden holds `lib/webgpu.ts` byte-identical to the
generator output. The regeneration golden is the test of J15 rule 1.

Live: `tools/live.sh` (Metal) green, 208 s, with x33. The previous row is 236 s (P30).

The first form tested presence with `===` and `!==`. The project rule
for script source is `==` and `!=`, and §406 rule 3 accepts both. The
fix changes the four comparisons. `tools/gate.sh --require-backend`
green after the fix, 536 s, 480 passed, 1 ignored (live). The live
run above precedes the fix. The fix changes no call and no byte that
reaches the facade.

A b36-only differential test from the implementation round was
removed before the gate. The suite test runs b36 already.

## Phase review

A review with no context: 0 CRITICAL, 0 MAJOR, 5 MINOR.

| Finding | Result |
|---|---|
| J15 Rev 1 header: "its named constant leave" | Fixed. |
| This file: the cited revision is the base, not the change | Fixed. |
| This file: one sentence with two topics | Fixed. |
| J15 rule 3: `size` with no `dataOffset` has no test | Fixed. J15 states that a call cannot write it, because §406 rejects an `undefined` argument. |
| J15 rule 1 has no direct generator test | Accepted. The regeneration golden is the test. |
