# P55 — more `Math` members

Rules: `kernel.md` K11 Rev 2. Pins: subscript `48ec01ea`, yawgpu
`3cea057` (`metal,tiled`).

## Decisions

- `Math.round` stays a diagnostic (K11 Rev 2 rule 2). A half rounds
  in different directions on the host and on the GPU.
- `Math.exp2` is not possible. The subscript HIR `MathFn` at
  `48ec01ea` has no `Exp2`, because JavaScript has no `Math.exp2`.
  `Math.pow(2, x as f64) as f32` is the existing form.
- The acceptance needs no live run. The change adds table rows and a
  diagnostic, and naga validates the golden.

## Red

Before the change, `k11-math-member-cast.ts` gave the K12 diagnostic:

```text
error[S100]: K12: cast is not among f32, i32, and u32 (author)
 --> k11-math-member-cast.ts:8:20
```

After the change, it gives:

```text
error[S100]: K11: `Math.log10` has no WGSL form (author)
 --> k11-math-member-cast.ts:8:20
```

`k17-math-member.ts` now also checks the message
`` `Math.random` has no WGSL form ``.

## Gate

`tools/gate.sh --require-backend` with yawgpu `3cea057`: green,
547 passed, 0 failed, 1 ignored, 917 s.

## Review

A no-context Opus review found no CRITICAL and no MAJOR. It traced the
cast check change for `Math.floor(x as f64) as i32`, `Math.max` with
several and zero arguments, `Math.fround`, a nested cast, and the
non-finite and enum checks, and found no change for an accepted
program.

- MINOR, fixed: `Math.sign(-0)` differs from WGSL `sign(-0.0)`. K11
  Rev 2 rule 1 now states it.
- MINOR, fixed: the claim on `Math.round(2.5)` carries *(docs)*.
- MINOR, fixed: `every_k10_and_k11_mapping_reaches_the_emitter` and
  `tables_pin_the_decided_surface` did not list the 13 new members.
  Round 2 added them and pins `Round` and `Log10` as `None`. Both
  tests pass. The change is test-only, so the gate did not run again.
