# P47 — a ship session

Rule: `testing.md` T32. Pins: subscript `48ec01ea`.

## Red

Red 1: the test module `ship_session` did not compile against the P46
harness in 0.46 s:

```text
error[E0432]: unresolved imports `subscript_typegpu_harness::load_ship_program_with_exports_in`, `subscript_typegpu_harness::ExportSession`
```

Red 2: a link of the session library with `-Wl,-undefined,error`
and without `crates/harness/c/subscript_typegpu_forward.c` failed on
arm64 macOS. The first five undefined names:
`_subscript_typegpu_adapter_null`,
`_subscript_typegpu_bind_group_layout_null`,
`_subscript_typegpu_bind_group_null`,
`_subscript_typegpu_buffer_get_size`, and
`_subscript_typegpu_buffer_null`. So the library links no facade
archive, and the forwarder supplies every facade name.

## Runtime facts

- A trap is cleared at script depth zero. `clear_trap` inside
  `enter_script` and `exit_script` is rejected, so the session copies
  the message, exits the script, and then clears the trap.
- The C async checkpoint enters and exits the script itself while it
  drains jobs. The session gives the outer bracket.
- The standalone C runner starts each async export with no parameter
  after `main`. The session runs only the export that the host names.

## Build time

Apple M2, Noop, runtime archive already built. The build, the load,
and the initialization of the session library took 2.80 s. One
`run_ship_in` of the standalone fixture took 1.96 s. Both are of one
order (T32 Tests).

## Metal

`SUBSCRIPT_TYPEGPU_SHIP_SESSION_BACKEND=metal` with yawgpu `3cea057`
built with `metal,tiled`: `ship_session::dev_and_ship_run_the_same_host_calls`
passed in 9.16 s. The test asserts a non-null adapter and device, so
the host device was a Metal device. `frame` created a buffer on it and
wrote it from the ship library. The Windows run is the owner's.

## Gate

Run 1: `tools/gate.sh --require-backend` red, 770 s, 1 failed. The
rule id test read `EntryArg::I16` in `ship_session.rs` as a citation.
The scanner now skips a token after `::`, because a Rust path segment
is never a rule citation.

Run 2, after the fixes: green, 794 s, 538 passed, 1 ignored (live).
The backend library is yawgpu `3cea057` built with `metal,tiled`. The
previous row is 787 s (P46).

A second Metal run of `ship_session::` after the fixes passed 3 tests.
The library build and load took 5.28 s against 2.19 s for
`run_ship_in`, with three tests in parallel.

## Phase review

A no-context Opus review found no CRITICAL and no MAJOR finding.

| Severity | Finding | Resolution |
| --- | --- | --- |
| MINOR | A wire-alias parameter loads on ship and fails on dev | Incorrect. The dev lowering converts a wire alias to `i32` before `entry_param_kind`. Both sessions accept it, and a test calls it on both. |
| MINOR | Seven argument kinds have no test | The fixture prints `i8`, `i16`, `u64`, `f16`, `f32`, `f64`, and `boolean` values on both sessions. |
| MINOR | Windows keeps a loaded library file, so each load leaves a directory | T32 rule 2a. Each load deletes old directories with the prefix. A test checks it. |
| MINOR | The runtime archive selection differs from `run_ship_capture_in` | T32 rule 2 states it. An empty value counts as unset. |
| MINOR | The result of the clear-trap call is ignored | A failure is an error. |
| MINOR | The compiler hint of subscript codegen is lost | Kept |
| MINOR | Present perfect in three comments | Rewritten |
| MINOR | No revision entry for T32 in the block header | Rev 11 |
| MINOR | No Linux run | Accepted. The owner runs macOS and Windows. |
| MINOR | The program is checked twice for each load | Accepted. The cost is build time only. |

An earlier round put a hand-written C file in `crates/harness/c/`.
CLAUDE.md invariant 7 allows generated C only. The fixed entry points
are now a Rust string constant. Owner decision 2026-12-12: invariant 7
lists the generated forwarder.
