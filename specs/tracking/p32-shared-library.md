# P32 — a library directory that two entry directories share

## The request (2026-12-05, base revision `c07ec0e`)

A downstream renderer has `lib/probe-material.ts` and the entries
`fixtures/x.ts` and `app/main.ts`. Under LB5 Rev 2, the registered
modules had keys in the entry's directory. `lib/` reached them only
through `../fixtures/typegpu`, and the entry `app/main.ts` then
failed: "imported module `../fixtures/typegpu-types` is not among the
program's files". subscript declined a bare specifier for a
registered module (`language-request.md`). LB5 Rev 3 lets the caller
name the module directory.

A first Rev 3 keyed the registered modules at the root of LB5 rule 2.
The request, revised the same day, rejected it, because that root
moves with the imports of the program. We cancelled the Codex round on
that form before its checks. The next round replaced its loader
change.

## Evidence

Red, against the `HEAD` loader, with the harness binary in the dev
tier:

- `fixtures/x.ts` and `app/main.ts` with the complete fixture: the
  loader read the fixture file `typegpu.ts` as an application module.
  "error[S100]: type mismatch: the initializer expects `u32`, got
  `string`" at `typegpu.ts:1:28`.
- The same entries and library in a copy with no `typegpu.ts`:
  "error[S100]: imported module `../typegpu` is not among the
  program's files" at `lib/unlit.ts:1:134`.
- The headless tests: E0425 for `program_files_in` and each other
  function of rule 3a.
- `--modules`: each of the three binaries printed its usage line.

Green: `tools/gate.sh --require-backend` green, 545 s, 494 passed,
1 ignored (live). The previous row is 536 s / 480 (P31). The 14 new
tests are the LB5 Rev 3 tests and the direct tests of rule 3a. No
committed generated file and no golden moved, so each program gives
its golden with no module directory named.

A first gate on the same code was red on hygiene only: the LB5 text
held two parent segments in one path. The spec now spells them in
words. The hygiene scan also reads untracked files, so the gate ran
with the downstream request file moved out of the tree.

Live: `tools/live.sh` (Metal) green, 226 s. It runs `fixtures/x.ts`
and `app/main.ts` of the shared-library fixture with the module
directory under dev and ship. Each read back 16 pixels of the quad.
The previous row is 208 s (P31).

## Phase review

A review with no context: 0 CRITICAL, 2 MAJOR, 6 MINOR.

| Finding | Result |
|---|---|
| MAJOR: `load_program_with_exports_in`, `run_dev_with_coverage_in`, and `entry_directory` had no direct test, and rule 3a did not list them | Fixed. Rule 3a lists them, and each has a direct test. |
| MAJOR: the predicted red in LB5 did not match the fixture | Fixed. The measured red is in LB5 Rev 3 tests item 7 and above. |
| No test asserted the entry key | Fixed. |
| The mirror branch of `registered_library` had no direct test | Fixed. |
| Two ship builds of `app/bare.ts` | Fixed. One remains. |
| Doc comments: `-ing` clauses, "program root", `mirror_prefix` | Fixed. |
| STE in LB5, the plan, and this file | Fixed. |
| A module directory outside the entry's tree | Fixed. LB5 rule 3 states the key form. No test covers it. |
