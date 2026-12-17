# P52 — enabled standard modules and a file provider

Rules: `testing.md` T33. Pins: subscript `48ec01ea`, yawgpu `3cea057`
(`metal,tiled`).

## Decisions

- The harness takes its own `ProgramConfig`, not the subscript
  `RunConfig`. The file provider of `RunConfig` is private to
  subscript, so the emitter cannot see it and cannot reject it. Each
  tier then rejects the members that it cannot use (T33 rules 5 to 8).
- The emitter inserts the pre-init hook itself. The subscript function
  that inserts hooks (`aot_entry_with_host_hooks`) is private. The
  harness uses the same two anchor lines and checks that each occurs
  one time.
- The shared-library ship session (T32) and the coverage run take no
  configuration. The request does not name them.

## Red

The T33 tests against the P51 harness did not compile (0.73 s):

```text
error[E0433]: cannot find module or crate `subscript_runtime` in this scope
error[E0432]: unresolved imports `subscript_typegpu_harness::FileProvider`, `subscript_typegpu_harness::ProgramConfig`
error[E0425]: cannot find function `program_support_with_modules` in crate `subscript_typegpu_gen`
error: could not compile `subscript-typegpu-harness` (test "main") due to 27 previous errors
```

Second red: with the hook call removed from the emitted entry,
`file_module::emitted_entries_install_provider_once_before_initialization`
failed (4.39 s). The program built and ran and printed the wrong line:

```text
assertion `left == right` failed: Main
  left: "missing file provider\n"
 right: "7\n"
```

## Evidence

- `tiny.txt` is the bytes `66 6f 72 65 73 74 0a`. Git keeps them
  (`text: auto`, `eol: lf`, equal filtered and unfiltered blob hashes).
- `cargo build --offline` added one `Cargo.lock` edge, from the
  harness to the existing `subscript-runtime` package.

## Gate

- Run 1, before the review fixes: `tools/gate.sh --require-backend`
  with yawgpu `3cea057`, green, 929 s, 546 passed, 1 ignored.
- Run 2, after the review fixes: the same gate, green, 869 s, 546
  passed, 1 ignored.

## Review

A no-context phase review found no CRITICAL, one MAJOR, and five
MINOR findings.

- MAJOR: the Red, Gate, and Review sections were empty. Fixed in this
  record.
- MINOR: a hook named like a local of the entry (`ctx`, `len`) passed
  the name check and failed in the C compile, after the load. Fixed:
  the check rejects every identifier token of the entry source.
- MINOR: the parent of the child ship test checked only the exit
  status, so a filter that matched no test passed. Fixed: the parent
  also checks `1 passed`.
- MINOR: the `FileProvider` re-export had no doc comment. Fixed.
- MINOR, recorded: no test supplies dev-tier `native_libraries`. The
  T33 tests do not name one. A dev library needs a JIT symbol that a
  fixture calls.
- MINOR, recorded: no test reaches the anchor-count error of the
  emitted entry, because `AOT_ENTRY_C` is a constant.
