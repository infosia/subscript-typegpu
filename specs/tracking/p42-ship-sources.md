# P42 — ship sources for an embedding app on another target

Rule: `testing.md` T30. Pins: subscript `48ec01ea`.

## Red

`cargo test --offline -p subscript-typegpu-harness --test main
ship_sources --no-run` against the P41 harness exited 101:

```text
error[E0432]: unresolved imports `subscript_typegpu_harness::emit_ship_sources_in`, `subscript_typegpu_harness::ship_link_inputs_for`, `subscript_typegpu_harness::ShipEntry`, `subscript_typegpu_harness::ShipSources`
```

After the implementation, the `ship_sources` tests pass (3 passed,
24.5 s, focused run). Implementation notes:

- `ShipEntry::Function` holds a `&str`. The request example used a
  `String`. The form of the call does not change.
- The native-static-libs query adds `-vv`. Without it, cargo does
  not replay the note of a cached git dependency.
- The iOS archives of Rust 1.95 carry `LC_VERSION_MIN_IPHONEOS`, not
  `platform 2`. T30 Tests accepts both.

## Gate

Run 1: all tests passed (521 passed, 1 ignored), but `cargo audit`
was red. The advisory database of 2026-12-09 lists RUSTSEC-2026-0649,
RUSTSEC-2026-0650, and RUSTSEC-2026-0659 for `serde_json 1.0.140`.
The owner ran `cargo update -p serde_json` (1.0.157). The archive lock
does not hold `serde_json`, so `tools/regen.sh` gives no diff there.

Run 2: 522 passed, but hygiene was red. The rule 3 test spelled
literal user-path prefixes. The test now checks the repository root
and the home directory only.

Run 3: `tools/gate.sh --require-backend` green, 768 s, 522 passed,
1 ignored (live). The previous row is 779 s (the re-pin to
`48ec01ea`). The host test builds both archives again with
`--target <host triple>`, in a separate cargo target subdirectory.
That build is part of the 768 s.

## Live

`tools/live.sh` on Metal green, 439 s. Each `x` program also runs
with `ShipEntry::Function`, and its stdout equals the `run_ship`
stdout. The previous row is 309 s (P41). The added time is one more
C build and run of each program.

## Phase review

A no-context Opus review found no CRITICAL and no MAJOR finding.

| Severity | Finding | Resolution |
| --- | --- | --- |
| MINOR | Archives of two triples share one lease directory | Lease directory per triple; the doc states the path lifetime (T30 rule 4) |
| MINOR | The anchor replace takes the first match only | The line must occur exactly once (T30 rule 2) |
| MINOR | A function name can collide with an entry symbol | Entry symbols and the `subscript_` prefix are rejected (T30 rule 2) |
| MINOR | The rule 3 test checks the repository root only | The home directory is also checked |
| MINOR | The iOS test needs the Rust target and the SDK with no preflight | `tools/gate.sh` checks both on macOS |
| MINOR | The host test builds both archives again | Recorded in Gate |
| MINOR | The rule 2 error path (anchor absent) has no test | Accepted: `AOT_ENTRY_C` is a constant of the pin |
| MINOR | "host" has two meanings in T30 | T30 says "embedding app" for the app that owns `main` |

The request's criterion 1 asks for each program of the live suite.
The gate runs on Noop, so it compares b22, b40, and b42. The live lane
compares each `x` program.
