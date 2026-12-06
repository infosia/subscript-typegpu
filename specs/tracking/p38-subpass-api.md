# P38 — the subpass API

Contract: `specs/blocks/facade.md` L17 and `specs/blocks/api-layer.md`
J20. Plan: `specs/subscript-typegpu-project-plan.md` P36–P39.

## Source

A request of 2026-12-06 from a downstream renderer (pins
subscript-typegpu `6be24da`), items 3 to 5.

## The bind group of an input attachment group

The request states that a program sets no bind group for a group
that holds only input attachments. yawgpu `80e3c63`
`specs/blocks/55-tiled-rendering.md` lists that form as deferred: "a
client currently sets an empty bind group for an input-attachment-only
group". yawgpu `80e3c63` skips a group that holds only input
attachments at draw validation (source read by the coding agent), and
a07 and x36 set no bind group for it. x36 passes on Metal (Apple M2)
with no bind group for that group: subpass 1 reads the subpass 0
color through the input attachment and slot 1 reads back
`255,0,255,255`. The request form works at yawgpu `80e3c63`.

## Red

a07 ran under the dev harness binary with `lib/webgpu.ts` at
`3ee23cc`. The checker rejected it with
`error[S016]: GPUSubpassPassLayout is not exported by ./webgpu`, exit
status 1. (The same run also reported S100 for the new bind group
layout entry field, because the facade mirror of this phase has one
more field.)

## Green

- a07 under dev and ship: equal to the golden on both tiers.
- `specs/tracking/coverage.md`: 200 exports, 200 reached.
- Each other `.expected` and `.wgsl` golden is byte-identical to
  `3ee23cc`.
- First gate: red, 1055 s, 324 passed, 1 failed, 1 ignored.
  `suite_structure::every_suite_module_is_reached_by_its_program`
  found no importer with the number of the shared module `m38`. The
  module is now `programs/m07-subpass-api.ts`.
- Final gate (`tools/gate.sh --require-backend`, after the fix round):
  green, 774 s, 508 passed, 1 ignored.
- Live (`tools/live.sh`, Metal, Apple M2): green, 284 s, x36 included.
  The previous row is 316 s (P37).

## Review

A fresh Opus review found 0 CRITICAL, 0 MAJOR, and 8 MINOR.

| Id | Finding | Resolution |
| --- | --- | --- |
| m1 | A null `passLayout` reached yawgpu, which panics. | The export returns a null handle. |
| m2 | J20 rule 7 has no API-layer test. | Recorded in J20 Tests. The L17 unit test covers the facade half. |
| m3 | L17 rule 4 null receiver with a table has no test. | Accepted. Scripts reach no null receiver (J16). |
| m4 | a07 printed message text on a validation failure. | a07 and x36 follow PI14 and cite it. |
| m5 | The shared module header had a free form. | The `m*` header form. |
| m6 | Subpass 1 has no depth state in a pass with depth. | Not a defect here. x36 passes on Metal. |
| m7 | Tracking was incomplete. | This file. |
| m8 | A J20 Tests sentence had 31 words. | Split. |
