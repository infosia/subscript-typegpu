# P39 — the typed subpass layer

Contract: `specs/blocks/render.md` RN24 to RN26. Plan:
`specs/subscript-typegpu-project-plan.md` P36–P39.

## Source

A request of 2026-12-06 from a downstream renderer, items 4, 6, and
7, and acceptance criteria 1 and 2.

## Decisions

- RN26 rule 2 fallback. A trial with `pass: GPURenderPassEncoder |
  GPUSubpassRenderPassEncoder` on `bind` and `setIndexBuffer` gave
  `error[S011]: unions are limited to Ref | null` twice (subscript
  `b7d6e788`). The forms are `bindSubpass` and
  `setIndexBufferSubpass`.
- `@input_attachment_index` restarts at 0 in each layout class. yawgpu
  `80e3c63` on Metal maps an input attachment by its group and
  binding, so the index has no effect there. A pipeline with input
  attachments in two groups is not run on Vulkan.
- `location + i` has no range diagnostic. The backend rejects a
  location past its limit in the PI14 scope.
- The gate library. Another tool rebuilt the sibling yawgpu library
  with no tiled symbols during P39 (2026-12-06 22:21). The P39 runs use
  a build of yawgpu `80e3c63` from `git archive` with the features
  `metal` and `tiled` and with Tint from the vendored Dawn tree
  (`YAWGPU_DAWN_DIR`). A yawgpu build with no Dawn tree has no Tint,
  and the backend then rejects each WGSL module with "yawgpu-tint was
  built without Tint".

## Red

b41 ran under the dev harness binary with `lib/typegpu.ts` at
`30f8c52`. The checker rejected it with six diagnostics, four
distinct:

```text
error[S016]: `InputAttachment` is not exported by `./typegpu`
error[S005]: nominal types are not interchangeable: the argument expects `GPURenderPassEncoder`, got `GPUSubpassRenderPassEncoder`
error[S016]: `createSubpassRenderPipeline` is not exported by `./typegpu`
error[S004]: descriptor class `RenderPipelineSpec` has no declared property `location`
```

(Recorded by the coding agent.)

## Green

- b41 under dev and ship: equal to the golden on both tiers.
- Each other `.expected` and `.wgsl` golden is byte-identical to
  `30f8c52`.
- Gate (`tools/gate.sh --require-backend`, before the fix round):
  green, 905 s, 510 passed, 1 ignored.
- Final gate, after the fix round: green, 730 s, 511 passed,
  1 ignored.
- Live after the fix round: green, 300 s, x37 and x38 included.
- Live (`tools/live.sh`, Metal, Apple M2): green, 346 s. x37 compares
  the 1,024 output bytes of the subpass path with an ordinary depth
  pass and a `textureLoad` pass (criterion 1). x38 compares two
  transient inputs with a host calculation (criterion 2). The previous
  row is 284 s (P38).

## Review

A fresh Opus review found 0 CRITICAL, 1 MAJOR, and 7 MINOR.

| Id | Finding | Resolution |
| --- | --- | --- |
| M1 | Red, Green, Review, and the RN26 rule 2 diagnostic were not recorded. | This file. |
| m1 | An input-only layout got an empty resources class and bind group factory. | The generator emits neither. |
| m2 | `@input_attachment_index` restarts per layout class. | Recorded under Decisions. The guide states the field order rule. |
| m3 | `location + i` has no range check. | Recorded under Decisions. |
| m4 | `setIndexBufferSubpass` had no trap fixture. | Added. |
| m5 | PI14 and a doc comment did not name the new helper and trap. | PI14 and the doc comments name them. |
| m6 | The guide had `-ing` forms. | Rewritten. |
| m7 | x38 expected bytes are hand constants. | Accepted. The comparison is independent of the GPU. |
