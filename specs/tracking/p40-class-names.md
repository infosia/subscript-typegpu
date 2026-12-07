# P40 — one class name in two modules

Contract: `specs/blocks/library.md` LB5 rule 7a. Plan:
`specs/subscript-typegpu-project-plan.md` P40.

## Source

A request of 2026-12-07 from a downstream renderer (pins
subscript-typegpu `bf75e20` and subscript `b7d6e788`). Two value
classes `Scene` and two value classes `Varyings` in two modules gave
`K14: two program classes share the source name` under dev, and a
downstream game reports the same under ship.

## Decisions

- The entry takes part in rule 7a, because an application declares
  its own classes there.
- Two classes with one name in one module are the checker's S017
  (`duplicate top-level name`). A first implementation parsed the
  source with a direct `oxc_*` dependency to report K14 for that case.
  It was removed: the generator depends on `subscript-compiler` only,
  and a second parser pin drifts from the subscript pin.
- Rule 7 for a free function keeps the entry outside. The P19 record
  (`p19-module-paths.md`) has the K14 red for an entry helper and a
  module helper but no reason. P40 does not change rule 7.

## Red

b42 ran under the dev harness binary before rule 7a. The generator
rejected it at `m42/other.ts:12:14`, exit status 1:

```text
error[S100]: K14: two program classes share the source name `Point` (author)
```

(Recorded by the coding agent.)

## Green

- b42 under dev and ship: equal to the golden on both tiers. The
  three support modules give `Point_STRIDE` 8, 16, and 32.
- Each other `.expected` and `.wgsl` golden is byte-identical to
  `bf75e20`.
- First gate: red, 1030 s, 331 passed, 1 failed, 1 ignored.
  `c_layout::schema_and_header_layouts_match_the_engine_for_every_b_program`
  looked up the subscript layout by the WGSL name
  `Point_m42_class_names`. The test now pairs each schema with its
  class by module key and source name.
- Final gate (`tools/gate.sh --require-backend`, after the fix
  rounds): green, 1150 s, 517 passed, 1 ignored. The previous row is
  730 s (P39). The suite grew by b42 and its layout checks.
- Live (`tools/live.sh`, Metal, Apple M2): green, 354 s, x39 included.
  x39 compares each pixel of two viewports with the host rasterizer.

## Review

A fresh Opus review found 0 CRITICAL, 1 MAJOR, and 7 MINOR.

| Id | Finding | Resolution |
| --- | --- | --- |
| M1 | K14 rejected a host-only class that shares a name with any registered class, for example `Sampler`. Code that compiled at `bf75e20` failed. | Rule 7a items 1, 7, and 8 limit K14 to GPU classes. A test compiles host classes `Sampler` and `Vec4f`. |
| m1 | A method of two shared-name classes in one WGSL module gives the rule 7 K14 without keys. | Accepted. It is rule 7 behaviour. |
| m2 | A generic helper with both shared-name classes collides the same way. | Accepted, as m1. |
| m3 | The ambiguous schema import had no red. | `k14-class-ambiguous.ts`. The message names both keys. |
| m4 | RN7, RN23, and a vertex schema message showed the WGSL alias. | They show the source name (rule 7a item 5). |
| m5 | Two doc comments were missing or inaccurate. | Fixed. |
| m6 | `k14-class-same-module.ts` expects S017. | Renamed `s017-class-same-module.ts`. |
| m7 | Long sentences in rule 7a and `language-request.md`. | Split. |
