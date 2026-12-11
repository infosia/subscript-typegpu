# P45 — a borrowed adapter

Rule: `api-layer.md` J22. Pins: subscript `48ec01ea`.

## Red

Red 1: `subscript-typegpu-harness dev programs/b44-borrowed-adapter.ts`
against the P44 API layer failed the checker in 2.42 s:

```text
error[S018]: class `GPUAdapter` has no static member `borrow`
 --> b44-borrowed-adapter.ts:30:31
```

Red 2: a hand edit of `lib/webgpu.ts` made `GPUAdapter.dispose()`
release the adapter for a borrowed wrapper too. b44 then printed
nothing on each tier, and `tools/regen.sh` restored the file.

| Tier | Result | Wall time |
| --- | --- | ---: |
| dev | SIGSEGV, shell status 139 | 5.13 s |
| ship | The linked C program received SIGSEGV. The harness exited with status 1. | 3.20 s |

## Metal

A direct run on Apple M2 with yawgpu `3cea057` built with
`metal,tiled` and `SUBSCRIPT_TYPEGPU_BACKEND=metal` printed the b44
golden on dev (6 s) and ship (3 s). x40 printed `PASS` in the same
environment, so the backend was Metal.

## Gate

Run 1: `tools/gate.sh --require-backend` green, 774 s, 528 passed,
1 ignored (live). The backend library is yawgpu `3cea057` built with
`metal,tiled`. The previous row is 778 s (P44). b44 is a suite
program, so the test count does not change.

The review fixes change generator tests and doc comments only.
`cargo test -p subscript-typegpu-webgpu-gen` passed 184 tests (175
integration), and `fmt`, `clippy`, and `tools/hygiene.sh` passed.

## Phase review

A no-context Opus review found no CRITICAL and no MAJOR finding.

| Severity | Finding | Resolution |
| --- | --- | --- |
| MINOR | The `GPUAdapter.@constructor` row has no generator red case | Three cases in `api_host_ownership_red.rs` |
| MINOR | J22 Tests states that the output holds booleans only, and line 4 is a usage error | Rewritten |
| MINOR | A J22 sentence has 30 words | Divided |
| MINOR | Two blank lines before J22 | Removed |
| MINOR | `-ing` verb form in a doc comment of `api.rs` | Rewritten |
| MINOR | The doc comment of `validate_borrowed_constructor_policy` lost its contract | Restored |
| MINOR | Without the tiled extension, the tiled comparison of b44 compares two `null` values | Accepted. The gate library has the tiled extension. |
| MINOR | The adapter policy row has no sentence about the JavaScript constructor | Accepted. The row states that `borrow` has no IDL counterpart, as J22 rule 4 requires. |
