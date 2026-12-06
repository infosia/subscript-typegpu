# P36 — more than one color target

Contract: `specs/blocks/render.md` RN23. Plan:
`specs/subscript-typegpu-project-plan.md` P36–P39.

## Source

A request of 2026-12-06 from a downstream renderer (pins
subscript-typegpu `6be24da`), item 7: a G-buffer subpass returns two
colors or more.

## Decisions

- subscript at `b7d6e788` rejects a default type argument
  (`F = Vec4f`, S100). Each call site that writes its type arguments
  adds the fragment result type.
- Outputs of a standard pipeline take locations 0 to n−1 in field
  order. The pinned `GPUTextureFormat` has no value 0, so a target
  list cannot skip a location. The global slot location of a subpass
  pipeline is P39.

## Red

b39 ran with `lib/typegpu.ts` before rule 2. The checker rejected it
with S100: the declaration expects a fragment that returns `Vec4f`
and receives `() => Colors` (recorded by the coding agent).

## Green

- b39 under dev and ship through the harness binary: equal to the
  golden on both tiers. b39 prints structure (RN13), and x34 reads
  the pixels.
- Each other `.expected` and `.wgsl` golden is byte-identical to
  `6be24da`.
- First gate (`tools/gate.sh --require-backend`, the release yawgpu
  library with `metal,tiled`, Noop): green, 769 s, 499 passed,
  1 ignored. The library is new in this phase, so the run rebuilt
  more than a normal run.
- Final gate, after the fix round: green, 772 s, 501 passed,
  1 ignored.
- Live (`tools/live.sh`, Metal, the same library): green, 258 s. The
  lane finds x34 by file name and compares both targets with the host
  rasterizer.

## Review

A fresh Opus review found 0 CRITICAL, 3 MAJOR, and 8 MINOR. Fix
round 2 and spec edits closed each finding.

| Id | Finding | Resolution |
| --- | --- | --- |
| M1 | Four RN23 diagnostics had no red fixture. An inferred `frag(): f32` reached the generator. | Rule 7 lists ten diagnostics. Each has a red fixture and a test case. |
| M2 | The b39 golden recorded the zero readback of Noop. | b39 prints structure (RN13). x34 reads the pixels. |
| M3 | RN8 and RN16 said that a non-`Vec4f` result fails the checker. | RN8 Rev 1 and RN16 Rev 2 point to RN23. |
| m1 | RN1, RN10, RN12, `ui.md`, and `window.md` showed the old forms. | Each names the RN23 addition. |
| m2 | Rule 7 wording, rule 4 scope, rule 2 left open, and "as today". | Rewritten. |
| m3 | A spec `blend` with a non-empty `targets` was dropped with no diagnostic. | A diagnostic (rule 4, rule 7). |
| m4 | The RN21 oracle check saw only the spec `blend`. | It also sees `ColorTargetSpec.blend`, with a regression fixture. |
| m5 | Two returns could declare the same `_g_colors` local. | One numbered local for each return, with a test. |
| m6 | The collision test checked too little. | It asserts the output struct, the single evaluation, and the vertex schema case. |
| m7 | The internal "no target format" error has no test. | Open. It is an internal invariant. |
| m8 | `docs/from-typegpu.md` lost the multisample limit. | Restored. |
