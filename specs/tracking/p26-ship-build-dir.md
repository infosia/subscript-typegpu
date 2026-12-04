# P26 — the ship build directory

## The request (2026-12-04, revision `e7db44c`)

A downstream project runs its fixtures through
`subscript-typegpu-harness` as a git dependency. `run_ship` failed
with `create ship target: Operation not permitted (os error 1)` in
`lock_ship_build`, because the downstream sandbox denies writes to the
Cargo git checkout. The dev tier passed. `testing.md` T26 is the
contract.

At `e7db44c`, four sites in `crates/harness/src/lib.rs` name
`repository_root().join("target/ship-build")`: `lock_ship_build`,
`retain_link_archive`, `build_staticlib`, and `facade_link_inputs`. A
unit test names the path too. The nested cargo commands pass
`--offline` and not `--locked`. Two `OnceLock` caches hold the
runtime archive and the facade link inputs.

## Evidence

Red, at `e7db44c`, before the implementation: the T26 tests did not
compile (exit 101, zero tests). `select_ship_build_dir` and the
caller-directory entry were undefined (E0425).

Rev 0 of T26 had `run_ship_in(program, build_dir)`. `subscript-codegen`
reads the runtime archive from `SUBSCRIPT_RUNTIME_STATICLIB` and writes
its C build below the temporary directory of the process. To pass
these inputs without a change to the process environment, the Rev 0
implementation built a second harness binary per directory and ran it
as a child: 1.2 GiB for one directory, a new `serde_json` dependency,
and a child process for every `run_ship` call. Rev 1 keeps only the
environment variable. The function form needs a codegen entry that
takes the two inputs as values. That is a subscript change, and no
change request is open.

Green:

- `tools/gate.sh --require-backend` green, 491 s, 470 passed,
  1 ignored (live). The previous row is 518 s (the re-pin to
  `b714788d`). The two new tests are the only change in the count.
- On a clean `target/ship-build-caller`, the T26 integration test
  passed in 20 s and made `link-archives.lock`, `link-archives/`,
  and `release/` (239 MB). The gate runs this build in a directory
  with its own lock, so it can run beside the builds into
  `target/ship-build`.
- `Cargo.lock` and `crates/harness/Cargo.toml` equal `e7db44c`.

The request's criteria 1 and 2 (a read-only checkout, no new file
in it) are verified downstream, not by this gate (T26).

## Phase review (2026-12-04)

A no-context reviewer read the change. Result: no CRITICAL, 1 MAJOR,
6 MINOR.

| Finding | Disposition |
| --- | --- |
| MAJOR 1: T26 gave a reason for the live root, not for a read-only copy, and did not say that criteria 1 and 2 stay unverified here. | Fixed in T26: the compile-time root, and the downstream run as the evidence. |
| MINOR 1: T26 named the window host, which never reaches the ship directory. | Fixed in T26. |
| MINOR 2: no test builds two directories in one process (rule 3). | Accepted: T26 records that the map keyed by the selected path carries the rule. |
| MINOR 3: the integration test can pass on files of an earlier run. | Fixed in this record: one run on a clean directory. |
| MINOR 4: the second build directory adds build time and memory. | Recorded above: 20 s and 239 MB cold. |
| MINOR 5: two STE defects in T26. | Fixed. |
| MINOR 6: two public doc comments did not name the variable. | Fixed. |

# P27 — the runtime archive of `run_ship`

## The request (2026-12-04, revision `5c40dab`)

A downstream runner removed its call of `ensure_runtime_staticlib`,
because the function is `#[doc(hidden)]`. `run_ship` still passed.
Codegen built `target/debug/libsubscript_runtime.a` (57,873,400 bytes)
in the downstream repository, through its fallback (subscript
`codegen/src/ship.rs`, `runtime_build_command`, at `b714788d`): a
debug build without `--locked`, in the subscript checkout, against
the subscript lockfile. That lockfile records `displaydoc 0.2.6`,
`litemap 0.8.2`, `potential_utf 0.1.5`, and `num-integer 0.1.46`.
The subscript-typegpu lockfile at `5c40dab` records none of them, so
a clean registry cache fails the offline fallback. `RunConfig` at
`b714788d` has no field for the runtime archive. `testing.md` T27 is
the contract.

## Evidence

Red, at `5c40dab` with only the T27 unit test added:
`cargo test -p subscript-typegpu-harness --offline --lib
tests::ship_requires_runtime_staticlib -- --exact` exited 101 in
2.23 s, zero tests. The first error was E0425, "cannot find function
`check_runtime_staticlib` in this scope".

Green: `tools/gate.sh --require-backend` green, 488 s, 471 passed,
1 ignored (live). The previous row is 491 s (P26). The new unit test
is the only change in the count.

The first Codex run of this phase read a stale `HANDOFF.md` (the P26
text). It was stopped. A later run started from the P27 text and
found the P27 code already in the tree. No run records which run
wrote it. The code meets T27, and the diff holds no P26 change.

## Phase review (2026-12-04)

A no-context reviewer read the change. Result: no CRITICAL, 1 MAJOR,
4 MINOR.

| Finding | Disposition |
| --- | --- |
| MAJOR 1: this record had no red and no gate citation. | Fixed in this record. |
| MINOR 1: the plan said the downstream project cannot call the function. It is `pub`. The downstream contract forbids `#[doc(hidden)]` items. | Fixed in the plan. |
| MINOR 2: T27 said the existing test covers rule 1. It covers the build only. | Fixed in T27: the review checks the visibility and the doc comment. |
| MINOR 3: two doc comments said "before the first call". `run_ship` checks the variable on every call. | Fixed: "before each call". |
| MINOR 4: a passive sentence in T27 with a known agent. | Fixed. |
