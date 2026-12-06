# P35 — one device class

Contract: `specs/blocks/api-layer.md` J18. Plan:
`specs/subscript-typegpu-project-plan.md` P35. The survey of the
removal is in `specs/tracking/p34-borrowed-device.md`.

## Source

Owner decision 2026-12-06, after P34 added `GPUDevice.borrow` and
`popErrorScopeSync`.

## Red

`runtime::removed_device_imports_are_rejected` ran with
`lib/webgpu.ts` at `682315b` (P34). The fixture that imports
`GPUHostOwnedDevice` loaded with no error, and the test failed at
`removed device import must fail`: 0 passed, 1 failed. With the J18
API layer, both fixtures fail the checker with `S016`.

The generator CLI (`subscript-typegpu-gen gen <fixture> --lib lib`)
accepted each fixture with the P34 `lib/webgpu.ts` (exit status 0),
and rejected each with the J18 API layer:
``error[S016]: `GPUHostOwnedDevice` is not exported by `./webgpu` ``
and the same for `GPUDeviceCreation`. The generator test
`ergonomics::removed_device_imports_are_rejected` failed with the P34
API layer: 0 passed, 1 failed.

## Green

- The generated `GPUDevice` class body is byte-identical to P34.
- Each tracked `.expected` (49) and `.wgsl` (71) golden is
  byte-identical to `682315b`.
- 26 examples moved to `GPUDevice.borrow`. `window::` compiled the
  32 examples through the host loader.
- The policy override count fell from 103 to 102. A stale
  `GPUDeviceCreation.@interface` row is an unknown-row error.
- Gate before the fix round (`tools/gate.sh --require-backend`,
  yawgpu Noop): green, 656 s, 497 passed, 1 ignored. The count fell by
  two: tests whose only subject was the removed class are deleted, and
  the rejection tests are added.
- Final gate, after the fix round: green, 635 s, 497 passed,
  1 ignored.
- Window (`tools/window.sh … --frames 30`, Metal, run by the owner):
  `examples/window-triangle` and `examples/ui-demo` each printed
  `window:frames=30` with exit status 0.

## Review

A fresh Opus review found 0 CRITICAL, 0 MAJOR, and 9 MINOR. Fix
round 2 and spec edits closed each finding.

| Id | Finding | Resolution |
| --- | --- | --- |
| m1 | Four example comments said that the host-owned device pumps the event loop. | Rewritten for `popErrorScopeSync` on an owned or a borrowed device. |
| m2 | `examples/ui-demo` named its borrowed wrapper `ownedDevice`. | Renamed `borrowedDevice`. |
| m3 | Test and fixture names said "removed" and "stale". | Renamed `unknown_device_imports_are_rejected`, `unknown-device-*.ts`, `device_creation_policy_row_is_unknown`. |
| m4 | The `ui.md` note used UI15 Rev 8, which exists. | UI15 Rev 11. |
| m5 | The revision logs of four spec files missed the new revisions. | Added. |
| m6 | The red covered one fixture and not the generator test. | The red above covers both fixtures and the generator test. |
| m7 | The policy pattern `host-owned-wrapper` named a class that does not exist. | Renamed `borrowed-device`. |
| m8 | `GPUDevice.queueValue` was public, so a script could replace the cached queue. | Private. `queue` stays the read accessor. A direct read is `S100`. |
| m9 | J17 rule 5 stated that `GPUHostOwnedDevice` stays. | Rule 5 is marked superseded by J18. |
