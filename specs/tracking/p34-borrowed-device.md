# P34 — a borrowed `GPUDevice`

Contract: `specs/blocks/api-layer.md` J17. Plan:
`specs/subscript-typegpu-project-plan.md` P34.

## Source

A request of 2026-12-06 from a downstream renderer (pins
subscript-typegpu `9376447`). A `GPUHostOwnedDevice` argument at a
`GPUDevice` parameter gave S005. A `GPUDeviceCreation` field gave
S100. The renderer used `new GPUDevice(instance, handle)` for the
host device and never disposed it, because `dispose()` releases the
device.

## Decisions

- `GPUDevice.borrow` is the form for a host device that a library
  takes. `GPUHostOwnedDevice` stays, so no program changes.
- `GPUDevice.popErrorScope` is `async`, and a synchronous `init` must
  pop its validation scope. Fix round 1 moved the window example to
  `GPUDevice.borrow`, and the example then needed a second,
  host-owned wrapper for the pop. Owner decision 2026-12-06:
  `GPUDevice` gains `popErrorScopeSync` (J17 rule 6), and the example
  uses one borrowed `GPUDevice`. The removal of `GPUHostOwnedDevice`
  is a separate decision. The survey is below.

## Survey: the removal of `GPUHostOwnedDevice`

Counts are lines that name `GPUHostOwnedDevice` or `GPUDeviceCreation`
at this phase.

- Generator and API layer: `crates/webgpu-gen/src/api.rs` (5),
  `policy.toml` (2), `lib/webgpu.ts` (36, generated).
- Library: `lib/typegpu.ts` (7) and `lib/typegpu-ui.ts` (2) take
  `D extends GPUDeviceCreation`. `crates/typegpu-gen/src/emit.rs` (4)
  emits the same bound in each bind group factory. With one device
  class, the bound can become `GPUDevice`, or the interface can stay.
- Examples: 29 windowed examples call `GPUHostOwnedDevice.create` and
  its synchronous `popErrorScope`. Each moves to `GPUDevice.borrow`
  and `popErrorScopeSync`. Only `tools/example.sh` on a device runs
  them.
- Tests: `crates/harness/tests/runtime/mod.rs` (4) and its fixture,
  `crates/webgpu-gen/tests/cases/api_host_ownership_red.rs` (8),
  `crates/typegpu-gen/tests/ergonomics/mod.rs` (9).
- Document: `docs/windowed-program.md` (5).
- Specs: `api-layer.md` J14 text and J17, `window.md` (3),
  `ergonomics.md` (3), `pipeline.md`, `ui.md`.
- Downstream: the requester uses `new GPUDevice` and not
  `GPUHostOwnedDevice`. A removal breaks each other program that
  names the class.

## Red

b38 ran under the dev harness binary with `lib/webgpu.ts` at
`9376447`. The checker rejected it:
`error[S018]: class GPUDevice has no static member borrow` at
`b38-borrowed-device.ts:46:43`. Exit status 1.

A second red removes the borrowed test from `GPUDevice.dispose()` in a
scratch copy of `lib/webgpu.ts`, so a borrowed `dispose()` releases the
device. b38 under dev ended with exit status 133 and printed nothing.
b38 under ship ended with `SIGSEGV`. Both tiers are green with the
generated method.

## Green

- b38 under dev and ship through the harness binary: equal to the
  golden on both tiers.
- Each other `.expected` and `.wgsl` golden is byte-identical to
  `9376447`.
- `docs::`: green. The document quotes b38 for `GPUDevice.borrow`.
- The claim that the host calls `init` synchronously (source read,
  not run): subscript
  `b7d6e788` `compiler/src/check/host_entries.rs` rejects an `async`
  host entry with parameters (`async host entries cannot have
  parameters`). `crates/window/src/main.rs` calls `init` and then
  drains pending work.
- Gate before rule 6 (`tools/gate.sh --require-backend`, yawgpu Noop):
  green, 635 s, 499 passed, 1 ignored.
- Gate with rule 6, the final source: green, 638 s, 499 passed,
  1 ignored. b38 gained two lines in the same test.
- Window (`tools/window.sh examples/window-triangle/main.ts --frames 30`, Metal, run by the owner): `window:frames=30`, exit status 0.

## Review

A fresh Opus review found 0 CRITICAL, 0 MAJOR, and 7 MINOR.

| Id | Finding | Resolution |
| --- | --- | --- |
| m1 | b38 did not show that a borrowed `dispose()` keeps the device. | The second red above. |
| m2 | The generator test does not assert the `borrow` body. | Round 3 asserts it. |
| m3 | `api.rs` keys the borrowed `destroy` text on `host_owned`. | Round 3 keys it on the class that has `borrow`. |
| m4 | STE in the b38 comment and the document. | Round 3 rewrote both. |
| m5 | The `init` claim came from a source read. | Marked above. |
| m6 | One long line in the J17 Tests paragraph. | Open, cosmetic. |
| m7 | The `GPUDevice` policy row no longer names `GPUDeviceCreation`. | Open. The interface row states it. |

A second fresh Opus review of the rule 6 change found 0 CRITICAL,
1 MAJOR, and 5 MINOR.

| Id | Finding | Resolution |
| --- | --- | --- |
| M1 | `window.md` W2 said that the script wraps the device with `GPUHostOwnedDevice.create`. | W2 Rev 10 states the borrowed form. |
| m2 | PI14 named only `popErrorScope`. | PI14 Rev 2 counts `popErrorScopeSync` and states that the test examines only `main`. |
| m3 | No red fixture for the `popErrorScopeSync` arm of the PI14 test. | Open. |
| m4 | No test asserts that `GPUHostOwnedDevice` gets no `borrow` and no `popErrorScopeSync`. | Open. |
| m5 | The document quotes a b38 line whose names it does not define. | Open. |
| m6 | `popErrorScopeSync` pumps with no limit. | J17 rule 6 states it. |

The fixes above are spec text only. No source changed after the
final gate.
