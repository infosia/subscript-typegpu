# P51 — a fragment `discard`

Rules: `kernel.md` K38, K39. Pins: subscript `48ec01ea`, yawgpu
`3cea057` (`metal,tiled`).

## Decisions

- The host body of `discard()` traps (K38 rule 5). A no-op host body
  lets a host fragment body continue after the call and return a
  color that the GPU never writes.
- The stage check is per pipeline module (K38 rule 3). A helper that
  only fragment kernels reach can call `discard()`.
- A use of `discard()` as a value is the subscript checker's S100
  diagnostic (K38 rule 2). Round 1 renamed it to K38 through a second
  check of the program with a changed library signature, and through
  a comparison of the return keyword position. Both were removed: they
  depend on checker message text and on statement positions.

## Red

A draft `b49-fragment-discard.ts` against the P50 library failed the
typegpu-gen test suite (231 passed, 2 failed, 107.02 s):

```text
error[S016]: `discard` is not exported by `./typegpu`
 --> b49-fragment-discard.ts:6:32
```

After the implementation, each rejection gave its diagnostic:

- `k38-vertex-discard.ts`: ``K38: vertex entry `vertex` reaches
  `discard()` `` at 13:3.
- `k38-compute-helper-discard.ts`: ``K38: compute entry `compute`
  reaches `discard()` `` at 8:3, the call in the helper.
- `k38-vertex-helper-discard.ts`: ``K38: vertex entry `vertex`
  reaches `discard()` `` at 13:3, the call in the helper.
- `k38-for-step-discard.ts`: ``K38: `discard()` is legal only as a
  statement in a body`` at 15:48.
- The trap fixture `discard-on-host.ts`: `K38 discard requires a GPU
  fragment invocation`.

Runs for K38 rules 2 and 3, the generator CLI on scratch sources:

- `const x = discard();` in a fragment kernel: the checker gives
  ``S100: a `void` expression is only allowed as an expression
  statement`` at 13:13.
- `return discard();` in a `void` helper: the generator exits 0 and
  the helper body is `discard;` then `return;`.
- A WGSL shell with `discard;` that a vertex entry calls: the
  generator exits 0. `naga` 29.0.1 with the golden-test flags gives
  `Entry point vertex at Vertex is invalid` and `Uses operations
  forbidden at this stage`.

## Gate

Run 1, `tools/gate.sh --require-backend` with yawgpu `3cea057`
(`target-metal-tiled`), with the review fixes: green, 887 s, 542
passed, 1 ignored. The review fixes after live run 1 do not change
any x45 source or golden.

## Live

`tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=metal` on the
reference machine:

- Run 1: green, 513.81 s, 1 passed. x45 passes on the dev and the
  ship tier: the left half holds the clear color and the depth 1, and
  the right half holds the drawn color and the depth 0.25.

The Vulkan run is the owner's.

## Review

A no-context Opus review gave no CRITICAL finding. Fixes:

- MAJOR: the generator K38 diagnostic for a `discard()` outside a
  statement had no spec text and no red fixture. It fires for a `for`
  header. K38 rule 2 names it, and `k38-for-step-discard.ts` holds it.
- MINOR: no fixture for a helper that both the vertex and the fragment
  kernel call. Added `k38-vertex-helper-discard.ts`.
- MINOR: K38 rule 6 claimed an untested case for a program's own
  `discard` function. Cut to the reserved-name sentence.
- MINOR: K38 rules 2 and 4 stated other systems' behaviour with no
  run. The S100 and `return discard();` runs are recorded below. The
  WGSL demote sentence is marked *(docs)*.
- MINOR: K38 rule 3 did not cover WGSL shells. Added, with a run.
- MINOR: the docs bullet sat among the barriers. Moved to the render
  pipeline section.
- MINOR: the `# Errors` docs of `emit` and `emit_render` did not name
  K38. Added.
- MINOR: the header revision line was over the wrap width. Rewrapped.
