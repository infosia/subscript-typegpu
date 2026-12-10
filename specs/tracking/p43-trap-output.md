# P43 — the stdout of a failed run

Rule: `testing.md` T31. Pins: subscript `48ec01ea`.

## Red

Red 1: `cargo test --offline -p subscript-typegpu-harness --test main
trap_output --no-run` against the P42 harness exited 101:

```text
error[E0432]: unresolved imports `subscript_typegpu_harness::run_dev_capture_in`, `subscript_typegpu_harness::run_ship_capture_in`, `subscript_typegpu_harness::RunFailure`
```

Red 2: with `stdout` forced empty on both tiers, the `trap_output`
tests exited 101 at the `bounds.ts` fixture:

```text
assertion `left == right` failed: dev bounds.ts stdout
  left: []
 right: [98, 101, 102, 111, 114, 101, 10]
assertion `left == right` failed: ship bounds.ts stdout
  left: []
 right: [98, 101, 102, 111, 114, 101, 10]
```

After the revert, the `trap_output` tests pass (2 passed, 27.6 s,
focused run).

## Gate

`tools/gate.sh --require-backend` green, 888 s, 524 passed, 1
ignored (live). The backend library is yawgpu `3cea057` built with
`metal,tiled` in its own target directory. The previous row is 768 s
(P42).

## Phase review

A no-context Opus review found no CRITICAL and no MAJOR finding.

| Severity | Finding | Resolution |
| --- | --- | --- |
| MINOR | Dev tier drops stdout for an error that is not a trap | `run_session` takes the output for each error (T31 rule 3) |
| MINOR | A renamed test makes the `--exact` child run zero tests | Accepted: the `library`, `api`, and `backend` modules share the form |
| MINOR | No test covers the ship `AbnormalTermination` stdout | Accepted: the request does not require it |
| MINOR | The `RunFailure` doc has an `-ing` verb | Rewritten |
| MINOR | T31 rule 3 says "an abnormal end" for both tiers | Rule 3 rewritten |
