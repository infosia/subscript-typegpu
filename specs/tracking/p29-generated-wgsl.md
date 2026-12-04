# P29 — the generated WGSL files

## The request (2026-12-05, revision `03b4a92`)

A downstream project commits the generated `<module>.<pipeline>.wgsl`
files of its programs and gates them. The only source of the text was
the `subscript-typegpu-gen` binary. The consumer built it with the
manifest inside the Cargo git checkout. That build resolves the root
lock, which T28 showed fails offline after a consumer fetch. It also
builds the compiler a second time: the consumer warm gate went from
20 s to 32 s. `testing.md` T29 is the contract.

## Evidence

Red, with a stub `generated_wgsl` that returns an error:
`cargo test -p subscript-typegpu-harness --offline --test main
generated_wgsl::` exited 101 in 4.20 s. Both tests failed. The first
failure: the rejection test received the stub error, not the rendered
diagnostic.

Green:

- `tools/regen.sh` after the move of the generation steps into
  `generate_files`: no generated file changed.
- `tools/gate.sh --require-backend` green, 511 s, 476 passed,
  1 ignored (live). The previous row is 488 s / 474 (P28). The two
  harness T29 tests are the change in the count. The golden test adds
  the time: it generates and checks every pipeline program again.
- After the gate, the review fixes added one test in
  `subscript-typegpu-gen` and changed comments only.
  `cargo test -p subscript-typegpu-gen --offline --test main cli::`
  5 passed, `generated_wgsl::` 2 passed, clippy and hygiene clean.

The first contract named a rejection fixture of `programs/`. The
rejection fixtures live in `crates/typegpu-gen/tests/fixtures/reject/`.
T29 now names that directory.

The gate cannot run with an empty `CARGO_HOME`. The downstream project
checks the request's criterion 3.

## Phase review (2026-12-05)

A no-context reviewer read the change. Result: no CRITICAL, 1 MAJOR,
7 MINOR.

| Finding | Disposition |
| --- | --- |
| MAJOR 1: the documentation did not state the base of the returned paths. The request's example joins them onto the program directory, which is wrong when the module root moves up. | Fixed: T29 rule 1 and the documentation comments name the module root of LB5 rule 2. |
| MINOR 1: the golden test assumes the module root is `programs/`. | Accepted: a moved root fails the test, it does not pass it. |
| MINOR 2: the golden test had no guard against zero compared files. | Fixed: the test asserts a count above 0. |
| MINOR 3: `generate_files` had no direct test, and `support` had no test. | Fixed: a test in `subscript-typegpu-gen` (T29 "Tests"). |
| MINOR 4: the new golden test repeats work and adds gate time. | Accepted and recorded above. |
| MINOR 5, 6: STE defects in the documentation comments. | Fixed: the comments were rewritten. |
| MINOR 7: T29 rule 4 pointed to a function that does not state its stack need. | Fixed: rule 4 names the 8 MiB stack. |
