# P46 — a binding as a helper argument

Rule: `kernel.md` K37. Pins: subscript `48ec01ea`.

## Red

`subscript-typegpu-harness dev programs/b45-binding-helper.ts`
against the P45 generator exited 1 in 1.47 s at the parameter of the
generic helper `readFirst<T>`:

```text
error[S100]: K5: reference class `Storage<u32>` is not a kernel value type (author)
```

Each K37 rejection has a fixture in
`crates/typegpu-gen/tests/fixtures/reject`: `k37-local-argument`,
`k37-non-layout-argument`, `k37-local-initializer`,
`k37-return-binding`, `k37-mut-storage`, `k37-value-method`, and
`k37-local-function`. `k34-binding-default` covers a default value.
`k37-storage-write` asserts the checker diagnostic `S100: cannot
write through a readonly index signature`. The rejection test passed
with 176 fixtures (167 before).

## Specialized names

| Golden | Specialized helpers | Bindings in index order |
| --- | --- | --- |
| `b45-binding-helper.portable.wgsl` | `lightSum_lights_lightCount` | group 0: `source`, `lights`, `lightCount` |
| `b45-binding-helper.tiled.wgsl` | `lightSum_lights_lightCount` | group 0: `source`, `lights`, `lightCount` |
| `b45-binding-helper.words.wgsl` | `readFirst_u32_words`, `firstOr_words` | group 0: `words`, `result` |
| `b45-binding-helper.samples.wgsl` | `readFirst_u32_samples_0`, `readFirst_u32_samples_1`, `firstOr_samples_0`, `firstOr_samples_1` | group 0: `samples_0`, `result`. group 1: `samples_1` |

The binding indices equal the order of the layout class fields.
`programs/` holds 87 top-level WGSL goldens with x41. Five modules
with an input attachment (b41 copy, b45 tiled, x37 copy, x38 sum, x41
tiled) are compared byte for byte only. naga validates the other 82.

## Metal

A direct run on Apple M2 with yawgpu `3cea057` built with
`metal,tiled` and `SUBSCRIPT_TYPEGPU_BACKEND=metal` printed the x41
golden (`equal=true`, `PASS`) on dev and ship. A run with the tiled
loop bound one less than the portable bound printed `equal=false` and
`FAIL byte=0 tiled=64 portable=159` on each tier.

## Gate

Run 1: `tools/gate.sh --require-backend` red, 765 s, 2 failed. x41
had one scope for each creation call, and PI14 requires one scope
around all of them. b45 printed no `host:` line for its two
host-runnable compute pipelines.

Run 2, after the fixes: green, 787 s, 531 passed, 1 ignored (live).
The backend library is yawgpu `3cea057` built with `metal,tiled`. The
previous row is 774 s (P45). b45 prints `host:words=42` and
`host:samples=10` on dev and ship. The host run calls the helpers
with the wrapper objects (K37 rule 7).

## Live

`tools/live.sh` on Metal green, 452 s, 1 passed. The live test runs
x41 with the other `x` programs.

## Phase review

A no-context Opus review found no CRITICAL finding.

| Severity | Finding | Resolution |
| --- | --- | --- |
| MAJOR | The two K14 paths for a specialized name have no fixture, and rule 5 named the K14 Rev 9 message | `k14-specialized-binding-sets` and `k14-specialized-name-taken`. Rule 5 states a K14 diagnostic that names the specialized helper. |
| MINOR | Changes outside K37: render helpers now pass the K7 statement check, helper signatures are checked before entry bodies, each pipeline kind rejects the invocation class of the other kinds with K2, and the compute K2 message names an invocation class | Accepted. Each change rejects earlier or more, and every golden is unchanged. |
| MINOR | K37 rule 7 has no host-lane test | b45 runs both compute pipelines on the host lane. |
| MINOR | The naga counts in this file did not match the tree | Corrected |
