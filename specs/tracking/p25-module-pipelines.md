# P25 — pipelines in application modules

## The request (2026-12-04, revision `a5d61ed`)

A feature request asks that an application module declare a render
pipeline and import its own generated support module. LB5 placed a
pipeline declaration in an application module out of scope.
`library.md` LB6 is the contract.

A survey of the generator at `a5d61ed` found these facts:

- `pipeline::discover` and `render::discover` read `module.globals`
  of the whole program. No rule limits a declaration to the entry.
- One support module exists per program, keyed by
  `support_module_key(entry)`. The loader skips that one key.
- `emit::support_module` imports `./typegpu` and `./webgpu`. These
  paths are correct only in the entry's directory.
- The golden name, the WGSL spans, and the host simulation use the
  declaration name only. Two declarations with one name collide.

## Evidence

Red, at `a5d61ed`, before the implementation:

| Command | Exit | First diagnostic |
| --- | ---: | --- |
| `cargo test -p subscript-typegpu-gen --offline module_pipelines::` | 101 | All four tests failed. One test read a decoy `a/mod.typegpu.ts` file from the disk (S100, a type mismatch at `a/mod.ts:2:35`). Three tests gave S100 for the unresolved import of `./a/unlit.typegpu` in `main.ts`. |
| `subscript-typegpu-harness dev programs/b35-module-pipelines.ts` | 1 | S100: "imported module `./unlit.typegpu` is not among the program's files" in the material module. |

The first fixture layout placed the materials at `m35/unlit.ts` and
`m35/highlight.ts`. The text check of `tools/hygiene.sh` for two `..`
segments in a row forced that layout. The check rejected a specifier that stays inside
`programs/`, so T25 replaced it, and the materials moved to
`m35/framework/unlit.ts` and `m35/app/unlit.ts`. A T25 fixture
failed against the old scan (exit 101).

Green:

- No existing output golden and no existing WGSL golden moved. The
  entry support text and every pipeline WGSL of the 72 existing
  programs are byte-identical to `a5d61ed`.
- `b35-module-pipelines`: byte-identical on both tiers. Goldens
  `programs/m35/framework/unlit.surface.wgsl` (18 lines) and
  `programs/m35/app/unlit.surface.wgsl` (24 lines), validated by
  `naga` in `wgsl_goldens`.
- `tools/gate.sh --require-backend` green, 741 s, 468 passed,
  1 ignored (live). The previous row is 727 s (the re-pin to
  `0f0c1e58`).
- `tools/live.sh` on Metal: 1 passed, 230 s. `x32` compares one
  interior pixel of each material.

## Phase review (2026-12-04)

A no-context reviewer read the change and ran probes. Result: no
CRITICAL, 2 MAJOR, 7 MINOR.

| Finding | Disposition |
| --- | --- |
| MAJOR 1: this record had no red and no gate citation. | Fixed in this record. |
| MAJOR 2: T25 ran `python3` in `tools/hygiene.sh`, an 80-line tokenizer that the rule did not need. | Fixed: T25 rewritten. `hygiene.sh` exempts a relative import line, and `suite_structure` resolves specifiers with the subscript parser and resolver. |
| MINOR 1: a new program-wide check rejected two kernel functions with one name in two modules, for example `vertexMain` in two materials. | Fixed: LB6 rule 6. K14 applies only when one WGSL module reaches both. Red, then green, with `naga` on both modules. |
| MINOR 2: a module golden holds the entry's K30 declarations. | Fixed: LB6 rule 9 states the condition. |
| MINOR 3: the harness ran the generator for programs with no support import. | Fixed: LB6 rule 5. Red: PI8 on a fixture with no support import. |
| MINOR 4: SC1 and SC3 moved to the import site. | Fixed: the class or field position stays, and a note gives the import site and the key. Red recorded. The note is in the message body, because the compiler's structured note takes static text only. |
| MINOR 5: `program_support` and `Generated::support_files` had no direct test. | Fixed: a generator test. |
| MINOR 6: host simulation by (module key, name) had no test. | Fixed: a harness fixture simulates a compute pipeline of an application module and prints `42`. |
| MINOR 7: spec style. | Fixed in LB6 rules 3 and 7 and the P25 kill text. |

The reviewer found these areas clean: the poison keys, the grouping
by key, the relative library paths of a nested support module, the
CLI paths, the recursive golden walk with its orphan check, and
residue.
