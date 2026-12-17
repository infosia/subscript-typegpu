# Block: testing (T-rules)

P0 contract. Rev 0, 2026-08-22. Rev 1 (T1: application modules),
2026-11-23. Rev 2 (T1: module directories), 2026-11-23. Rev 3 (T14
Rev 1 and T24: the lockfile audit), 2026-11-29. Rev 4 (T1: module
goldens, T25: resolved import specifiers), 2026-12-04. Rev 5 (T26: the
ship build directory), 2026-12-04. Rev 6 (T27: the runtime archive of
`run_ship`), 2026-12-04. Rev 7 (T28: the archive workspace), 2026-12-04. Rev 8 (T29: the generated WGSL
files), 2026-12-05. Rev 9 (T30: ship sources and link inputs for an
embedding app), 2026-12-09. Rev 10 (T31: the stdout of a failed run),
2026-12-10. Rev 11 (T32: a ship session), 2026-12-12. Rev 12 (T33: enabled
standard modules and a file provider), 2026-12-18. CLAUDE.md "Build time" and "Core
principles" govern this block.

## Programs

- **T1 — Naming.** API-layer gate programs are
  `programs/a<nn>-<slug>.ts`. TypeGPU gate programs are
  `programs/b<nn>-<slug>.ts`. Each has a golden
  `programs/<stem>.expected`. Live programs are
  `programs/x<nn>-<slug>.ts` with no golden. Ids are stable and never
  renumbered. Rev 1, 2026-11-23: an application module that a
  program imports (`library.md` LB5) is `programs/m<nn>-<slug>.ts`,
  where `<nn>` is the id of the importing program. It is not a
  program, has no golden, and no suite runs it as an entry. Its
  header follows T3 with `module:` in place of `program:`. A program
  with the id `<nn>` imports it. Rev 2, 2026-11-23: the modules of
  program `<nn>` can also sit below the directory `programs/m<nn>/`.
  Each file there carries the same header, and a program with the id
  `<nn>` reaches each file through its imports. Rev 3, 2026-12-04: a
  module below `programs/m<nn>/` that declares a pipeline has its
  WGSL golden beside it, `programs/m<nn>/<path>.<name>.wgsl`
  (`library.md` LB6 rule 9). `tools/hygiene.sh` accepts the path, and
  `wgsl_goldens` rejects such a golden that no declaration produces.
- **T2 — Determinism.** Programs never print backend-reported
  values. A printed value is a generated constant read by name, a
  host-computed result, or a plain marker. A value read back from a
  buffer is printable only after a host comparison proved it equal
  to the host's own value (BF6): the print then shows the host
  value.
- **T3 — Header.** Each program opens with four comment lines:
  `// program:`, `// purpose:`, `// exercises:`, `// questions:`.
- **T4 — Live output.** A live program prints one progress line per
  stage that changes observable state, then one final `PASS` or
  `FAIL <fact>` line. The host computes the expected result.

## Gates

- **T5 — Differential.** Every `a` and `b` program runs on both
  tiers, dev JIT and ship C AOT, on the backend that
  `SUBSCRIPT_TYPEGPU_BACKEND_LIB` names, in its Noop mode. Both raw
  byte outputs must equal the golden exactly. Each tier runs in a
  child process of the test, because the dev runner forks and the
  ship runner sets environment variables. A program file is one that
  matches `[ab][0-9][0-9]-[a-z0-9-]+.ts`. A set variable that names a
  missing file is a failure, not a pending.
- **T6 — Regeneration.** Every committed generated file has a byte-
  identity test: run the generator binary against a scratch copy of
  the repository root, compare each output to the committed file.
  The test runs the same binary `tools/regen.sh` runs, never a
  re-implementation of it. For the TypeGPU generator's `.wgsl`
  goldens the harness compares the library API's text, and one test
  proves the binary's text equal to the library's for every
  program, with the same library file order in both. The failure
  message names `tools/regen.sh`.
- **T7 — Demonstrated red.** A guard or policy rule counts only
  after a recorded red run against a fixture that violates it.
- **T8 — The symbol table matches the exports.** A harness test
  builds the list of `#[no_mangle]` exports the facade links and
  compares it with `native_symbols.generated.rs`. A name in one and
  not the other fails with the name.
- **T9 — One integration executable per crate.** `crates/*/tests/main.rs`
  is the only integration-test file of a crate. A new test is a
  `mod`. A hygiene check counts `tests/*.rs` files and fails above
  one. A library crate builds at most one unit-test executable. A
  binary builds none (`test = false`).
- **T10 — Loud pending.** If a prerequisite is absent (the backend
  library, libclang, a TypeGPU checkout), the tests that need it
  print one `pending: <what> — <fix>` line in total and pass. Tests
  that do not need the prerequisite still run. The gate runs
  `cargo test` with `-- --nocapture` so the line reaches the log,
  and prints the pending lines at the end.
- **T11 — No features, no build scripts.** A hygiene check fails on
  any `[features]` table or `build.rs` under `crates/` or in the
  root manifest. Submodules and `target/` are outside the check.

## Build time

- **T12 — The five measurements.** `tools/gate.sh --measure --yes`
  records, on the reference machine with `CARGO_BUILD_JOBS=4`, in
  this order. (1) The cold build: `cargo clean`, an assertion that
  `target/` is empty, then `cargo build --workspace --tests` plus the
  ship-tier release build of the facade and the subscript runtime
  into `target/ship-build`, timed together. (2) The warm no-op
  (`cargo test --workspace --no-run`). Then one untimed full gate.
  (3) The full gate after a one-line change in
  `crates/typegpu-gen/src/lib.rs` (P0: in
  `crates/webgpu-gen/src/lib.rs`). Then the line is removed and one
  untimed full gate runs. (4) The full gate after a one-line change
  in a program. (5) The test-executable count, which is an error when
  it cannot be read. The numbers go to `specs/tracking/build-time.md`
  with the date, the commit, and the command. A measurement row names
  the tree it measured: the commit, or "the tree committed as
  `<commit>`" when the run preceded the commit.
- **T13 — A budget is a gate.** Plan §7 holds the budgets. A phase
  close quotes the five numbers. A number above budget is a red
  finding of the phase review.

## Lanes

- **T14 — The gate.** `tools/gate.sh` runs, in order: `cargo fmt
  --all -- --check`, `cargo clippy --workspace --offline -- -D
  warnings`, `cargo test --workspace --offline -- --nocapture`,
  `tools/hygiene.sh`. Rev 1, 2026-11-29: the `audit` step of T24
  runs last, after `tools/hygiene.sh`. Every cargo command carries
  `--offline` in the same position, after the subcommand. It
  sets `CARGO_BUILD_JOBS=4` unless the environment sets it. It fails
  on the first failure and prints the pending lines at the end. The
  final line is `gate: green` when no test pended and
  `gate: green, pending <n>` otherwise. `tools/gate.sh
  --require-backend` fails when any pending line appears. A slice or
  phase close cites a `--require-backend` run and quotes the
  differential test's wall time. An unknown argument is an error, not
  a silent default.
- **T15 — Live is not the gate.** `tools/live.sh` runs `x` programs
  on a real adapter. It requires `SUBSCRIPT_TYPEGPU_BACKEND` in the
  L13 set (`metal`, `vulkan`, `gles`) or `default` (no backend
  request, for a library that ignores the yawgpu extension) and
  `SUBSCRIPT_TYPEGPU_BACKEND_LIB`, and on macOS with `metal` it
  refuses a library that does not link `Metal.framework`
  (`otool -L`). It runs one `#[ignore]` harness
  test, `live::every_x_program_passes_on_a_real_adapter`, with
  `--ignored --exact --nocapture`. That test runs each `x` program
  on the dev tier through `ReloadSession` in the test's own process
  (never the forking JIT runner: Objective-C refuses to initialize
  in a forked child) and on the ship tier through the harness
  binary, and asserts that the last output line is `PASS`. Results
  go to `specs/tracking/` with the date and the commit. Phase exits
  need them. Test runs do not. The planner runs the script outside
  the sandbox (T16).
- **T16 — No sandboxed device runs.** Rev 1, 2026-08-22. Device
  programs run outside any process sandbox. The planner runs
  `tools/live.sh` itself with the sandbox disabled for that one
  command. A zero-adapter result from inside a sandbox is not
  evidence of anything. The coding agent never runs the live lane.

## Toolchain

- **T17 — Pin.** `rust-toolchain.toml` pins channel `1.95.0` with
  `rustfmt` and `clippy`. The tree is rustfmt-canonical under that
  pin.

- **T18 — Program loops run on one bounded worker pool.** Rev 0,
  2026-08-24. Every harness module that iterates the program set
  (the differential suite, the determinism pass, the C layout
  probes, the coverage run, the simulate pairing) runs its
  per-program work on one shared bounded pool. The bound is 4 on
  the reference machine (Apple M2, 16 GB: parallel ship-tier C
  compiles and JIT sessions are memory-bound like builds). Failures
  collect and report sorted by program name, so the output is
  deterministic under any schedule. The suite lock and the
  one-executable rule stay. The owner's standing decision: the
  iteration loop's speed is a design input, and a change that
  serializes a program loop again is a regression.

## Program conventions

- **T19 — A pixel oracle's color literals are gated.** Rev 0,
  2026-08-25. One harness test reads the checked HIR of every `x`
  program and applies RN14 and RN21 to the color literals. The
  test follows the PI14 scope test in shape.

  A pixel-oracle program is an `x` program that calls
  `copyTextureToBuffer`, or that names one of `rgba8unorm`,
  `rgba8unorm-srgb`, `bgra8unorm`, and `bgra8unorm-srgb`. A texture
  format can reach the program through a generated constant, so the
  format alone is not a reliable selector. A color literal is a
  `Vec3f` or a `Vec4f` constructor call in such a program where
  every argument is a number literal. A call with a variable
  argument carries a position or a computed value, so the test
  skips it.

  The test computes the product in `f32`: `product = (value as f32)
  * 255.0f32`. Two predicates apply.

  RN14 covers every color literal. The distance from the fractional
  part of `product` to 0.5 must be 0.01 or more.

  RN21 covers every color literal in a program whose
  `RenderPipelineSpec` sets `blend`. The distance from `product` to
  the nearest integer must be 0.01 or less.

  A margin is safer than an equality test. `0.5` gives the product
  127.5 and `0.9` gives 229.5. Both products are exact in `f32`, so
  an equality test catches both measured defects. An implementation
  computes the product in its own pipeline, so a product near a
  half-integer can round either way there. The margin 0.01 covers
  that case. It is about 600 times the `f32` step at 255, which is
  1.5e-5. Every color literal in the tree keeps a margin of 0.25 or
  more today, so the margin costs nothing.

  The test holds one allow list for a literal that it rejects for a
  legitimate reason. Each entry names the program, the literal, and
  the reason. The list is empty today.

  Red fixtures: `x20-live-strip` with the fragment color `0.5`
  fails RN14. `x22-live-blend` with the blue source `0.9` fails
  RN21.

- **T20 — The authored spelling is gated.** Rev 0, 2026-08-25. One
  harness test checks every program under `programs/` and every
  example under `examples/`. The test walks the checked HIR. A call
  to `get` or `set` on a receiver of type `Storage`, `MutStorage`,
  or `WorkgroupArray` fails the test and names EG11. The message
  gives the file, the line, and the index form to write instead.

  The two methods stay public, so the test scopes itself to the two
  program trees. `crates/harness/tests/runtime/mod.rs` is their
  direct test and keeps its calls. `docs/*.md` and `README.md` need
  no scan, because T12's quote test already binds every quoted line
  to a program line.

  Red fixture: one program line restored to `set(0, v)` fails the
  test and names EG11.

- **T21 — Both binding spellings emit one WGSL.** Rev 0,
  2026-08-25. One generator test emits two kernels. The first reads
  and writes a `Storage`, a `MutStorage`, and a `WorkgroupArray`
  through `get` and `set`. The second does the same through the
  index form. The two sources agree in every other name, so the two
  WGSL modules must be equal, byte for byte.

  EG11 rests on this equality, and T20 removes the method form from
  every program, so this test is the only cover for the emitter's
  method arms.

- **T22 — Library code has no panic site.** Rev 0, 2026-09-06. Core
  principle 6 in the gate: every library crate root
  (`crates/typegpu-gen`, `crates/harness`, `crates/webgpu-gen`,
  `crates/facade`) denies `clippy::unwrap_used`,
  `clippy::expect_used`, `clippy::panic`, `clippy::unreachable`,
  `clippy::todo`, `clippy::unimplemented`, and
  `clippy::indexing_slicing`, and `cargo clippy --workspace -- -D
  warnings` is the gate. A `#[cfg(test)]` module allows them. A
  binary (`main.rs`) and an integration test are not library code.
  An internal invariant that fails returns an error: in the
  generators a `Diagnostic` whose message starts with `internal:` and
  names the site, in the harness a `ProgramLoadError` or a `String`
  error, and a `#[no_mangle]` or `extern "C"` function that cannot
  return an error clamps or ignores the value and never unwinds. An
  `internal:` diagnostic needs no fixture, because no program reaches
  it, and the diagnostics test exempts that prefix. Generated
  library files carry the lints through their generator. Arithmetic
  overflow is outside this rule.

- **T23 — Every public item carries a documentation comment.** Rev 0,
  2026-09-07. Every library crate root (`crates/typegpu-gen`,
  `crates/harness`, `crates/webgpu-gen`, `crates/facade`) denies
  `missing_docs`, and `cargo clippy --workspace -- -D warnings` is the
  gate. A generated module carries its comments through its
  generator, so the generator emits a `///` line for every public item
  it writes. A comment states what the item does or returns, the
  meaning of its inputs, and the error it returns, in one to three
  sentences, and never repeats the signature in words. Private items
  carry a comment when the name does not say everything. The
  subscript-facing modules under `lib/` follow the same rule without a
  compiler gate, and the phase review checks them.
- **T24 — The gate audits the lockfile.** Rev 0, 2026-11-29 (owner
  decision). The rule follows subscript's gate
  (<https://github.com/infosia/subscript>,
  `specs/blocks/compiler/s361-the-full-gate-audits-the-lockfile.md`).
  Measured at `fe1540e` with `cargo audit` 0.23.0: the command of
  rule 1 reads 324 crate dependencies in 0.1 wall seconds and makes
  no network call.
  1. **The step.** `run_gate` runs `cargo audit --offline --no-fetch
     --no-yanked --db "$ADVISORY_DB"` after `tools/hygiene.sh`. The
     `cargo` function of the script moves `--offline` before the
     subcommand (T14).
  2. **`ADVISORY_DB` comes from the environment.** The default is
     `${CARGO_HOME:-$HOME/.cargo}/advisory-db`, which is the default
     of `cargo audit`. The script reads the `git` program from `GIT`,
     with the default `git`.
  3. **A vulnerability is a failure.** The step fails when the
     command exits non-zero. That includes a missing `cargo-audit`
     and a missing database. The step is never a pending line (T10).
  4. **An informational advisory is not a failure.** `cargo audit`
     prints `unmaintained`, `unsound`, and `notice` advisories as
     warnings and exits 0.
  5. **The database has an age limit of 90 days.** The script reads
     the commit time with `"$GIT" -C "$ADVISORY_DB" log -1
     --format=%ct` and the hash with `--format=%H`. The age is the
     number of whole days from the commit time to the start of the
     step. If the age is more than 90, the step fails. If the script
     cannot read the commit time or the hash, the step fails. A
     commit time that is not a decimal number is unreadable.
  6. **The gate does not fetch.** The owner runs `cargo audit fetch`
     on each gate host.
  7. **The step prints the database.** Before the command, the step
     prints `advisory-db: <path> commit <hash> age-days <n>`. If the
     database is unreadable, the line is
     `advisory-db: <path> unreadable`. If the age is above the
     limit, the step also prints
     `gate-audit-stale: the advisory database is <n> days old; the limit is 90`.
  8. **The command runs in each case of rule 5.** A stale database
     still gives its list of vulnerabilities. The step fails after
     the command when rule 5 fails.
  9. **A red step ends the gate.** The gate prints no `gate:` line
     after a failed `audit` step, and it exits non-zero.
  10. **An accepted advisory needs an owner decision.** No
      `.cargo/audit.toml` exists and the command carries no
      `--ignore`. If an advisory has no fix, the owner decides, and
      the tracking note records the advisory id and the reason.
  11. **Tests.** The harness module `gate` copies `tools/gate.sh`
      into a temporary directory, as the hygiene test of
      `suite_structure` does. A `cargo` stub (through `CARGO`), a
      `git` stub (through `GIT`), and a stub `tools/hygiene.sh`
      replace the real programs. Each case sets `ADVISORY_DB` to a
      directory that the case makes. (a) A commit time one day before
      the run: exit 0, the `advisory-db:` line with `age-days 1`, the
      exact command of rule 1 in the stub's argument log after the
      hygiene stub ran, and `gate: green` as the last line. (b) An
      `audit` stub that prints one vulnerability line and exits 1:
      the gate exits non-zero, the output holds the line, and no
      `gate:` line follows. (c) A commit time 91 days before the run:
      the gate exits non-zero, and the output holds the
      `gate-audit-stale:` line with `91` and the output of the
      `audit` stub. (d) A `git` stub that exits 1 for `log`: the gate
      exits non-zero and prints `advisory-db: <path> unreadable`.
  12. **Hosts.** Each gate host needs `cargo-audit` and a fetched
      database. The README names the two commands.
- **T25 — Import specifiers in programs are resolved.** Rev 0,
  2026-12-04. Two parts implement the rule.
  1. `tools/hygiene.sh` rejects two `..` path segments in a row in
     every committed file, with one exception. In a `.ts` file below
     `programs/`, a line that holds only a static import declaration
     with a relative specifier is exempt from this text check.
  2. The `suite_structure` test reads every `.ts` file below
     `programs/`. It reads the specifiers with
     `subscript_compiler::parse_import_specifiers` and resolves each
     relative specifier with `resolve_module_specifier`. If a result
     leaves `programs/`, the test fails and names the file and the
     specifier.
  The text check rejected the specifier from
  `programs/m35/framework/unlit.ts` to `programs/typegpu`, although
  that path stays inside `programs/`. Tests: the `suite_structure`
  check accepts a two-level specifier to `typegpu` from
  `programs/m35/a/b.ts`. It rejects a three-level specifier from the
  same file. The hygiene test rejects two `..` segments in a comment.
  The test source builds these strings at run time, so it holds no
  such text. No tool in `tools/` needs an interpreter other than `sh`.
- **T26 — The caller chooses the ship build directory.** Rev 1,
  2026-12-04. Source: a request of 2026-12-04 from a downstream
  project. It uses `subscript-typegpu-harness` as a git dependency,
  and its sandbox denies writes to the Cargo git checkout. The ship
  build directory holds the nested build output, `link-archives.lock`,
  and `link-archives/`.
  1. The harness reads `SUBSCRIPT_TYPEGPU_SHIP_BUILD_DIR`. If the
     variable is set and not empty, its path is the ship build
     directory. A relative path resolves against the current directory
     of the process. If the variable is absent or empty, the directory
     is `target/ship-build` below the repository root, as before this
     rule. `run_ship`, `ensure_runtime_staticlib`, `ship_link_inputs`,
     and the harness CLI use this selection. If the directory does not
     exist, the harness makes it.
  2. One function selects the directory. No other code in the harness
     names `target/ship-build`.
  3. A cached build result belongs to one directory. A run with one
     directory never returns an archive from another directory. The
     code structure carries this rule: each cache is a map keyed by
     the selected path. No test builds two directories in one process.
  4. The nested cargo commands pass `--locked` and `--offline`. They
     run in the repository root and write nothing there. With a
     caller directory, a run adds no file below the repository root.
  5. The dependency closure of the harness does not change.
  `subscript-codegen` reads the runtime archive from
  `SUBSCRIPT_RUNTIME_STATICLIB` and writes its C build below the
  temporary directory of the process. The caller of `run_ship` sets
  `SUBSCRIPT_RUNTIME_STATICLIB`, as the harness CLI does. A public function that
  takes the directory as an argument needs a codegen entry that takes
  these two inputs as values. That is a subscript change, so this
  rule has no such function.
  Tests: a harness test runs the harness CLI as a child process with
  `SUBSCRIPT_TYPEGPU_SHIP_BUILD_DIR=target/ship-build-caller` on a
  program that prints `hello`. It compares the bytes
  `68 65 6c 6c 6f 0a` with the dev tier, and checks that the
  directory holds `link-archives.lock` and `link-archives/`. A unit
  test covers rule 1 through the selection function, with the value
  passed in as an argument, so no test changes the process
  environment.
  The gate does not test a read-only copy of the repository root.
  `repository_root()` comes from `CARGO_MANIFEST_DIR` at compile time,
  so a copy needs a second build of the harness. In the gate, the
  caller directory is below the repository root, so the gate cannot
  show that the root gains no file. Rule 4 rests on `--locked` and
  `--target-dir`. The downstream run closes the request's criteria 1
  and 2: a read-only Cargo git checkout, a caller directory inside
  the downstream repository, and the `hello` bytes on both tiers.
  This repository does not verify them. The nested cargo also takes
  the locks of `CARGO_HOME`. A downstream sandbox must allow them.
  Rev 0 also had `run_ship_in(program, build_dir)`. Its implementation
  built and started a second harness binary per directory (1.2 GiB
  for one directory) to pass the codegen inputs. Rev 1 removes it.
- **T27 — A `run_ship` caller gets the runtime archive from the
  harness.** Rev 0, 2026-12-04. Source: a request of 2026-12-04 from
  the downstream project of T26. `subscript-codegen` links the runtime
  archive that `SUBSCRIPT_RUNTIME_STATICLIB` names. If the variable is
  absent, codegen builds a debug archive itself, without `--locked`,
  against the subscript lockfile, into the `target/debug/` of the
  caller. That build fails offline when the registry cache lacks the
  versions of the subscript lockfile. When it passes, the ship tier
  links a runtime that this gate never tests.
  1. `ensure_runtime_staticlib` is public API. It builds the release
     runtime archive in the T26 directory with `--release`,
     `--offline`, and `--locked`, and returns its path. Its doc comment
     names it as the setup step of `run_ship`: before each `run_ship`
     call, `SUBSCRIPT_RUNTIME_STATICLIB` must name the returned path.
  2. If `SUBSCRIPT_RUNTIME_STATICLIB` is absent or empty, `run_ship`
     returns an error before codegen runs. The error names
     `SUBSCRIPT_RUNTIME_STATICLIB` and `ensure_runtime_staticlib`. So
     the codegen fallback build never runs through the harness.
  3. The harness CLI keeps its setup: it sets the variable from
     `ensure_runtime_staticlib` before `run_ship`.
  `run_ship` does not set the variable itself. A library that changes
  the process environment races with other threads of the caller. A
  `run_ship` that needs no setup needs a codegen entry that takes the
  runtime archive as a value (T26 has the same dependency).
  Tests: a unit test covers rule 2 through a check function that takes
  the variable value as an argument, so no test changes the process
  environment. The existing unit test that calls
  `ensure_runtime_staticlib` covers the build of rule 1. The phase
  review checks its visibility and its doc comment. The differential
  and live tests run the CLI and cover rule 3. The downstream project
  checks the request's criteria 1 and 2. This gate cannot check them,
  because it has no caller outside the workspace.
- **T28 — The ship archives build in their own workspace.** Rev 0,
  2026-12-04. Source: a request of 2026-12-04 from the downstream
  project of T26. `cargo build -p` resolves the whole workspace, so the
  nested builds of T26 needed every package of the root lock, for
  example `toml`, `winit`, and `naga`. A consumer `cargo fetch` covers
  only the harness graph. With an empty `CARGO_HOME`, the nested
  offline build failed: "no matching package named `toml` found".
  1. `crates/ship-archives/` is a committed workspace with one
     package, `subscript-typegpu-ship-archives`. The package has an
     empty library. It depends on `subscript-typegpu-facade` by path
     and on `subscript-runtime` by the git URL and the revision of the
     root `[workspace.dependencies]`.
  2. Its `Cargo.lock` is committed. Every `[[package]]` entry in it,
     other than the workspace package, has the same `name`, `version`,
     `source`, and `checksum` as one entry of the root `Cargo.lock`.
     The `dependencies` list of an entry can differ, because it
     follows the features and the versions of the archive graph. For
     example, `icu_locale_core 2.3.0` lists `serde` in the root lock
     only. The lock holds no other package than the closure of the two
     dependencies and the workspace package itself.
  3. The nested commands of T26 and T27 pass
     `--manifest-path crates/ship-archives/Cargo.toml` with
     `--locked`, `--offline`, `--release`, and the T26 `--target-dir`.
     The archive workspace and the root workspace use the same release
     profile. Today neither declares `[profile.release]`. The archive
     graph enables fewer features than the root graph, so an archive
     can differ from a build of the same package in the root
     workspace. A consumer build has the archive graph.
  5. **The consumer precondition.** Cargo never reads the lock of a
     dependency. A consumer fetch downloads the versions of the
     consumer lock. The nested build needs the versions of the archive
     lock. So the consumer lock must resolve each archive package to
     the version of the archive lock. If a version differs, the nested
     offline build fails with "no matching package". The recovery is
     `cargo update -p <package> --precise <version>` in the consumer,
     or a fetch of `crates/ship-archives/Cargo.lock`.
  4. `tools/regen.sh` makes the archive lock: it copies the root
     `Cargo.lock` into the archive workspace and lets cargo remove the
     packages that the workspace does not use, offline. T6 gates the
     result byte for byte.
  Tests: a harness test reads both lock files with line parsing. It
  checks rule 2, and it checks that the archive lock holds no
  `toml`, `winit`, `naga`, or `subscript-typegpu-webgpu-gen`. A
  harness test checks that the git revision of `subscript-runtime` in
  the archive manifest equals the root revision, and that neither
  manifest declares `[profile.release]`. The test
  `lock_regenerates_byte_for_byte` runs the rule 4 step with
  `cargo tree --offline` in a scratch copy and compares the result with
  the committed lock. The existing ship tests
  cover rule 3. The gate cannot run a build with an empty
  `CARGO_HOME`, because the gate runs offline and has no network. The
  downstream project checks the request's criterion 1.
- **T29 — The harness returns the generated WGSL files.** Rev 0,
  2026-12-05. Source: a request of 2026-12-05 from the downstream
  project of T26. A consumer commits the generated
  `<module>.<pipeline>.wgsl` files and gates them. The only way to get
  the text was the `subscript-typegpu-gen` binary. A consumer built it
  in the Cargo git checkout, which resolves the root lock (the T28
  defect) and builds the compiler a second time.
  1. `subscript-typegpu-gen` has one public library function that
     loads a program against a library directory, generates, runs the
     complete compiler check, and returns the generated files. The
     files are the support modules and one WGSL file per pipeline
     declaration. Each file has the path that the `gen` command writes
     below `-o`, and its text. The path is relative to the module root
     of the program, that is, the root of LB5 rule 2. The root is the
     program directory. If an import key starts with `..`, the root
     moves up (LB5 rule 2). A rejection returns the rendered
     diagnostics as a `String`.
  2. The `gen` command calls this function and writes each file. It
     contains no other generation step. So the command and the
     function give the same paths and the same bytes.
  3. The harness has a public function
     `generated_wgsl(program: &Path) -> Result<Vec<(PathBuf, String)>, String>`.
     It calls the rule 1 function with the `lib` directory of
     `load_program`. It returns the WGSL files only, in the order of
     rule 1. It runs no nested cargo command and no child process.
  4. The harness function needs the 8 MiB compiler stack. A caller
     runs it inside `run_on_compiler_stack`.
  Tests: a harness test calls `generated_wgsl` for every program that
  the WGSL golden test reads. It compares each returned file with the
  committed file at `programs/<path>`, byte for byte, and it checks
  that the returned set equals the set of committed goldens of the
  program. A harness test calls it for a committed fixture of
  `crates/typegpu-gen/tests/fixtures/reject/` and checks that the error
  holds the rendered rule code of the fixture's `expected-rule`
  header. The gate cannot run a build with an empty
  `CARGO_HOME`. The downstream project checks the request's criterion
  3. The T28 rule 5 precondition applies to the harness graph as well.
  A test in `subscript-typegpu-gen` calls the rule 1 function for one
  program. It checks one support path, one WGSL path, and one
  rejection.

- **T30 — An embedding app gets the ship sources and the link inputs.**
  Rev 0, 2026-12-09. Source: a request of 2026-12-09 from the
  downstream project of T26. The downstream project runs each fixture
  on an iOS device. The dev tier does not run on iOS, so the ship tier
  is the only tier there. An iOS app owns its `main`, so it calls the
  program as a C function. The harness gave no emitted C, no header,
  and no archive for a target other than the host. The request
  measured `cargo build` of both archive packages for
  `aarch64-apple-ios` at `f389155`, exit 0.
  1. `ShipEntry` has two values. `Main` is the C `main` that
     `run_ship_in` links. `Function(name)` is `int <name>(void)`. It
     runs `main` and its async work to completion, writes stdout,
     reports a trap on stderr, and returns the exit status of `Main`.
     `name` must be a C identifier other than `main`.
  2. `emit_ship_sources_in(program, modules, out_dir, entry) ->
     Result<ShipSources, String>` writes every compile input of
     `program` into `out_dir`. The files are `program.c`, `entry.c`,
     `program.h`, `program.alloc.h`, and `subscript-typegpu.h`.
     `ShipSources` names the C files to compile (`program.c` and
     `entry.c`), the include directory (`out_dir`), and every file
     written. The function calls the subscript `emit_c_files` with
     the label `program` and the entry enabled. For `Function`, it
     replaces the one line `int main(void) {` of the subscript entry
     with the function header. If that line is absent, the function
     returns an error and writes no `entry.c`. The line must occur
     exactly once. `name` must not be a symbol of the entry
     (`call_script_entry`, `write_stdout_line`) or start with
     `subscript_`. The function runs the
     compiler check on the compiler stack itself.
  3. The written files hold no path outside `out_dir`. An include
     names a file of `out_dir` or a system header.
  4. `ship_link_inputs_for(target) -> Result<Vec<String>, String>`
     builds the facade archive and the runtime archive with `--target
     <target>` in the T26 directory. It returns both archive paths and
     the native static libraries that `cargo rustc --print
     native-static-libs` names for each archive, with no duplicate.
     `ship_link_inputs` does not change. The archives of each triple
     have their own lease directory. A returned path stays valid while
     the calling process lives.
  5. If the Rust toolchain has no standard library for `target`,
     `ship_link_inputs_for` returns an error before a cargo command.
     The error names the triple and the command `rustup target add
     <target>`.
  Tests: a harness test emits b22, b40, and b42 with each `ShipEntry`.
  It compiles the files with the host C compiler and links them with
  `ship_link_inputs_for(<host triple>)`. For `Function`, it adds a C
  `main` that calls the function. Each stdout equals the stdout of
  `run_ship_in`, byte for byte. The test reads each written file and
  checks rule 3: no file holds the repository root or the home
  directory. A harness test checks the rule 5 error for an unknown
  triple. On a macOS host, a harness test calls
  `ship_link_inputs_for("aarch64-apple-ios")` and checks that each
  archive holds arm64 objects for the iOS platform: `otool -l` shows
  `platform 2` or `LC_VERSION_MIN_IPHONEOS`. Rust 1.95 writes the
  second form for its default iOS deployment target. It compiles the
  b22 files with `clang -target arm64-apple-ios` and the iPhoneOS
  SDK, exit 0. A macOS gate host needs the Rust target
  `aarch64-apple-ios` and the iPhoneOS SDK. `tools/gate.sh` checks
  both on macOS before the tests. The live lane runs each `x` program with
  `Function` and compares the stdout with `run_ship_in`. Red: the
  tests do not compile against the P41 harness.

- **T31 — A failed run gives its stdout.** Rev 0, 2026-12-10.
  Source: a request of 2026-12-10 from the downstream project of T26.
  `run_dev_in` and `run_ship_in` return the failure text only. The
  lines that a program printed before a trap are lost. On the dev
  tier, `run_session` returns before `take_output`. On the ship tier,
  the subscript `TrapReport` holds the stdout, but its `Display` does
  not write it. The downstream benchmarks print the state of a run
  before a failure.
  1. `RunFailure` is a public `#[non_exhaustive]` struct with two
     fields: `message: String` and `stdout: Vec<u8>`. Its `Display`
     writes `message`.
  2. `run_dev_capture_in(program, modules)` and
     `run_ship_capture_in(program, modules)` return `Result<Vec<u8>,
     RunFailure>`. `Ok` holds the stdout of the run.
  3. If the program starts and then fails, `stdout` holds the bytes
     that the program wrote before the failure. On the dev tier, they
     are the session output after the failed call or async step, for
     each error kind. On the ship tier, they are the `stdout` of
     `RunError::Trap` or `RunError::AbnormalTermination`. If the program did not start (a
     load, generator, checker, compile, link, or configuration
     failure), `stdout` is empty.
  4. `message` is the text that `run_dev_in` or `run_ship_in` gives
     for the same failure. `run_dev_in` and `run_ship_in` call the
     capture functions and return `message`, so their results do not
     change.
  Tests: three fixtures in `crates/harness/tests/fixtures/trap-output/`.
  One prints `before` and then indexes past the end of an empty array.
  One prints a line, awaits, prints a line, and then traps the same
  way. One fails the checker. For each fixture and each tier, the test
  checks `stdout` and checks that `message` equals the error of
  `run_dev_in` or `run_ship_in`. For b22, each capture function gives
  `Ok` with the bytes of `run_dev_in` or `run_ship_in`. Red: the tests
  do not compile against the P42 harness. A second red: with `stdout`
  forced empty, the first fixture fails on each tier.

- **T32 — A ship session that a host calls export by export.** Rev 0,
  2026-12-12. Source: a request of 2026-12-12 from the downstream
  project of T26. Its window host calls `init`, `frame`, and
  `shutdown` through `load_program_with_exports_in`, so the window
  runs only on the dev tier. The requester measured a median frame of
  8.63 ms on ship and 17.17 ms on dev (Apple M2, Metal). The ship tier
  runs `main` in a child process and has no session.
  1. `load_ship_program_with_exports_in(program, modules)` returns
     `Result<(ShipSession, Vec<String>), String>`. The names are the
     host-callable exports in source order, as for
     `load_program_with_exports_in`.
  2. The function checks the program with the registered modules,
     emits the ship C with no `main`, and builds a shared library with
     the compiler flags of `run_ship_in`. The library links the
     runtime archive and no facade archive. Each load builds into its
     own directory, so two sessions never share a library. The
     process never unloads a loaded library. The runtime archive is
     the archive of `run_ship_in` (T27): the session reads
     `SUBSCRIPT_RUNTIME_STATICLIB`, treats an empty value as unset,
     and builds the archive with `ensure_runtime_staticlib` if it is
     unset.
  2a. The build directory has a fixed name prefix in the temporary
     directory of the system. After a load, the session deletes its
     own directory. Windows keeps a loaded library file, so that
     deletion can fail there. Each load first deletes every directory
     with the prefix that it can delete, and skips a directory that a
     loaded library holds. A failed deletion is not an error.
  3. The program reaches the facade of the host process through a
     forwarder. For each facade export, a committed C file defines the
     function by its name and calls a function pointer. One bind
     function fills every pointer from the facade symbol table of the
     harness. `subscript-typegpu-webgpu-gen` generates the file, and a
     regeneration test checks it byte for byte. Thus a handle that
     the host creates with `harness::native` is valid in the program,
     and the facade state of the host (futures, handle instances,
     device events) serves the program.
  4. The harness generates one adapter for each export from its
     signature, with the argument kinds of `EntryArg`. `ShipSession`
     has `call_export_with(name, &[EntryArg])`, `async_pending()`,
     `async_step()`, and `take_output()`. Each export call and each
     async step runs between `subscript_rt_ctx_enter_script` and
     `subscript_rt_ctx_exit_script`. An unknown name, a wrong argument
     count, a wrong argument kind, or a parameter type that
     `ReloadSession` rejects is an error, as for `ReloadSession`.
  5. A trap in an export or an async step returns a `RunFailure` (T31).
     `message` holds the trap message, and `stdout` holds the bytes
     that the program wrote before the trap. The session clears the
     trap, and `take_output` does not return those bytes again.
  6. The public trait `ExportSession` has the four methods of rule 4,
     with `RunFailure` as the error type. `ReloadSession` and
     `ShipSession` implement it, so one host loop serves both tiers.
  Tests: a fixture program in `crates/harness/tests/fixtures/ship-session/`
  exports `init(device)`, `frame(index: u32)`, `shutdown()`, an async
  export with no parameter, and an export that traps after a print.
  `frame` creates a buffer on the host device and writes it. The test
  creates a Noop device with `harness::native` and makes the same
  calls on a dev session and a ship session. The outputs are equal
  byte for byte. The trap test checks `message` and `stdout` on both
  sessions. The async export completes through `async_pending` and
  `async_step`. The test records the wall time of the library build
  and of one `run_ship_in` of the same program. A direct run on Apple
  M2 with Metal makes the same calls. The owner runs the test on
  Windows. Red: the test does not compile against the P46 harness. A
  second red: a link of the library with `-Wl,-undefined,error` and
  no forwarder fails with the facade symbols undefined, so the
  library carries no facade of its own.

- **T33 — Enabled standard modules and a file provider.** Rev 0,
  2026-12-18. Source: a request of 2026-12-18 from the downstream
  project of T26. A program that imports `node:fs/promises` gets
  ``error[S100]: enable this module with --enable-module
  node:fs/promises`` from `run_dev_in`, `run_ship_in`,
  `generated_wgsl_in`, and `emit_ship_sources_in`. Each path starts
  from the default `CheckOptions`. subscript at the pin has the
  options: `RunConfig::with_enabled_modules`, the dev-tier
  `RunConfig::with_file_provider`, the ship-tier `pre_init_hook`, and
  `emit_c_files_with_options`. The downstream project measured one
  texture map of 5,592,404 bytes. As a Base64 source, it gives 39.5 MB
  of ship C and a ship build of 3,328 ms. As a file, it gives 19.5 kB
  and 321 ms.
  1. `subscript-typegpu-gen` gains `generate_with_modules(files,
     enabled)`, `program_support_with_modules(files, enabled)`, and
     `generate_files_with_modules_in(library, program, modules,
     enabled)`. `enabled` is `&[&str]`. Each check of these functions,
     the discovery check and the complete check, enables the named
     standard modules. `generate`, `program_support`, and
     `generate_files_in` call them with an empty list, so their
     results do not change.
  2. The harness has a public `ProgramConfig<'a>`, `Clone`, `Copy`,
     `Default`, and `#[non_exhaustive]`. It has three public members:
     `enabled_modules: &'a [&'a str]`, `native_libraries: &'a
     [NativeLibrary]`, and `pre_init_hook: Option<&'a str>`. A private
     member holds an optional dev-tier `FileProvider`. The builder
     methods are `with_enabled_modules`, `with_native_libraries`,
     `with_pre_init_hook`, and the `unsafe` `with_file_provider`, with
     the safety contract of `RunConfig::with_file_provider`. The
     harness re-exports `FileProvider`, `FileReadCallback`, and
     `FileWriteCallback` of `subscript_runtime::ffi`.
  3. The configured functions are `program_files_configured_in`,
     `generated_wgsl_configured_in`, `load_program_configured_in`,
     `load_program_with_exports_configured_in`,
     `run_dev_configured_in`, `run_dev_capture_configured_in`,
     `run_ship_configured_in`, `run_ship_capture_configured_in`, and
     `emit_ship_sources_configured_in`. Each takes the arguments of
     its default function and then a `ProgramConfig`. Each default
     function calls its configured function with
     `ProgramConfig::default()`, so its results do not change.
  4. Every configured function enables `enabled_modules` in the
     generator and in each compiler check. The program files and
     the WGSL functions use only that member.
  5. The dev functions pass the modules, the file provider, and the
     facade library followed by `native_libraries` to
     `ReloadSession::new_configured`. If `pre_init_hook` is set, a dev
     function returns an error before the load.
  6. The ship run functions pass the modules, `pre_init_hook`, and the
     ship facade library followed by `native_libraries` to
     `run_c_aot_configured`. If a file provider is set, a ship
     function returns an error before the load.
  7. `emit_ship_sources_configured_in` emits with
     `emit_c_files_with_options`. If a file provider is set, it
     returns an error before the load. If `pre_init_hook` is set, the
     entry file declares `extern void <hook>(subscript_rt_context
     *ctx);` after the declaration of
     `subscript_kick_async_exports`. The entry calls `<hook>(ctx);` one
     time, on the line before `call_script_entry(ctx,
     subscript_init);`. This applies to `ShipEntry::Main` and to
     `ShipEntry::Function`. Each anchor line must occur one time,
     else the function returns an error. The hook name follows the
     rules of a `ShipEntry::Function` name and must differ from that
     name. The function writes no native library input. The caller
     compiles and links each library, the hook included.
  8. A ship function with an invalid hook name returns an error
     before the load. A name that occurs as an identifier in the
     entry source is invalid, because the hook call cannot compile.
  Tests: the fixture `crates/harness/tests/fixtures/file-module/`
  holds `probe.ts` (the downstream reproducer, with one compute
  pipeline declaration, and with the read started in the module
  initializer, so the provider must exist before `subscript_init`), `tiny.txt` (the seven bytes `forest\n`), and
  `catch.ts`, which catches the rejection of `readFile` and prints its
  message. Each default function rejects `probe.ts` with the S100
  text. A dev provider in Rust and a C hook read `<fixture>/<path>`
  from the disk. The test writes the hook source into a temporary
  directory, with the fixture path as a C string. Under the configured
  functions, the dev run, the dev session with exports, the ship run,
  and the emitted sources with each `ShipEntry` print `7`. The WGSL
  function returns one file. The emitted program runs with a host
  `main` and the hook. The hook writes one line on stderr, and the
  test counts exactly one line. With the module and no provider,
  `catch.ts` prints `missing file provider` on each tier. Each
  configuration error of rules 5 to 8 has a test. Red: the tests do
  not compile against the P51 harness. A second red: without the hook
  call in the emitted entry, the emitted program prints `missing file
  provider`.
