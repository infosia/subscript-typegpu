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
